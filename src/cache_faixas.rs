//! As faixas do servidor de música guardadas em disco, em
//! `~/.cache/furinar/faixas`: o que toca é sempre um destes arquivos. Quando
//! passam do limite, saem as que ficaram mais tempo sem tocar.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::subsonic::{Erro, Faixa};

/// Um `.parte` mais velho que isto ficou de um app fechado no meio do
/// download.
const PARTE_ABANDONADA: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone)]
pub struct Cache {
    pasta: PathBuf,
}

/// Nome comum aos arquivos de uma faixa. Hash e não o id: há servidor com
/// ids que só diferem na caixa, e o Windows não os distinguiria.
fn prefixo(chave: &str) -> String {
    format!("{:x}-", md5::compute(chave))
}

/// O tamanho entra no nome: o arquivo trocado no servidor é outro aqui.
fn nome(chave: &str, faixa: &Faixa, mp3: bool) -> String {
    let sufixo = if mp3 { "mp3" } else { faixa.sufixo.as_str() };
    let mut nome = format!("{}{}", prefixo(chave), faixa.tamanho);
    if (1..=8).contains(&sufixo.len()) && sufixo.bytes().all(|b| b.is_ascii_alphanumeric()) {
        nome.push('.');
        nome.push_str(&sufixo.to_ascii_lowercase());
    }
    nome
}

fn erro_de_disco(erro: std::io::Error) -> Erro {
    Erro::Disco(erro.to_string())
}

impl Cache {
    pub fn novo(pasta: PathBuf) -> Self {
        Self { pasta }
    }

    /// O cache do usuário (`None` sem uma pasta para ele).
    pub fn do_sistema() -> Option<Self> {
        crate::miniaturas::pasta_cache_furinar().map(|p| Self::novo(p.join("faixas")))
    }

    /// O arquivo da faixa: o original ou, na falta, o que o servidor
    /// converteu.
    pub fn achar(&self, chave: &str, faixa: &Faixa) -> Option<PathBuf> {
        [false, true]
            .map(|mp3| self.pasta.join(nome(chave, faixa, mp3)))
            .into_iter()
            .find(|a| a.is_file())
    }

    /// Guarda o que `baixar` escrever. O arquivo só ganha o nome da faixa
    /// depois de inteiro.
    pub fn guardar(
        &self,
        chave: &str,
        faixa: &Faixa,
        mp3: bool,
        baixar: impl FnOnce(&mut dyn Write) -> Result<(), Erro>,
    ) -> Result<PathBuf, Erro> {
        // Um download cancelado pode ainda estar terminando quando o mesmo
        // recomeça: cada um no seu
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        fs::create_dir_all(&self.pasta).map_err(erro_de_disco)?;
        let nome = nome(chave, faixa, mp3);
        let destino = self.pasta.join(&nome);
        let parte = self.pasta.join(format!(
            "{nome}.{}-{}.parte",
            std::process::id(),
            NUMERO.fetch_add(1, Ordering::Relaxed)
        ));
        let resultado = File::create(&parte)
            .map_err(erro_de_disco)
            .and_then(|mut arquivo| baixar(&mut arquivo))
            .and_then(|()| fs::rename(&parte, &destino).map_err(erro_de_disco));
        if let Err(erro) = resultado {
            let _ = fs::remove_file(&parte);
            return Err(erro);
        }
        Ok(destino)
    }

    /// Apaga as que ficaram mais tempo sem tocar até caber em `limite`
    /// bytes, menos as `protegidas` (chaves). Devolve quanto ficou.
    pub fn aparar(&self, limite: u64, protegidas: &[String]) -> u64 {
        let Ok(entradas) = fs::read_dir(&self.pasta) else {
            return 0;
        };
        let protegidas: Vec<String> = protegidas.iter().map(|c| prefixo(c)).collect();
        let mut arquivos = Vec::new();
        let mut total = 0;
        for entrada in entradas.flatten() {
            let Ok(meta) = entrada.metadata() else {
                continue;
            };
            let usado = meta.modified().unwrap_or(UNIX_EPOCH);
            let nome = entrada.file_name().to_string_lossy().into_owned();
            if nome.ends_with(".parte") {
                if usado.elapsed().is_ok_and(|idade| idade > PARTE_ABANDONADA) {
                    let _ = fs::remove_file(entrada.path());
                }
            } else if meta.is_file() {
                total += meta.len();
                if !protegidas.iter().any(|p| nome.starts_with(p)) {
                    arquivos.push((usado, meta.len(), entrada.path()));
                }
            }
        }
        arquivos.sort_unstable();
        for (_, tamanho, caminho) in arquivos {
            if total <= limite {
                break;
            }
            if fs::remove_file(&caminho).is_ok() {
                total -= tamanho;
            }
        }
        total
    }
}

/// A faixa vai tocar: passa a ser a última a sair do cache.
pub fn marcar_uso(arquivo: &Path) {
    let agora = SystemTime::now();
    let _ = File::options()
        .write(true)
        .open(arquivo)
        .and_then(|a| a.set_modified(agora));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pasta(Cache);
    impl Pasta {
        fn nova(nome: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "furinar-teste-faixas-{nome}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&p);
            Self(Cache::novo(p))
        }

        fn nomes(&self) -> Vec<String> {
            fs::read_dir(&self.0.pasta)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        }

        /// Guarda `tamanho` bytes, usados pela última vez há `horas`.
        fn com(&self, chave: &str, tamanho: usize, horas: u64) -> PathBuf {
            let arquivo = self
                .0
                .guardar(chave, &faixa("mp3"), false, |d| {
                    d.write_all(&vec![1; tamanho]).unwrap();
                    Ok(())
                })
                .unwrap();
            envelhecer(&arquivo, horas);
            arquivo
        }
    }
    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.pasta);
        }
    }

    fn envelhecer(arquivo: &Path, horas: u64) {
        let quando = SystemTime::now() - Duration::from_secs(horas * 3600);
        File::options()
            .write(true)
            .open(arquivo)
            .unwrap()
            .set_modified(quando)
            .unwrap();
    }

    fn faixa(sufixo: &str) -> Faixa {
        Faixa {
            id: "a".into(),
            titulo: "A".into(),
            artista: None,
            album: None,
            numero: 0,
            duracao: 0,
            adicionado: 0,
            ganho: None,
            tamanho: 3,
            sufixo: sufixo.into(),
            capa: None,
        }
    }

    fn gravar(d: &mut dyn Write) -> Result<(), Erro> {
        d.write_all(b"abc").unwrap();
        Ok(())
    }

    #[test]
    fn guarda_e_acha_pela_faixa() {
        let p = Pasta::nova("acha");
        let f = faixa("Opus");
        assert_eq!(p.0.achar("subsonic://c/a", &f), None);
        let arquivo = p.0.guardar("subsonic://c/a", &f, false, gravar).unwrap();
        assert_eq!(fs::read(&arquivo).unwrap(), b"abc");
        assert_eq!(arquivo.extension().unwrap(), "opus");
        assert_eq!(p.0.achar("subsonic://c/a", &f), Some(arquivo.clone()));
        // Ids que só diferem na caixa são faixas diferentes, até no Windows
        assert_eq!(p.0.achar("subsonic://c/A", &f), None);
        // O arquivo mudou no servidor: o guardado é de outra versão
        let mut nova = f.clone();
        nova.tamanho = 4;
        assert_eq!(p.0.achar("subsonic://c/a", &nova), None);
        // A convertida serve quando o original não está
        let mp3 = p.0.guardar("subsonic://c/a", &nova, true, gravar).unwrap();
        assert_eq!(mp3.extension().unwrap(), "mp3");
        assert_eq!(p.0.achar("subsonic://c/a", &nova), Some(mp3));
    }

    /// O sufixo vem do servidor: não escolhe a pasta.
    #[test]
    fn sufixo_estranho_nao_sai_da_pasta() {
        let p = Pasta::nova("sufixo");
        for ruim in ["../../x", "a/b", "", "mp3\n", "muitolongodemais"] {
            let f = faixa(ruim);
            let a = p.0.guardar("subsonic://c/a", &f, false, gravar).unwrap();
            assert_eq!(a.parent(), Some(p.0.pasta.as_path()), "{ruim:?}");
            assert_eq!(p.0.achar("subsonic://c/a", &f), Some(a));
        }
    }

    #[test]
    fn download_que_falha_nao_deixa_nada() {
        let p = Pasta::nova("falha");
        let f = faixa("mp3");
        let r = p.0.guardar("subsonic://c/a", &f, false, |d| {
            d.write_all(b"ab").unwrap();
            // Enquanto baixa, ainda não é a faixa
            assert_eq!(p.0.achar("subsonic://c/a", &f), None);
            assert_eq!(p.nomes().len(), 1);
            Err(Erro::TempoEsgotado)
        });
        assert_eq!(r, Err(Erro::TempoEsgotado));
        assert!(p.nomes().is_empty());

        // Pasta que não dá para criar
        fs::remove_dir_all(&p.0.pasta).unwrap();
        fs::write(&p.0.pasta, b"").unwrap();
        let r = p.0.guardar("subsonic://c/a", &f, false, gravar);
        assert!(matches!(r, Err(Erro::Disco(_))), "{r:?}");
        fs::remove_file(&p.0.pasta).unwrap();
    }

    #[test]
    fn apara_as_que_ficaram_mais_tempo_sem_tocar() {
        let p = Pasta::nova("apara");
        let velha = p.com("subsonic://c/velha", 400, 9);
        let meio = p.com("subsonic://c/meio", 400, 5);
        let nova = p.com("subsonic://c/nova", 400, 1);
        // Cabe: fica tudo
        assert_eq!(p.0.aparar(1200, &[]), 1200);
        assert!(velha.exists());
        // Tocou agora: deixa de ser a mais velha
        marcar_uso(&velha);
        assert_eq!(p.0.aparar(1000, &[]), 800);
        assert!(velha.exists() && !meio.exists() && nova.exists());
        // A que toca e a próxima não saem, nem com o limite estourado
        let protegidas = ["subsonic://c/nova".to_string()];
        assert_eq!(p.0.aparar(100, &protegidas), 400);
        assert!(!velha.exists() && nova.exists());
        // Limpar é aparar até zero
        assert_eq!(p.0.aparar(0, &[]), 0);
        assert!(p.nomes().is_empty());
    }

    /// O app fechado no meio de um download deixa um pedaço para trás.
    #[test]
    fn pedaco_abandonado_some_e_o_de_agora_fica() {
        let p = Pasta::nova("pedaco");
        p.com("subsonic://c/a", 10, 0);
        let abandonado = p.0.pasta.join("x.mp3.1-2.parte");
        fs::write(&abandonado, b"abc").unwrap();
        envelhecer(&abandonado, 30);
        let agora = p.0.pasta.join("y.mp3.1-3.parte");
        fs::write(&agora, b"abc").unwrap();
        // Não contam no uso
        assert_eq!(p.0.aparar(1000, &[]), 10);
        assert!(!abandonado.exists() && agora.exists());
    }
}
