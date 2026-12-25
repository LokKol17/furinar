//! Cliente da API Subsonic (Navidrome, Gonic, Airsonic...).
//!
//! Bloqueante: nunca na thread da interface. A senha não sai daqui: vira um
//! par sal + token (`md5(senha + sal)`), que vai só no corpo do POST. Na URL
//! ele acabaria no log do servidor, no de um proxy ou numa mensagem de erro.

use std::error::Error as _;
use std::io::Read;
use std::time::Duration;

use reqwest::Url;
use serde_json::Value;

/// Versão da API que o Furinar fala (a do login por token é a 1.13).
const VERSAO_API: &str = "1.16.1";
const TEMPO_CONEXAO: Duration = Duration::from_secs(10);
const TEMPO_LIMITE: Duration = Duration::from_secs(30);
/// Maior resposta aceita: uma playlist de 10 mil faixas dá uns 10 MB.
const MAIOR_RESPOSTA: u64 = 64 * 1024 * 1024;

/// O que prova a conta ao servidor, no lugar da senha.
#[derive(Clone, PartialEq)]
pub struct Credencial {
    sal: String,
    token: String,
}

impl Credencial {
    /// Um sal novo a cada vez, como a API pede.
    pub fn da_senha(senha: &str) -> Self {
        let sal = format!("{:032x}", rand::random::<u128>());
        let token = format!("{:x}", md5::compute(format!("{senha}{sal}")));
        Self { sal, token }
    }

    /// Como vai para o cofre do sistema: "sal:token".
    pub fn texto(&self) -> String {
        format!("{}:{}", self.sal, self.token)
    }

    pub fn de_texto(texto: &str) -> Option<Self> {
        let (sal, token) = texto.split_once(':')?;
        (!sal.is_empty() && !token.is_empty()).then(|| Self {
            sal: sal.to_string(),
            token: token.to_string(),
        })
    }
}

/// Vale como a senha: não aparece nem num `{:?}` esquecido.
impl std::fmt::Debug for Credencial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credencial(..)")
    }
}

#[derive(Debug, PartialEq)]
pub enum Erro {
    /// Endereço que não dá para usar
    Endereco,
    /// Sem conexão, DNS, queda no meio...
    SemConexao(String),
    /// HTTPS com certificado que não confere (autoassinado, vencido...)
    Certificado,
    TempoEsgotado,
    /// O servidor manda para este outro endereço. Não segue: o POST levaria
    /// o token junto.
    Redireciona(String),
    /// Usuário ou senha errados
    Login,
    /// A conta não aceita token (LDAP em alguns servidores)
    SemToken,
    /// Respondeu, mas não com a API Subsonic
    NaoSubsonic,
    Http(u16),
    /// Outra recusa, com o motivo do servidor
    Recusa(String),
}

/// O endereço digitado vira a base da API, sem barra no fim. Sem esquema,
/// HTTPS. `None` se não é um endereço http(s), ou se traz usuário e senha
/// (iriam parar na configuração).
pub fn normalizar_endereco(texto: &str) -> Option<String> {
    let texto = texto.trim();
    let url = if texto.contains("://") {
        Url::parse(texto)
    } else {
        Url::parse(&format!("https://{texto}"))
    }
    .ok()?;
    let valida = matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none();
    valida.then(|| base(&url))
}

/// Origem e subpasta de um endereço, sem a parte da API (`/rest/...`) nem a
/// da página do Navidrome (`/app`).
fn base(url: &Url) -> String {
    let caminho = format!("{}/", url.path());
    let subpasta = ["/rest/", "/app/"]
        .iter()
        .filter_map(|p| caminho.find(p))
        .min()
        .map_or(caminho.as_str(), |i| &caminho[..i]);
    format!(
        "{}{}",
        url.origin().ascii_serialization(),
        subpasta.trim_end_matches('/')
    )
}

pub struct Cliente {
    http: reqwest::blocking::Client,
    /// "https://servidor/subpasta"
    endereco: String,
    usuario: String,
    credencial: Credencial,
}

impl Cliente {
    /// `endereco`: já normalizado.
    pub fn novo(endereco: &str, usuario: &str, credencial: &Credencial) -> Result<Self, Erro> {
        Self::com_tempo(endereco, usuario, credencial, TEMPO_LIMITE)
    }

    fn com_tempo(
        endereco: &str,
        usuario: &str,
        credencial: &Credencial,
        tempo: Duration,
    ) -> Result<Self, Erro> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(crate::rede::USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(TEMPO_CONEXAO)
            .timeout(tempo)
            .build()
            .map_err(erro_de_rede)?;
        Ok(Self {
            http,
            endereco: endereco.to_string(),
            usuario: usuario.to_string(),
            credencial: credencial.clone(),
        })
    }

    /// Confere endereço e conta; devolve o servidor ("Navidrome 0.60.3").
    pub fn ping(&self) -> Result<String, Erro> {
        let r = self.chamar("ping")?;
        let mut nome = r["type"].as_str().unwrap_or("subsonic").to_string();
        if let Some(inicial) = nome.get_mut(..1) {
            inicial.make_ascii_uppercase();
        }
        // "0.60.3 (34c6f12a)": o commit não interessa
        if let Some(versao) = r["serverVersion"]
            .as_str()
            .and_then(|v| v.split_whitespace().next())
        {
            nome.push(' ');
            nome.push_str(versao);
        }
        Ok(nome.chars().take(60).collect())
    }

    /// O conteúdo de `subsonic-response`, já conferido.
    fn chamar(&self, rota: &str) -> Result<Value, Erro> {
        let resposta = self
            .http
            .post(format!("{}/rest/{rota}.view", self.endereco))
            .form(&[
                ("u", self.usuario.as_str()),
                ("s", &self.credencial.sal),
                ("t", &self.credencial.token),
                ("v", VERSAO_API),
                ("c", "Furinar"),
                ("f", "json"),
            ])
            .send()
            .map_err(erro_de_rede)?;
        let status = resposta.status();
        if status.is_redirection() {
            let destino = resposta
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|l| l.to_str().ok())
                .and_then(|l| resposta.url().join(l).ok())
                .map(|u| base(&u))
                .unwrap_or_default();
            return Err(Erro::Redireciona(destino));
        }
        let mut corpo = Vec::new();
        resposta
            .take(MAIOR_RESPOSTA)
            .read_to_end(&mut corpo)
            .map_err(erro_de_leitura)?;
        // O erro da API vem com HTTP 200, mas há servidor que muda o status
        let mut json: Value = serde_json::from_slice(&corpo).unwrap_or_default();
        let conteudo = json["subsonic-response"].take();
        match conteudo["status"].as_str() {
            Some("ok") => Ok(conteudo),
            Some(_) => Err(recusa(&conteudo["error"])),
            None if status.is_success() || status.as_u16() == 404 => Err(Erro::NaoSubsonic),
            None => Err(Erro::Http(status.as_u16())),
        }
    }
}

fn recusa(erro: &Value) -> Erro {
    match erro["code"].as_i64() {
        Some(40) => Erro::Login,
        Some(41) => Erro::SemToken,
        codigo => Erro::Recusa(match erro["message"].as_str() {
            Some(m) if !m.is_empty() => m.chars().take(160).collect(),
            _ => codigo.map_or_else(|| "?".into(), |c| c.to_string()),
        }),
    }
}

/// Sem a URL na mensagem, e com a causa de verdade, que o reqwest esconde
/// atrás de "error sending request".
fn erro_de_rede(erro: reqwest::Error) -> Erro {
    if erro.is_timeout() {
        return Erro::TempoEsgotado;
    }
    let erro = erro.without_url();
    let mut texto = erro.to_string();
    let mut causa = erro.source();
    while let Some(c) = causa {
        texto = c.to_string();
        causa = c.source();
    }
    if texto.to_lowercase().contains("certificate") {
        return Erro::Certificado;
    }
    Erro::SemConexao(texto)
}

/// O corpo parou no meio: por dentro do erro de leitura vem o do reqwest.
fn erro_de_leitura(erro: std::io::Error) -> Erro {
    let tipo = erro.kind();
    match erro.into_inner().map(|e| e.downcast::<reqwest::Error>()) {
        Some(Ok(e)) => erro_de_rede(*e),
        _ if tipo == std::io::ErrorKind::TimedOut => Erro::TempoEsgotado,
        _ => Erro::SemConexao(tipo.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::servidor_falso::{Resposta, ServidorFalso};

    const SENHA: &str = "sésamo&abre=1";

    fn cliente(s: &ServidorFalso) -> (Cliente, Credencial) {
        let credencial = Credencial::da_senha(SENHA);
        let c = Cliente::com_tempo(
            &s.endereco,
            "ana & cia",
            &credencial,
            Duration::from_millis(700),
        );
        (c.expect("cliente"), credencial)
    }

    fn falhar(resposta: impl Fn() -> Resposta + Send + 'static) -> Erro {
        let s = ServidorFalso::novo(move |_| resposta());
        cliente(&s).0.ping().expect_err("deveria falhar")
    }

    /// token = md5(senha + sal), com um sal novo a cada vez.
    #[test]
    fn credencial_segue_a_api_e_nao_repete_o_sal() {
        let a = Credencial::da_senha(SENHA);
        let b = Credencial::da_senha(SENHA);
        assert_ne!(a.sal, b.sal);
        assert!(a.sal.len() >= 16);
        assert_eq!(
            a.token,
            format!("{:x}", md5::compute(format!("{SENHA}{}", a.sal)))
        );
        assert_eq!(Credencial::de_texto(&a.texto()), Some(a.clone()));
        for ruim in ["", "semdoispontos", ":t", "s:"] {
            assert_eq!(Credencial::de_texto(ruim), None, "{ruim:?}");
        }
        // Um `{:?}` esquecido num log não pode mostrar nada
        let visto = format!("{a:?}");
        assert!(!visto.contains(&a.sal) && !visto.contains(&a.token));
    }

    #[test]
    fn ping_diz_que_servidor_e() {
        let s = ServidorFalso::novo(|_| Resposta::ok(""));
        assert_eq!(cliente(&s).0.ping(), Ok("Navidrome 0.60.3".into()));
        // Servidor antigo: não diz o nome
        let s = ServidorFalso::novo(|_| {
            Resposta::json(r#"{"subsonic-response":{"status":"ok","version":"1.15.0"}}"#)
        });
        assert_eq!(cliente(&s).0.ping(), Ok("Subsonic".into()));
    }

    /// Nada que identifique a conta na URL nem nos cabeçalhos (vão parar em
    /// log de servidor e de proxy), e a senha em lugar nenhum.
    #[test]
    fn credenciais_so_no_corpo_do_post() {
        let s = ServidorFalso::novo(|_| Resposta::ok(""));
        let (c, credencial) = cliente(&s);
        c.ping().unwrap();
        let p = &s.recebidos()[0];
        assert_eq!(p.linha, "POST /rest/ping.view HTTP/1.1");
        assert_eq!(p.campo("u"), Some("ana+%26+cia"));
        assert_eq!(p.campo("s"), Some(credencial.sal.as_str()));
        assert_eq!(p.campo("t"), Some(credencial.token.as_str()));
        assert_eq!(p.campo("c"), Some("Furinar"));
        assert_eq!(p.campo("f"), Some("json"));
        assert!(p.campo("v").is_some() && p.campo("p").is_none());
        assert!(!p.cabecalhos.contains(&credencial.token));
        assert!(!p.cabecalhos.contains(&credencial.sal));
        assert!(!p.corpo.contains("samo"), "{}", p.corpo);
    }

    #[test]
    fn senha_errada_e_conta_sem_token() {
        assert_eq!(
            falhar(|| Resposta::erro(40, "Wrong username or password")),
            Erro::Login
        );
        assert_eq!(
            falhar(|| Resposta::erro(41, "Token authentication not supported")),
            Erro::SemToken
        );
        assert_eq!(
            falhar(|| Resposta::erro(60, "Trial over")),
            Erro::Recusa("Trial over".into())
        );
    }

    /// Seguir levaria o token para outro endereço.
    #[test]
    fn redirecionamento_e_recusado() {
        let outro = ServidorFalso::novo(|_| Resposta::ok(""));
        let destino = format!("{}/rest/ping.view?x=1", outro.endereco);
        for status in [301, 302, 307, 308] {
            let destino = destino.clone();
            let erro = falhar(move || {
                Resposta::Http(status, vec![format!("Location: {destino}")], Vec::new())
            });
            assert_eq!(erro, Erro::Redireciona(outro.endereco.clone()), "{status}");
        }
        assert!(outro.recebidos().is_empty());
    }

    #[test]
    fn endereco_que_nao_e_subsonic() {
        assert_eq!(
            falhar(|| Resposta::Http(200, vec![], b"<html>oi</html>".to_vec())),
            Erro::NaoSubsonic
        );
        assert_eq!(
            falhar(|| Resposta::Http(404, vec![], b"nada".to_vec())),
            Erro::NaoSubsonic
        );
        assert_eq!(
            falhar(|| Resposta::json(r#"{"ok":true}"#)),
            Erro::NaoSubsonic
        );
        assert_eq!(
            falhar(|| Resposta::Http(502, vec![], b"bad gateway".to_vec())),
            Erro::Http(502)
        );
    }

    #[test]
    fn queda_demora_e_servidor_fora() {
        let metade = br#"{"subsonic-response":{"status":"ok""#.to_vec();
        assert!(matches!(
            falhar(move || Resposta::Cortada(metade.clone())),
            Erro::SemConexao(_)
        ));
        assert_eq!(falhar(|| Resposta::Muda), Erro::TempoEsgotado);
        // Porta que acabou de fechar
        let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", porta.local_addr().unwrap());
        drop(porta);
        let credencial = Credencial::da_senha(SENHA);
        let erro = Cliente::novo(&endereco, "ana", &credencial)
            .unwrap()
            .ping()
            .unwrap_err();
        let texto = format!("{erro:?}");
        assert!(matches!(erro, Erro::SemConexao(_)), "{texto}");
        assert!(
            !texto.contains("/rest/") && !texto.contains("ana"),
            "{texto}"
        );
    }

    #[test]
    fn endereco_digitado_vira_a_base_da_api() {
        let n = |t: &str| normalizar_endereco(t);
        assert_eq!(
            n(" https://musica.casa/ "),
            Some("https://musica.casa".into())
        );
        assert_eq!(n("musica.casa"), Some("https://musica.casa".into()));
        assert_eq!(
            n("http://192.168.0.5:4533"),
            Some("http://192.168.0.5:4533".into())
        );
        // Navidrome numa subpasta; endereço copiado da API ou do navegador
        assert_eq!(
            n("https://casa.net/musica/"),
            Some("https://casa.net/musica".into())
        );
        assert_eq!(
            n("https://casa.net/musica/rest"),
            Some("https://casa.net/musica".into())
        );
        assert_eq!(
            n("https://casa.net/app/#/login"),
            Some("https://casa.net".into())
        );
        assert_eq!(n("https://casa.net/?a=b"), Some("https://casa.net".into()));
        for ruim in [
            "",
            "  ",
            "ftp://casa.net",
            "https://",
            "http://ana:senha@casa.net",
            "a b",
        ] {
            assert_eq!(n(ruim), None, "{ruim:?}");
        }
    }
}
