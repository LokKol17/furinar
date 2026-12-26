//! Tocar do servidor de música: a faixa é baixada inteira para o cache
//! (`cache_faixas.rs`) e toca de lá. Enquanto a atual baixa, o player espera;
//! com ela tocando, a próxima já vem. Um download de cada vez, na sua
//! thread; o resultado sai em `processar`, no timer de 250 ms.

use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use crate::cache_faixas::Cache;
use crate::cofre::Cofre;
use crate::config::ServidorSalvo;
use crate::servidor::{Falha, do_cofre, tradutor};
use crate::subsonic::{self, Cliente, Credencial, Faixa, Marcha};
use crate::*;

/// Opções do limite do cache, em MB.
const OPCOES_LIMITE: [u32; 6] = [512, 1024, 2048, 5120, 10240, 20480];

/// Faixas seguidas que sumiram do servidor antes de desistir da lista.
const MAIOR_PULO: usize = 10;

pub(crate) struct EstadoBaixador {
    /// `None` = sem pasta de cache: nada do servidor toca
    pub(crate) cache: Option<Cache>,
    pub(crate) limite_mb: u32,
    andamento: Option<Andamento>,
    espera: Option<Espera>,
    /// A faixa ou a fila mudou: ver se a próxima precisa ser baixada
    pub(crate) conferir_proxima: bool,
    /// Faixas puladas em sequência
    pulos: usize,
    /// Bytes no cache, quando já se mediu
    uso: Option<u64>,
    medida: Option<Receiver<u64>>,
}

impl Default for EstadoBaixador {
    fn default() -> Self {
        Self {
            cache: None,
            limite_mb: config::CACHE_PADRAO_MB,
            andamento: None,
            espera: None,
            conferir_proxima: false,
            pulos: 0,
            uso: None,
            medida: None,
        }
    }
}

/// A faixa atual, à espera do download dela.
struct Espera {
    chave: String,
    /// De onde tocar quando chegar
    alvo: u64,
    pausado: bool,
}

struct Andamento {
    chave: String,
    marcha: Arc<Marcha>,
    rx: Receiver<Resposta>,
}

/// O que a thread leva.
struct Trabalho {
    conta: ServidorSalvo,
    credencial: Option<Credencial>,
    chave: String,
    faixa: Faixa,
    cache: Cache,
    limite: u64,
    protegidas: Vec<String>,
    marcha: Arc<Marcha>,
}

struct Resposta {
    /// A que serviu (pode ter vindo do cofre)
    credencial: Option<Credencial>,
    /// Bytes no cache depois do download
    resultado: Result<u64, Falha>,
}

/// Bloqueia na rede, no disco e no cofre: só fora da thread da interface.
fn baixar(t: &Trabalho, cofre: &dyn Cofre) -> Resposta {
    let Some(credencial) = t.credencial.clone().or_else(|| do_cofre(cofre, &t.conta)) else {
        return Resposta {
            credencial: None,
            resultado: Err(Falha::FaltaSenha),
        };
    };
    let resultado = Cliente::novo(&t.conta.endereco, &t.conta.usuario, &credencial)
        .and_then(|c| {
            let guardar = |mp3| {
                t.cache.guardar(&t.chave, &t.faixa, mp3, |destino| {
                    c.baixar(&t.faixa, mp3, destino, &t.marcha)
                })
            };
            if precisa_converter(&t.faixa) {
                return guardar(true);
            }
            // Só a extensão não garante (m4a com ALAC). Conferir aqui, e não
            // na hora de tocar: abrir pode acabar chamando o ffmpeg
            let original = guardar(false)?;
            if Decodificado::abrir(&original).is_some() {
                return Ok(original);
            }
            let _ = fs::remove_file(&original);
            guardar(true)
        })
        .map(|_| t.cache.aparar(t.limite, &t.protegidas))
        .map_err(Falha::Servidor);
    Resposta {
        credencial: Some(credencial),
        resultado,
    }
}

/// O Furinar não abre o formato original: pede ao servidor em MP3.
fn precisa_converter(faixa: &Faixa) -> bool {
    !faixa.sufixo.is_empty()
        && !track::e_arquivo_audio(&Path::new("a").with_extension(&faixa.sufixo))
}

/// O arquivo de onde a faixa toca: ela mesma ou, se é do servidor, o do
/// cache (`None` se ainda não foi baixada).
pub(crate) fn arquivo(estado: &EstadoAudio, caminho: &Path) -> Option<PathBuf> {
    let chave = chave_caminho(caminho);
    if !remotas::e_remota(&chave) {
        return Some(caminho.to_path_buf());
    }
    let faixa = estado.remotas.origem(&chave)?;
    estado.baixador.cache.as_ref()?.achar(&chave, faixa)
}

/// A atual e a próxima não saem do cache.
fn protegidas(estado: &mut EstadoAudio) -> Vec<String> {
    let mut chaves: Vec<String> = chave_atual(estado).into_iter().collect();
    chaves.extend(chave_da_proxima(estado));
    chaves.extend(estado.baixador.andamento.as_ref().map(|a| a.chave.clone()));
    chaves
}

/// `None` numa pasta local: ali nada vem do servidor, e ordenar a lista à
/// toa custaria.
fn chave_da_proxima(estado: &mut EstadoAudio) -> Option<String> {
    let lista = estado.pasta_reproducao?;
    if estado.pastas.get(lista)?.tipo == Tipo::Pasta {
        return None;
    }
    let indice = match &estado.engatilhada {
        Some(e) => e.indice,
        None => *proximas(estado, 1).first()?,
    };
    estado.pastas.get(lista)?.chave_faixa(indice)
}

/// Começa a baixar a faixa, no lugar do que estiver baixando. Já é ela: fica
/// o que está em andamento.
fn pedir(estado: &mut EstadoAudio, chave: &str) -> Result<(), Falha> {
    let em_andamento = estado.baixador.andamento.as_ref();
    if em_andamento.is_some_and(|a| a.chave == chave) {
        return Ok(());
    }
    cancelar_download(estado);
    let conta = estado
        .servidor
        .salvo
        .clone()
        .filter(|c| remotas::codigo_da_faixa(chave) == Some(&c.codigo))
        .ok_or(Falha::SemConta)?;
    let faixa = estado
        .remotas
        .origem(chave)
        .cloned()
        .ok_or(Falha::Servidor(subsonic::Erro::NaoEncontrado))?;
    let cache = estado
        .baixador
        .cache
        .clone()
        .ok_or_else(|| Falha::Servidor(subsonic::Erro::Disco("sem pasta de cache".into())))?;
    let mut protegidas = protegidas(estado);
    protegidas.push(chave.to_string());
    let marcha = Arc::new(Marcha::default());
    let trabalho = Trabalho {
        conta,
        credencial: estado.servidor.credencial.clone(),
        chave: chave.to_string(),
        faixa,
        cache,
        limite: u64::from(estado.baixador.limite_mb) << 20,
        protegidas,
        marcha: marcha.clone(),
    };
    let (tx, rx) = sync_channel(1);
    // Sem a thread, o canal nasce fechado e `receber` trata como falha
    if let Err(e) = std::thread::Builder::new()
        .name("furinar-download".into())
        .spawn(move || {
            let _ = tx.send(baixar(&trabalho, &cofre::Sistema));
        })
    {
        eprintln!("servidor de música: {e}");
    }
    estado.baixador.andamento = Some(Andamento {
        chave: chave.to_string(),
        marcha,
        rx,
    });
    Ok(())
}

/// A thread para no próximo bloco e apaga o pedaço dela.
fn cancelar_download(estado: &mut EstadoAudio) {
    if let Some(a) = estado.baixador.andamento.take() {
        a.marcha.cancelar();
    }
}

/// Ninguém mais quer tocar nada do servidor: sem espera e sem download.
pub(crate) fn cancelar(estado: &mut EstadoAudio) {
    estado.baixador.espera = None;
    cancelar_download(estado);
}

/// Outra faixa vai tocar: a espera acaba e, se o download era para ela, ele
/// também. O da próxima continua.
pub(crate) fn largar_espera(estado: &mut EstadoAudio, chave: &str) {
    if estado
        .baixador
        .espera
        .take()
        .is_some_and(|e| e.chave != chave)
    {
        cancelar_download(estado);
    }
}

/// O download que terminou, se terminou.
fn receber(estado: &mut EstadoAudio) -> Option<(String, Result<(), Falha>)> {
    let resposta = match estado.baixador.andamento.as_ref()?.rx.try_recv() {
        Ok(r) => r,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Resposta {
            credencial: None,
            resultado: Err(Falha::Servidor(subsonic::Erro::SemConexao(
                "o download parou no meio".into(),
            ))),
        },
    };
    let andamento = estado.baixador.andamento.take()?;
    // A conta pode ter sido trocada ou removida enquanto baixava
    let mesma_conta = estado
        .servidor
        .salvo
        .as_ref()
        .is_some_and(|c| remotas::codigo_da_faixa(&andamento.chave) == Some(&c.codigo));
    if mesma_conta && estado.servidor.credencial.is_none() {
        estado.servidor.credencial = resposta.credencial;
    }
    let resultado = resposta
        .resultado
        .map(|uso| estado.baixador.uso = Some(uso))
        .inspect_err(|falha| eprintln!("servidor de música: {falha:?}"));
    Some((andamento.chave, resultado))
}

/// Com a atual tocando, adianta o download da próxima. Se não der, quem
/// avisa é a vez dela.
fn adiantar_proxima(estado: &mut EstadoAudio) {
    let tocando = estado.audio_player.as_ref().is_some_and(|p| !p.is_paused());
    if !estado.baixador.conferir_proxima
        || !tocando
        || estado.modo_loop == 1
        || estado.baixador.andamento.is_some()
    {
        return;
    }
    estado.baixador.conferir_proxima = false;
    let Some(chave) = chave_da_proxima(estado).filter(|c| remotas::e_remota(c)) else {
        return;
    };
    if arquivo(estado, Path::new(&chave)).is_some() {
        return;
    }
    let _ = pedir(estado, &chave);
}

/// `Some(pausado)` enquanto a faixa atual está baixando.
pub(crate) fn esperando(estado: &EstadoAudio) -> Option<bool> {
    estado.baixador.espera.as_ref().map(|e| e.pausado)
}

/// Pausa e Play enquanto baixa: vale para quando chegar.
pub(crate) fn pausar_espera(estado: &mut EstadoAudio, pausado: bool) {
    if let Some(e) = &mut estado.baixador.espera {
        e.pausado = pausado;
    }
}

/// Seek enquanto baixa. `false` = nada em espera.
pub(crate) fn mover_espera(estado: &mut EstadoAudio, alvo: u64) -> bool {
    let Some(e) = &mut estado.baixador.espera else {
        return false;
    };
    e.alvo = alvo;
    estado.tempo_decorrido = alvo as f64;
    estado.ultimo_segundo = alvo;
    true
}

/// No lugar do tempo enquanto a faixa baixa: "Carregando… 43%".
pub(crate) fn texto_da_espera(estado: &EstadoAudio) -> Option<String> {
    let e = estado.baixador.espera.as_ref()?;
    let mut texto = tradutor(estado)("srv_track_loading");
    if let Some(p) = estado
        .baixador
        .andamento
        .as_ref()
        .filter(|a| a.chave == e.chave)
        .and_then(|a| a.marcha.porcento())
    {
        texto.push_str(&format!(" {p}%"));
    }
    Some(texto)
}

/// A faixa atual não está no cache: baixa e toca quando chegar.
pub(crate) fn esperar(
    estado: &mut EstadoAudio,
    ui: &MainWindow,
    chave: &str,
    alvo: u64,
    pausado: bool,
) {
    estado.baixador.espera = Some(Espera {
        chave: chave.to_string(),
        alvo,
        pausado,
    });
    estado.tempo_decorrido = alvo as f64;
    estado.ultimo_segundo = alvo;
    // Até o arquivo chegar, a duração é a que o servidor disse
    estado.duracao_total_secs = estado
        .remotas
        .origem(chave)
        .map_or(0, |f| u64::from(f.duracao));
    estado.duracao_de = None;
    match pedir(estado, chave) {
        Ok(()) => {
            publicar_tempo(estado, ui);
            publicar_play_pause(estado, ui, !pausado);
        }
        Err(falha) => falhou(estado, ui, &falha),
    }
}

/// O arquivo do cache não abriu (estragou no disco): o Play baixa de novo.
pub(crate) fn descartar(estado: &EstadoAudio, chave: &str) {
    if let Some(arquivo) = arquivo(estado, Path::new(chave)) {
        let _ = fs::remove_file(arquivo);
    }
}

/// Por que não tocou. Curto e com o nome no fim: o aviso tem uma linha, some
/// logo, e corta o que não cabe. O detalhe já foi para o stderr.
fn aviso(falha: &Falha, nome: &str, t: &dyn Fn(&str) -> String) -> String {
    use subsonic::Erro;
    let chave = match falha {
        Falha::SemConta => "play_srv_account",
        Falha::FaltaSenha | Falha::Servidor(Erro::Login | Erro::SemToken) => "play_srv_login",
        Falha::Servidor(e) => match e {
            Erro::SemConexao(_) | Erro::TempoEsgotado => "play_srv_offline",
            Erro::NaoEncontrado => "play_srv_gone",
            Erro::Recusa(_) => "play_srv_refused",
            Erro::Disco(_) => "play_srv_disk",
            Erro::Http(n) => {
                return t("play_srv_http")
                    .replace("{n}", &n.to_string())
                    .replace("{nome}", nome);
            }
            _ => "play_srv_odd",
        },
    };
    t(chave).replace("{nome}", nome)
}

/// A atual não veio. Sumiu do servidor: vai para a seguinte. Sem rede, sem
/// conta...: para nela, e o Play tenta de novo.
fn falhou(estado: &mut EstadoAudio, ui: &MainWindow, falha: &Falha) {
    let Some(espera) = estado.baixador.espera.take() else {
        return;
    };
    publicar_tempo(estado, ui);
    publicar_play_pause(estado, ui, false);
    let t = tradutor(estado);
    let nome = estado
        .remotas
        .origem(&espera.chave)
        .map(|f| f.titulo.clone())
        .unwrap_or_default();
    avisar(ui, &aviso(falha, &nome, &t));
    let sumiu = matches!(
        falha,
        Falha::Servidor(subsonic::Erro::NaoEncontrado | subsonic::Erro::Recusa(_))
    );
    if !sumiu {
        return;
    }
    estado.baixador.pulos += 1;
    let faixas = ordem_reproducao(estado).map_or(0, |(_, ordem)| ordem.len());
    if estado.baixador.pulos >= faixas.min(MAIOR_PULO) {
        estado.baixador.pulos = 0;
        return;
    }
    tocar_proxima_manual(estado, ui);
    if espera.pausado {
        pausar(estado, ui);
    }
}

/// A faixa começou a tocar.
pub(crate) fn tocou(estado: &mut EstadoAudio) {
    estado.baixador.pulos = 0;
    estado.baixador.conferir_proxima = true;
}

/// Timer de 250 ms.
pub(crate) fn processar(estado: &mut EstadoAudio, ui: &MainWindow) {
    if let Some(rx) = &estado.baixador.medida {
        match rx.try_recv() {
            Ok(uso) => {
                estado.baixador.uso = Some(uso);
                estado.baixador.medida = None;
                publicar_cache(estado, ui);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => estado.baixador.medida = None,
        }
    }
    if let Some((chave, resultado)) = receber(estado) {
        let esperada = estado
            .baixador
            .espera
            .as_ref()
            .is_some_and(|e| e.chave == chave);
        match resultado {
            Ok(()) => {
                publicar_cache(estado, ui);
                if esperada {
                    chegou(estado, ui);
                }
            }
            Err(falha) if esperada => falhou(estado, ui, &falha),
            Err(_) => {}
        }
        if estado.baixador.andamento.is_none() {
            // O cliente HTTP e a thread já se foram
            Timer::single_shot(Duration::from_millis(500), memoria::aparar);
        }
    } else if let Some(texto) = texto_da_espera(estado)
        && ui.get_texto_tempo() != texto.as_str()
    {
        ui.set_texto_tempo(texto.into());
    }
    adiantar_proxima(estado);
}

/// A faixa esperada está no cache: toca, e o que vem dentro do arquivo
/// (letra e capa) aparece.
fn chegou(estado: &mut EstadoAudio, ui: &MainWindow) {
    let Some(espera) = estado.baixador.espera.take() else {
        return;
    };
    executar_seek(estado, ui, espera.alvo, espera.pausado);
    if estado.letra_atual.is_empty()
        && let Some(caminho) = caminho_atual(estado)
    {
        carregar_letra(estado, ui, &caminho, espera.alvo as f64);
    }
    ui.set_mini_chave(SharedString::new());
    atualizar_imersivo(estado, ui);
}

/// O servidor saiu das configurações. O que já está no cache continua
/// tocando.
pub(crate) fn conta_removida(estado: &mut EstadoAudio, ui: &MainWindow) {
    if estado.baixador.espera.is_some() {
        stop_music(estado, ui);
    } else {
        cancelar(estado);
    }
}

/// "312 MB", "1,4 GB".
fn tamanho(bytes: u64, idioma: &str) -> String {
    let mb = bytes.div_ceil(1 << 20);
    if mb < 1024 {
        return format!("{mb} MB");
    }
    let texto = format!("{:.1}", mb as f64 / 1024.0);
    let texto = texto.trim_end_matches(".0");
    let virgula = if idioma == "pt-br" { "," } else { "." };
    format!("{} GB", texto.replace('.', virgula))
}

/// A linha do cache no cartão do servidor. Sem servidor, só aparece se
/// sobrou alguma coisa.
pub(crate) fn publicar_cache(estado: &EstadoAudio, ui: &MainWindow) {
    let t = tradutor(estado);
    let uso = estado.baixador.uso.unwrap_or(0);
    let texto = if estado.servidor.salvo.is_some() || uso > 0 {
        t("srv_cache").replace("{uso}", &tamanho(uso, &estado.idioma))
    } else {
        String::new()
    };
    let limite = tamanho(u64::from(estado.baixador.limite_mb) << 20, &estado.idioma);
    let cartao = ui.global::<ServidorUi>();
    cartao.set_cache_texto(texto.into());
    cartao.set_cache_limite(t("srv_cache_limit").replace("{limite}", &limite).into());
}

/// Mede o cache (ou o esvazia, menos a atual e a próxima) numa thread: o
/// disco pode estar ocupado.
fn medir(estado: &mut EstadoAudio, limpar: bool) {
    let Some(cache) = estado.baixador.cache.clone() else {
        return;
    };
    let limite = if limpar { 0 } else { u64::MAX };
    let protegidas = protegidas(estado);
    let (tx, rx) = sync_channel(1);
    let criada = std::thread::Builder::new()
        .name("furinar-cache".into())
        .spawn(move || {
            let _ = tx.send(cache.aparar(limite, &protegidas));
        });
    estado.baixador.medida = criada.is_ok().then_some(rx);
}

fn proximo_limite(atual: u32) -> u32 {
    OPCOES_LIMITE
        .into_iter()
        .find(|&o| o > atual)
        .unwrap_or(OPCOES_LIMITE[0])
}

/// Liga os callbacks da linha do cache.
pub(crate) fn ligar(ui: &MainWindow, estado: &Rc<RefCell<EstadoAudio>>) {
    let cartao = ui.global::<ServidorUi>();
    {
        let estado = estado.clone();
        cartao.on_medir_cache(move || {
            // Vem do `init` do cartão, quando a tela o monta: nunca derrubar
            // o app por isso
            if let Ok(mut e) = estado.try_borrow_mut() {
                medir(&mut e, false);
            }
        });
    }
    {
        let estado = estado.clone();
        cartao.on_limpar_cache(move || medir(&mut estado.borrow_mut(), true));
    }
    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        cartao.on_mudar_limite(move || {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            // Vale a partir do próximo download: quem passa por um limite
            // menor a caminho do que quer não perde nada
            e.baixador.limite_mb = proximo_limite(e.baixador.limite_mb);
            publicar_cache(&e, &ui);
            salvar_configuracao(&e);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cofre::falso::Memoria;
    use crate::servidor_falso::{Resposta as Http, ServidorFalso};
    use crate::subsonic::{Erro, Playlist};

    /// Pasta de cache que some no fim do teste.
    struct Pasta(PathBuf);
    impl Pasta {
        fn nova(nome: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "furinar-teste-baixador-{nome}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&p);
            Self(p)
        }
    }
    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn faixa(id: &str, sufixo: &str) -> Faixa {
        Faixa {
            id: id.into(),
            titulo: id.to_uppercase(),
            artista: None,
            album: None,
            numero: 0,
            duracao: 200,
            adicionado: 0,
            ganho: None,
            tamanho: 1000,
            sufixo: sufixo.into(),
            capa: None,
        }
    }

    /// Uma playlist do servidor aberta, com a primeira faixa como atual.
    fn estado(s: &ServidorFalso, pasta: &Pasta, ids: &[&str]) -> EstadoAudio {
        let mut e = EstadoAudio {
            idioma: "pt-br".into(),
            ..Default::default()
        };
        e.servidor.salvo = Some(ServidorSalvo {
            codigo: "c".into(),
            endereco: s.endereco.clone(),
            usuario: "ana".into(),
            no_cofre: false,
        });
        e.servidor.credencial = Some(Credencial::da_senha("x"));
        e.baixador.cache = Some(Cache::novo(pasta.0.clone()));
        e.remotas.abrir("c", "p", "P");
        e.remotas.atualizar(
            "c",
            Playlist {
                id: "p".into(),
                nome: "P".into(),
                faixas: ids.iter().map(|id| faixa(id, "mp3")).collect(),
            },
        );
        let mut aba = PastaMusical::remota(e.remotas.aberta("c", "p").unwrap());
        aba.tracks = ids
            .iter()
            .map(|id| e.remotas.faixa(&chave(id)).unwrap())
            .collect();
        aba.carregada = true;
        e.pastas.push(aba);
        e.pasta_reproducao = Some(0);
        e.indice_atual = Some(0);
        e.arquivo_atual = Some(chave(ids[0]));
        e
    }

    fn chave(id: &str) -> String {
        remotas::chave_da_faixa("c", id)
    }

    fn musica() -> Http {
        let corpo = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.mp3"));
        Http::Http(200, vec!["Content-Type: audio/mpeg".into()], corpo.unwrap())
    }

    fn terminar(e: &mut EstadoAudio) -> (String, Result<(), Falha>) {
        for _ in 0..500 {
            if let Some(r) = receber(e) {
                return r;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("o download não terminou");
    }

    fn ate(pronto: impl Fn() -> bool) {
        for _ in 0..400 {
            if pronto() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("não aconteceu");
    }

    fn tocando(e: &mut EstadoAudio) {
        let (mixer, _) = rodio::mixer::mixer(
            std::num::NonZero::new(2).unwrap(),
            std::num::NonZero::new(48000).unwrap(),
        );
        e.audio_player = Some(Player::connect_new(&mixer));
        tocou(e);
    }

    fn pedidos(s: &ServidorFalso) -> Vec<String> {
        s.recebidos()
            .iter()
            .filter_map(|r| r.campo("id").map(String::from))
            .collect()
    }

    #[test]
    fn baixa_com_o_token_do_cofre() {
        let s = ServidorFalso::novo(|_| musica());
        let pasta = Pasta::nova("cofre");
        let e = estado(&s, &pasta, &["a"]);
        let trabalho = |no_cofre| Trabalho {
            conta: ServidorSalvo {
                no_cofre,
                ..e.servidor.salvo.clone().unwrap()
            },
            credencial: None,
            chave: chave("a"),
            faixa: faixa("a", "mp3"),
            cache: Cache::novo(pasta.0.clone()),
            limite: 1 << 20,
            protegidas: Vec::new(),
            marcha: Arc::default(),
        };
        let cofre = Memoria::novo();
        let r = baixar(&trabalho(false), &cofre);
        assert_eq!(r.resultado, Err(Falha::FaltaSenha));
        assert!(s.recebidos().is_empty());

        let credencial = Credencial::da_senha("x");
        cofre.guardar("c", &credencial.texto()).unwrap();
        let r = baixar(&trabalho(true), &cofre);
        assert_eq!(r.resultado, Ok(2263));
        assert!(r.credencial == Some(credencial));
        assert!(arquivo(&e, Path::new(&chave("a"))).is_some());
    }

    /// Um m4a pode ser AAC (toca) ou ALAC (não toca): só abrindo para saber.
    /// Quem abre é a thread do download, nunca a da interface.
    #[test]
    fn original_que_nao_abre_vem_convertido() {
        let s = ServidorFalso::novo(|r| {
            if r.campo("format") == Some("raw") {
                Http::Http(200, vec!["Content-Type: audio/mp4".into()], vec![9; 5000])
            } else {
                musica()
            }
        });
        let pasta = Pasta::nova("converte");
        let mut e = estado(&s, &pasta, &["a"]);
        pedir(&mut e, &chave("a")).unwrap();
        assert_eq!(terminar(&mut e), (chave("a"), Ok(())));
        let formatos: Vec<_> = s
            .recebidos()
            .iter()
            .map(|r| r.campo("format").unwrap().to_string())
            .collect();
        assert_eq!(formatos, ["raw", "mp3"]);
        // Do original não fica nada
        assert_eq!(e.baixador.uso, Some(2263));
        let guardado = arquivo(&e, Path::new(&chave("a"))).unwrap();
        assert!(Decodificado::abrir(&guardado).is_some());
    }

    /// Faixa local continua sendo o próprio arquivo.
    #[test]
    fn arquivo_de_onde_toca() {
        let s = ServidorFalso::novo(|_| musica());
        let pasta = Pasta::nova("arquivo");
        let mut e = estado(&s, &pasta, &["a"]);
        let local = Path::new("/m/a.mp3");
        assert_eq!(arquivo(&e, local).as_deref(), Some(local));
        assert_eq!(arquivo(&e, Path::new(&chave("a"))), None);
        pedir(&mut e, &chave("a")).unwrap();
        assert_eq!(terminar(&mut e), (chave("a"), Ok(())));
        let achado = arquivo(&e, Path::new(&chave("a"))).unwrap();
        assert!(achado.starts_with(&pasta.0));
        // Uma que o app não conhece
        assert_eq!(arquivo(&e, Path::new(&chave("zz"))), None);
    }

    #[test]
    fn um_download_de_cada_vez() {
        let s = ServidorFalso::novo(|r| {
            if r.campo("id") == Some("a") {
                Http::Lenta {
                    corpo: vec![7; 100000],
                    bloco: 1000,
                    pausa: Duration::from_millis(20),
                }
            } else {
                musica()
            }
        });
        let pasta = Pasta::nova("um");
        let mut e = estado(&s, &pasta, &["a", "b"]);
        pedir(&mut e, &chave("a")).unwrap();
        ate(|| !pedidos(&s).is_empty());
        // De novo a mesma: segue o que já está vindo
        pedir(&mut e, &chave("a")).unwrap();
        // Outra: a primeira é largada, e nada dela fica no disco
        pedir(&mut e, &chave("b")).unwrap();
        assert_eq!(terminar(&mut e), (chave("b"), Ok(())));
        assert_eq!(pedidos(&s), ["a", "b"]);
        ate(|| fs::read_dir(&pasta.0).unwrap().count() == 1);
        assert_eq!(arquivo(&e, Path::new(&chave("a"))), None);
    }

    #[test]
    fn sem_a_conta_do_servidor_nao_ha_de_onde_baixar() {
        let s = ServidorFalso::novo(|_| musica());
        let pasta = Pasta::nova("conta");
        let mut e = estado(&s, &pasta, &["a"]);
        // Favorita de um servidor que foi trocado por outro
        e.servidor.salvo.as_mut().unwrap().codigo = "outro".into();
        assert_eq!(pedir(&mut e, &chave("a")), Err(Falha::SemConta));
        e.servidor.salvo = None;
        assert_eq!(pedir(&mut e, &chave("a")), Err(Falha::SemConta));
        assert!(s.recebidos().is_empty());
    }

    #[test]
    fn adianta_so_a_proxima_e_so_tocando() {
        let s = ServidorFalso::novo(|_| musica());
        let pasta = Pasta::nova("proxima");
        let mut e = estado(&s, &pasta, &["a", "b", "c"]);
        e.baixador.conferir_proxima = true;
        adiantar_proxima(&mut e);
        assert!(e.baixador.andamento.is_none(), "parado não baixa");
        tocando(&mut e);
        e.modo_loop = 1;
        adiantar_proxima(&mut e);
        assert!(e.baixador.andamento.is_none(), "repetindo a mesma");
        e.modo_loop = 0;
        adiantar_proxima(&mut e);
        assert_eq!(terminar(&mut e), (chave("b"), Ok(())));
        // Já está no cache: não pede de novo
        e.baixador.conferir_proxima = true;
        adiantar_proxima(&mut e);
        assert!(e.baixador.andamento.is_none());
        assert_eq!(pedidos(&s), ["b"]);
        // Na última, em ordem, não há próxima
        e.indice_atual = Some(2);
        e.arquivo_atual = Some(chave("c"));
        e.baixador.conferir_proxima = true;
        adiantar_proxima(&mut e);
        assert!(e.baixador.andamento.is_none());
    }

    /// A próxima não veio: ninguém está esperando por ela, e insistir a cada
    /// 250 ms seria martelar o servidor.
    #[test]
    fn falha_ao_adiantar_nao_insiste() {
        let s = ServidorFalso::novo(|_| Http::Http(502, vec![], vec![]));
        let pasta = Pasta::nova("insiste");
        let mut e = estado(&s, &pasta, &["a", "b"]);
        tocando(&mut e);
        adiantar_proxima(&mut e);
        let (_, r) = terminar(&mut e);
        assert_eq!(r, Err(Falha::Servidor(Erro::Http(502))));
        adiantar_proxima(&mut e);
        assert!(e.baixador.andamento.is_none());
        assert_eq!(pedidos(&s).len(), 1);
    }

    #[test]
    fn o_que_toca_e_o_que_vem_ficam_no_cache() {
        let s = ServidorFalso::novo(|_| musica());
        let pasta = Pasta::nova("protege");
        let mut e = estado(&s, &pasta, &["a", "b", "c"]);
        let cache = e.baixador.cache.clone().unwrap();
        let guardar = |id: &str| {
            cache
                .guardar(&chave(id), &faixa(id, "mp3"), false, |d| {
                    d.write_all(&[7; 1000]).unwrap();
                    Ok(())
                })
                .unwrap()
        };
        let arquivos = ["a", "b", "c"].map(guardar);
        medir(&mut e, true);
        let uso = e.baixador.medida.take().unwrap().recv().unwrap();
        assert_eq!(uso, 2000);
        assert_eq!(arquivos.map(|a| a.exists()), [true, true, false]);
        medir(&mut e, false);
        assert_eq!(e.baixador.medida.take().unwrap().recv(), Ok(2000));
    }

    #[test]
    fn converte_so_o_que_o_furinar_nao_toca() {
        for toca in ["mp3", "flac", "opus", "OGG", "m4a", "wav", ""] {
            assert!(!precisa_converter(&faixa("a", toca)), "{toca}");
        }
        for nao in ["ape", "wma", "wv", "dsf"] {
            assert!(precisa_converter(&faixa("a", nao)), "{nao}");
        }
    }

    #[test]
    fn espera_guarda_o_seek_a_pausa_e_o_andamento() {
        let s = ServidorFalso::novo(|_| Http::Lenta {
            corpo: vec![7; 10000],
            bloco: 1000,
            pausa: Duration::from_millis(50),
        });
        let pasta = Pasta::nova("espera");
        let mut e = estado(&s, &pasta, &["a"]);
        assert_eq!((esperando(&e), texto_da_espera(&e)), (None, None));
        assert!(!mover_espera(&mut e, 9));
        e.baixador.espera = Some(Espera {
            chave: chave("a"),
            alvo: 0,
            pausado: false,
        });
        assert_eq!(texto_da_espera(&e).as_deref(), Some("Carregando…"));
        pausar_espera(&mut e, true);
        assert!(mover_espera(&mut e, 42));
        assert_eq!(esperando(&e), Some(true));
        assert_eq!(e.baixador.espera.as_ref().unwrap().alvo, 42);
        assert_eq!(e.tempo_decorrido, 42.0);
        pedir(&mut e, &chave("a")).unwrap();
        ate(|| texto_da_espera(&e).is_some_and(|t| t.ends_with('%')));
        // Outra faixa vai tocar: nem a espera nem o download dela ficam
        largar_espera(&mut e, "/m/a.mp3");
        assert!(e.baixador.espera.is_none() && e.baixador.andamento.is_none());
    }

    #[test]
    fn toda_falha_tem_um_aviso_que_cabe_numa_linha() {
        for idioma in ["pt-br", "en"] {
            let lang = translations::get_translations(idioma);
            let t = |k: &str| lang.get(k).copied().unwrap_or("").to_string();
            for falha in [
                Falha::SemConta,
                Falha::FaltaSenha,
                Falha::Servidor(Erro::Login),
                Falha::Servidor(Erro::SemConexao("x".into())),
                Falha::Servidor(Erro::NaoEncontrado),
                Falha::Servidor(Erro::Recusa("x".into())),
                Falha::Servidor(Erro::Disco("x".into())),
                Falha::Servidor(Erro::Http(502)),
                Falha::Servidor(Erro::Certificado),
            ] {
                let texto = aviso(&falha, "Nome", &t);
                assert!(texto.ends_with("“Nome”"), "{falha:?}: {texto:?}");
                assert!(texto.chars().count() < 60, "{texto:?}");
                assert!(!texto.contains('{'), "{texto:?}");
            }
        }
    }

    #[test]
    fn limite_e_tamanhos() {
        assert_eq!(proximo_limite(2048), 5120);
        assert_eq!(proximo_limite(20480), 512);
        assert_eq!(proximo_limite(3000), 5120);
        assert_eq!(tamanho(0, "pt-br"), "0 MB");
        assert_eq!(tamanho(1, "pt-br"), "1 MB");
        assert_eq!(tamanho(2 << 30, "pt-br"), "2 GB");
        assert_eq!(tamanho(1500 << 20, "pt-br"), "1,5 GB");
        assert_eq!(tamanho(1500 << 20, "en"), "1.5 GB");
    }
}
