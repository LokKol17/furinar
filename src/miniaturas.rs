//! Miniaturas de capa para o painel da biblioteca do modo imersivo.
//!
//! Duas threads atendem uma fila em que o pedido novo substitui o anterior:
//! rolar a lista rápido não deixa trabalho velho na frente. As capas reduzidas
//! ficam em cache no disco, então a segunda visita a uma pasta não decodifica
//! capa nenhuma, nem pede de novo a do servidor. Ele tem teto
//! (`LIMITE_CACHE`) e perde primeiro o que foi usado há mais tempo. As threads
//! terminam quando o `Carregador` é solto.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use image::{DynamicImage, ImageFormat};
use lofty::config::ParseOptions;
use lofty::prelude::*;
use lofty::probe::Probe;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::biblioteca::chave_caminho;
use crate::capa;
use crate::capas_servidor::CapasServidor;

/// Lado da miniatura (o painel mostra 40 px; sobra para telas HiDPI).
pub const LADO: u32 = 96;
const THREADS: usize = 2;
const QUALIDADE_JPEG: u8 = 85;
/// Teto do cache em disco. Cada miniatura gasta uns 4–8 KB de disco, então
/// cabem perto de 10 mil faixas.
const LIMITE_CACHE: u64 = 64 * 1024 * 1024;
/// Menor espaço que um arquivo ocupa no disco: o marcador vazio de "sem
/// capa" também conta.
const BLOCO: u64 = 4096;

/// Miniatura pronta para virar `slint::Image` (`None`: a faixa não tem capa).
pub type Capa = Option<SharedPixelBuffer<Rgba8Pixel>>;

/// Faixa e de onde mais a capa dela pode vir.
#[derive(Clone, Default)]
pub struct Pedido {
    pub caminho: PathBuf,
    /// Capa baixada da web (a última opção)
    pub web: Option<PathBuf>,
    /// Faixa do servidor: id da capa lá, no lugar do arquivo
    pub servidor: Option<String>,
}

struct Fila {
    pendentes: VecDeque<Pedido>,
    fim: bool,
}

type Compartilhada = Arc<(Mutex<Fila>, Condvar)>;

pub struct Carregador {
    fila: Compartilhada,
    rx: Receiver<(PathBuf, Capa)>,
}

impl Carregador {
    pub fn novo(servidor: Option<Arc<CapasServidor>>) -> Self {
        Self::com_cache(pasta_cache(), servidor)
    }

    fn com_cache(cache: Option<PathBuf>, servidor: Option<Arc<CapasServidor>>) -> Self {
        let fila: Compartilhada = Arc::new((
            Mutex::new(Fila {
                pendentes: VecDeque::new(),
                fim: false,
            }),
            Condvar::new(),
        ));
        let (tx, rx) = mpsc::channel();
        if let Some(pasta) = cache.clone() {
            let _ = std::thread::Builder::new()
                .name("furinar-capas-limpeza".into())
                .spawn(move || aparar_cache(&pasta, LIMITE_CACHE));
        }
        for _ in 0..THREADS {
            let fila = fila.clone();
            let tx = tx.clone();
            let cache = cache.clone();
            let servidor = servidor.clone();
            let _ = std::thread::Builder::new()
                .name("furinar-capas".into())
                .spawn(move || trabalhar(&fila, &tx, cache.as_deref(), servidor.as_deref()));
        }
        Self { fila, rx }
    }

    /// Troca a fila pelos caminhos dados, na ordem: o pedido anterior que
    /// ainda não começou é esquecido.
    pub fn pedir(&self, caminhos: Vec<Pedido>) {
        let (fila, sinal) = &*self.fila;
        if let Ok(mut f) = fila.lock() {
            f.pendentes = caminhos.into();
            sinal.notify_all();
        }
    }

    pub fn recebidos(&self) -> impl Iterator<Item = (PathBuf, Capa)> + '_ {
        self.rx.try_iter()
    }
}

impl Drop for Carregador {
    fn drop(&mut self) {
        let (fila, sinal) = &*self.fila;
        if let Ok(mut f) = fila.lock() {
            f.fim = true;
            f.pendentes.clear();
        }
        sinal.notify_all();
    }
}

fn trabalhar(
    fila: &Compartilhada,
    tx: &Sender<(PathBuf, Capa)>,
    cache: Option<&Path>,
    servidor: Option<&CapasServidor>,
) {
    let (trava, sinal) = &**fila;
    loop {
        let pedido = {
            let Ok(mut f) = trava.lock() else {
                return;
            };
            loop {
                if f.fim {
                    return;
                }
                if let Some(c) = f.pendentes.pop_front() {
                    break c;
                }
                f = match sinal.wait(f) {
                    Ok(f) => f,
                    Err(_) => return,
                };
            }
        };
        let capa = carregar(&pedido, cache, servidor);
        if tx.send((pedido.caminho, capa)).is_err() {
            return;
        }
    }
}

/// Miniatura de uma faixa só, com o cache em disco (mini player).
pub fn miniatura(pedido: &Pedido, servidor: Option<&CapasServidor>) -> Capa {
    carregar(pedido, pasta_cache().as_deref(), servidor)
}

/// Acha a miniatura: do cache (sem nem abrir a faixa), ou da capa embutida /
/// `cover.jpg` / servidor / capa baixada `web` (e então grava no cache).
/// Arquivo de cache vazio quer dizer "essa faixa não tem capa", para não
/// procurar de novo.
fn carregar(pedido: &Pedido, cache: Option<&Path>, servidor: Option<&CapasServidor>) -> Capa {
    let arquivo_cache = cache.and_then(|pasta| chave(pedido).map(|k| pasta.join(k)));
    if let Some(arquivo) = &arquivo_cache
        && let Ok(bytes) = std::fs::read(arquivo)
    {
        tocar(arquivo);
        if bytes.is_empty() {
            return None;
        }
        return image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg)
            .ok()
            .map(|img| capa::para_buffer(&img.to_rgba8()));
    }

    // Servidor fora do ar não é "sem capa": isso não vai para o cache
    let (achada, definitiva) = match &pedido.servidor {
        Some(id) => {
            let chave = chave_caminho(&pedido.caminho);
            match servidor.map(|s| s.buscar(&chave, id, LADO * 2)) {
                Some(Ok(imagem)) => (imagem, true),
                _ => (None, false),
            }
        }
        None => (capa_do_arquivo(&pedido.caminho), true),
    };
    let reduzida = achada
        .or_else(|| std::fs::read(pedido.web.as_ref()?).ok())
        .and_then(|b| image::load_from_memory(&b).ok())
        .map(|img| img.resize_to_fill(LADO, LADO, image::imageops::FilterType::Triangle));
    if let Some(arquivo) = arquivo_cache.filter(|_| definitiva) {
        gravar(&arquivo, reduzida.as_ref());
    }
    reduzida.map(|img| capa::para_buffer(&img.to_rgba8()))
}

/// Capa embutida, quadro do vídeo ou `cover.jpg` da pasta.
fn capa_do_arquivo(caminho: &Path) -> Option<Vec<u8>> {
    let opcoes = ParseOptions::new().read_properties(false);
    let embutida = Probe::open(caminho)
        .and_then(|p| p.options(opcoes).read())
        .ok()
        .and_then(|arquivo| {
            let tag = arquivo.primary_tag().or_else(|| arquivo.first_tag())?;
            capa::capa_da_tag(tag)
        });
    embutida
        .or_else(|| crate::ffmpeg::quadro_jpeg(caminho, LADO * 2))
        .or_else(|| capa::capa_da_pasta(caminho))
}

/// Grava via arquivo temporário + rename: outra thread (ou outra instância)
/// nunca lê um JPEG pela metade.
fn gravar(arquivo: &Path, img: Option<&DynamicImage>) {
    let mut bytes = Vec::new();
    if let Some(img) = img {
        let rgb = img.to_rgb8();
        let codificador =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, QUALIDADE_JPEG);
        if rgb.write_with_encoder(codificador).is_err() {
            return;
        }
    }
    let Some(pasta) = arquivo.parent() else {
        return;
    };
    if std::fs::create_dir_all(pasta).is_err() {
        return;
    }
    let temporario = arquivo.with_extension(format!("{}.tmp", std::process::id()));
    if std::fs::write(&temporario, &bytes).is_ok() && std::fs::rename(&temporario, arquivo).is_err()
    {
        let _ = std::fs::remove_file(&temporario);
    }
}

/// Marca a miniatura como usada agora: o `aparar_cache` apaga pela data de
/// modificação, e a de acesso nem sempre é gravada (`noatime`).
fn tocar(arquivo: &Path) {
    let _ = std::fs::File::options()
        .write(true)
        .open(arquivo)
        .and_then(|f| f.set_modified(SystemTime::now()));
}

/// Se o cache passou de `limite`, apaga as miniaturas usadas há mais tempo até
/// descer a 3/4 dele (folga para não limpar toda vez que o painel abre).
/// Chaves de arquivos que mudaram nunca mais são lidas, então saem primeiro.
fn aparar_cache(pasta: &Path, limite: u64) {
    let Ok(entradas) = std::fs::read_dir(pasta) else {
        return;
    };
    let mut arquivos: Vec<_> = entradas
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            meta.is_file().then(|| {
                let usado = meta.modified().unwrap_or(UNIX_EPOCH);
                (usado, meta.len().max(BLOCO), e.path())
            })
        })
        .collect();
    let mut total: u64 = arquivos.iter().map(|(_, tamanho, _)| tamanho).sum();
    if total <= limite {
        return;
    }
    arquivos.sort_unstable_by_key(|(usado, _, _)| *usado);
    let alvo = limite / 4 * 3;
    for (_, tamanho, caminho) in arquivos {
        if total <= alvo {
            break;
        }
        if std::fs::remove_file(&caminho).is_ok() {
            total -= tamanho;
        }
    }
}

/// Hash curto de um texto (nomes de arquivo de cache).
pub fn hash_texto(texto: &str) -> String {
    let mut h = Fnv::default();
    h.escrever(texto.as_bytes());
    format!("{:016x}", h.0)
}

/// Nome do arquivo de cache: hash do caminho + data de modificação +
/// tamanho (+ a capa da web, quando ela existe). Trocou a capa (ou o
/// arquivo), muda a chave. Da faixa do servidor, a chave dela + o id da capa,
/// que no Navidrome muda junto com a imagem.
fn chave(pedido: &Pedido) -> Option<String> {
    let mut h = Fnv::default();
    h.escrever(pedido.caminho.to_string_lossy().as_bytes());
    if let Some(id) = &pedido.servidor {
        h.escrever(b"\n");
        h.escrever(id.as_bytes());
    } else {
        let meta = std::fs::metadata(&pedido.caminho).ok()?;
        let mtime = meta
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos();
        h.escrever(&mtime.to_le_bytes());
        h.escrever(&meta.len().to_le_bytes());
    }
    if let Some(web) = pedido.web.as_ref().filter(|w| w.is_file()) {
        h.escrever(web.to_string_lossy().as_bytes());
    }
    Some(format!("{:016x}.jpg", h.0))
}

/// FNV-1a de 64 bits: estável entre versões do Rust, ao contrário do
/// `DefaultHasher`, então o cache sobrevive a uma atualização do furinar.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn escrever(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// `~/.cache/furinar/capas` (XDG) ou `%LOCALAPPDATA%\furinar\capas`.
fn pasta_cache() -> Option<PathBuf> {
    pasta_cache_furinar().map(|b| b.join("capas"))
}

/// `~/.cache/furinar` (Linux) ou `%LOCALAPPDATA%\furinar` (Windows).
pub(crate) fn pasta_cache_furinar() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
    base.map(|b| b.join("furinar"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ServidorSalvo;
    use crate::servidor_falso::{Resposta, ServidorFalso};
    use crate::subsonic::Credencial;

    struct TempDir(PathBuf);
    impl TempDir {
        fn novo(nome: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "furinar-teste-miniaturas-{nome}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(nome: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(nome)
    }

    fn local(caminho: &Path) -> Pedido {
        Pedido {
            caminho: caminho.into(),
            ..Default::default()
        }
    }

    #[test]
    fn chave_muda_quando_o_arquivo_muda() {
        let tmp = TempDir::novo("chave");
        let a = tmp.0.join("a.mp3");
        std::fs::write(&a, b"um").unwrap();
        let antes = chave(&local(&a)).unwrap();
        assert_eq!(chave(&local(&a)).unwrap(), antes);
        std::fs::write(&a, b"outro conteudo").unwrap();
        assert_ne!(chave(&local(&a)).unwrap(), antes);
        assert!(chave(&local(&tmp.0.join("nao-existe.mp3"))).is_none());
    }

    #[test]
    fn capa_da_pasta_vai_para_o_cache_e_volta_de_la() {
        let tmp = TempDir::novo("cache");
        let musicas = tmp.0.join("musicas");
        let cache = tmp.0.join("cache");
        std::fs::create_dir_all(&musicas).unwrap();
        let faixa = musicas.join("tone.mp3");
        std::fs::copy(fixture("tone.mp3"), &faixa).unwrap();
        image::RgbImage::from_pixel(300, 200, image::Rgb([200, 30, 30]))
            .save(musicas.join("cover.png"))
            .unwrap();

        let capa = carregar(&local(&faixa), Some(&cache), None).expect("capa da pasta");
        assert_eq!((capa.width(), capa.height()), (LADO, LADO));

        // Sem o cover.png, a miniatura sai do cache
        std::fs::remove_file(musicas.join("cover.png")).unwrap();
        let de_novo = carregar(&local(&faixa), Some(&cache), None).expect("capa do cache");
        let px = de_novo.as_slice()[(LADO * LADO / 2) as usize];
        assert!(px.r > 150 && px.g < 80, "cor do cache: {px:?}");
    }

    #[test]
    fn faixa_sem_capa_fica_marcada_no_cache() {
        let tmp = TempDir::novo("sem-capa");
        let faixa = tmp.0.join("tone.mp3");
        std::fs::copy(fixture("tone.mp3"), &faixa).unwrap();
        let cache = tmp.0.join("cache");

        assert!(carregar(&local(&faixa), Some(&cache), None).is_none());
        let marcador = cache.join(chave(&local(&faixa)).unwrap());
        assert_eq!(std::fs::metadata(marcador).unwrap().len(), 0);
    }

    /// Faixa do servidor `c`, com a capa que ele diz que ela tem.
    fn remota(capa: &str) -> Pedido {
        Pedido {
            caminho: "subsonic://c/a".into(),
            servidor: Some(capa.into()),
            web: None,
        }
    }

    fn capas(s: &ServidorFalso, codigo: &str) -> CapasServidor {
        let conta = ServidorSalvo {
            codigo: codigo.into(),
            endereco: s.endereco.clone(),
            usuario: "ana".into(),
            no_cofre: false,
        };
        CapasServidor::novo(conta, Some(Credencial::da_senha("x")))
    }

    fn png(cor: [u8; 3]) -> Resposta {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(192, 192, image::Rgb(cor))
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        Resposta::Http(
            200,
            vec!["Content-Type: image/png".into()],
            bytes.into_inner(),
        )
    }

    #[test]
    fn capa_da_faixa_do_servidor_vem_da_api_e_fica_no_cache() {
        let tmp = TempDir::novo("servidor");
        let s = ServidorFalso::novo(|_| png([200, 30, 30]));
        let servidor = capas(&s, "c");
        let capa = carregar(&remota("mf-1"), Some(&tmp.0), Some(&servidor)).expect("capa");
        assert_eq!((capa.width(), capa.height()), (LADO, LADO));
        let px = capa.as_slice()[0];
        assert!(px.r > 150 && px.g < 80, "{px:?}");
        let r = &s.recebidos()[0];
        // A credencial só vai no corpo
        assert_eq!(r.linha, "POST /rest/getCoverArt.view HTTP/1.1");
        assert_eq!(
            (r.campo("id"), r.campo("size")),
            (Some("mf-1"), Some("192"))
        );

        // De novo, e sem conta: do cache. Trocada lá, o id é outro: pede
        assert!(carregar(&remota("mf-1"), Some(&tmp.0), Some(&servidor)).is_some());
        assert!(carregar(&remota("mf-1"), Some(&tmp.0), None).is_some());
        assert_eq!(s.recebidos().len(), 1);
        assert!(carregar(&remota("mf-2"), Some(&tmp.0), Some(&servidor)).is_some());
        assert_eq!(s.recebidos().len(), 2);
    }

    #[test]
    fn so_o_servidor_diz_que_a_faixa_nao_tem_capa() {
        let tmp = TempDir::novo("servidor-sem");
        let guardadas = || std::fs::read_dir(&tmp.0).unwrap().count();
        // Uma falha passageira não marca nada, e não derruba as outras capas
        let s = ServidorFalso::novo(|r| match r.campo("id") {
            Some("ruim") => Resposta::Http(502, vec![], vec![]),
            _ => Resposta::erro(70, "Artwork not found"),
        });
        let servidor = capas(&s, "c");
        assert!(carregar(&remota("ruim"), Some(&tmp.0), Some(&servidor)).is_none());
        assert_eq!(guardadas(), 0);
        for _ in 0..2 {
            assert!(carregar(&remota("sem"), Some(&tmp.0), Some(&servidor)).is_none());
        }
        assert_eq!((guardadas(), s.recebidos().len()), (1, 2));

        // Senha que não vale mais: um pedido basta para saber
        let s = ServidorFalso::novo(|_| Resposta::erro(40, "Wrong username or password"));
        let servidor = capas(&s, "c");
        for id in ["a", "b", "c"] {
            assert!(carregar(&remota(id), Some(&tmp.0), Some(&servidor)).is_none());
        }
        assert_eq!((guardadas(), s.recebidos().len()), (1, 1));

        // Faixa de um servidor que não é o da conta: nem pergunta
        let s = ServidorFalso::novo(|_| png([1, 2, 3]));
        let servidor = capas(&s, "outro");
        assert!(carregar(&remota("a"), Some(&tmp.0), Some(&servidor)).is_none());
        assert!(s.recebidos().is_empty());
    }

    #[test]
    fn ler_do_cache_renova_a_data() {
        let tmp = TempDir::novo("renova");
        let faixa = tmp.0.join("tone.mp3");
        std::fs::copy(fixture("tone.mp3"), &faixa).unwrap();
        let cache = tmp.0.join("cache");
        carregar(&local(&faixa), Some(&cache), None);
        let marcador = cache.join(chave(&local(&faixa)).unwrap());
        let antiga = UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options()
            .write(true)
            .open(&marcador)
            .unwrap()
            .set_modified(antiga)
            .unwrap();

        carregar(&local(&faixa), Some(&cache), None);
        let agora = std::fs::metadata(&marcador).unwrap().modified().unwrap();
        assert!(agora > antiga);
    }

    #[test]
    fn aparar_apaga_os_mais_antigos() {
        let tmp = TempDir::novo("aparar");
        let datar = |nome: &str, segundos: u64| {
            let p = tmp.0.join(nome);
            std::fs::write(&p, vec![0u8; 10_000]).unwrap();
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(segundos))
                .unwrap();
        };
        // 4 arquivos de 10 KB; limite de 30 KB → desce até 22,5 KB: sobram 2
        datar("velho.jpg", 1_000);
        datar("medio.jpg", 2_000);
        datar("novo.jpg", 3_000);
        datar("mais-novo.jpg", 4_000);
        aparar_cache(&tmp.0, 30_000);
        let existe = |nome: &str| tmp.0.join(nome).exists();
        assert!(!existe("velho.jpg") && !existe("medio.jpg"));
        assert!(existe("novo.jpg") && existe("mais-novo.jpg"));

        // Abaixo do limite: nada some
        aparar_cache(&tmp.0, 30_000);
        assert!(existe("novo.jpg") && existe("mais-novo.jpg"));
    }

    #[test]
    fn carregador_entrega_e_encerra() {
        // Sem cache: o teste não escreve no ~/.cache de quem roda
        let carregador = Carregador::com_cache(None, None);
        carregador.pedir(vec![local(&fixture("tone.mp3"))]);
        let inicio = std::time::Instant::now();
        loop {
            if let Some((caminho, capa)) = carregador.recebidos().next() {
                assert_eq!(caminho, fixture("tone.mp3"));
                assert!(capa.is_none());
                break;
            }
            assert!(inicio.elapsed().as_secs() < 5, "carregador não respondeu");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
