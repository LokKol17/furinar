//! Cliente da API Subsonic (Navidrome, Gonic, Airsonic...).
//!
//! Bloqueante: nunca na thread da interface. A senha não sai daqui: vira um
//! par sal + token (`md5(senha + sal)`), que vai só no corpo do POST. Na URL
//! ele acabaria no log do servidor, no de um proxy ou numa mensagem de erro.

use std::error::Error as _;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Versão da API que o Furinar fala (a do login por token é a 1.13).
const VERSAO_API: &str = "1.16.1";
const TEMPO_CONEXAO: Duration = Duration::from_secs(10);
const TEMPO_LIMITE: Duration = Duration::from_secs(30);
/// Maior resposta aceita: uma playlist de 10 mil faixas dá uns 10 MB.
const MAIOR_RESPOSTA: u64 = 64 * 1024 * 1024;
/// Há servidor que ignora o tamanho pedido e manda a capa original.
const MAIOR_CAPA: u64 = 16 * 1024 * 1024;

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
    /// O servidor não tem mais o que foi pedido
    NaoEncontrado,
    /// Outra recusa, com o motivo do servidor
    Recusa(String),
    /// Download interrompido por quem pediu
    Cancelado,
    /// Não deu para gravar o que chegou (disco cheio, pasta sem escrita...)
    Disco(String),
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

/// Uma playlist na lista do servidor.
#[derive(Clone, Debug, PartialEq)]
pub struct Resumo {
    pub id: String,
    pub nome: String,
    pub faixas: u32,
    /// Segundos
    pub duracao: u32,
    pub dono: String,
}

/// Uma playlist com as faixas, na ordem do servidor.
#[derive(Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub nome: String,
    pub faixas: Vec<Faixa>,
}

/// O que o Furinar guarda de uma faixa do servidor (`remotas.rs`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Faixa {
    pub id: String,
    pub titulo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artista: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// Disco × 1000 + faixa, como em `TrackInfo`
    #[serde(default)]
    pub numero: u32,
    #[serde(default)]
    pub duracao: u32,
    /// Quando entrou no servidor (segundos desde 1970)
    #[serde(default)]
    pub adicionado: u64,
    /// Fator linear do ReplayGain
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ganho: Option<f32>,
    /// Bytes do arquivo original (0 = o servidor não diz)
    #[serde(default)]
    pub tamanho: u64,
    /// Extensão do arquivo original, como veio
    #[serde(default)]
    pub sufixo: String,
    /// Id da capa no servidor (`Cliente::capa`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capa: Option<String>,
}

/// O andamento de um download, visto (e cancelado) de outra thread.
#[derive(Default)]
pub struct Marcha {
    recebido: AtomicU64,
    /// 0 = o servidor não diz
    total: AtomicU64,
    cancelada: AtomicBool,
}

impl Marcha {
    pub fn cancelar(&self) {
        self.cancelada.store(true, Ordering::Relaxed);
    }

    /// `None` enquanto não se sabe o total.
    pub fn porcento(&self) -> Option<u8> {
        let total = self.total.load(Ordering::Relaxed);
        let recebido = self.recebido.load(Ordering::Relaxed);
        (total > 0).then(|| (recebido.min(total) * 100 / total) as u8)
    }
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
        let r = self.chamar("ping", &[])?;
        let mut nome = r.tipo.unwrap_or_else(|| "subsonic".into());
        if let Some(inicial) = nome.get_mut(..1) {
            inicial.make_ascii_uppercase();
        }
        // "0.60.3 (34c6f12a)": o commit não interessa
        if let Some(versao) = r
            .versao
            .as_deref()
            .and_then(|v| v.split_whitespace().next())
        {
            nome.push(' ');
            nome.push_str(versao);
        }
        Ok(nome.chars().take(60).collect())
    }

    /// As playlists que a conta vê.
    pub fn playlists(&self) -> Result<Vec<Resumo>, Erro> {
        let r = self.chamar("getPlaylists", &[])?;
        // Conta sem playlist nenhuma: o objeto vem, vazio
        let playlists = r.playlists.ok_or(Erro::NaoSubsonic)?;
        Ok(playlists
            .playlist
            .into_iter()
            .filter_map(|p| {
                Some(Resumo {
                    id: texto(p.id)?,
                    nome: texto(p.name).unwrap_or_default(),
                    faixas: numero(&p.song_count),
                    duracao: numero(&p.duration),
                    dono: texto(p.owner).unwrap_or_default(),
                })
            })
            .collect())
    }

    pub fn playlist(&self, id: &str) -> Result<Playlist, Erro> {
        let r = self.chamar("getPlaylist", &[("id", id)])?;
        let p = r.playlist.ok_or(Erro::NaoSubsonic)?;
        Ok(Playlist {
            id: id.to_string(),
            nome: texto(p.name).unwrap_or_default(),
            faixas: p.entry.into_iter().filter_map(faixa).collect(),
        })
    }

    /// Baixa a faixa para `destino`: o arquivo original ou, com `mp3`,
    /// convertida pelo servidor. Só devolve `Ok` com ela inteira.
    pub fn baixar(
        &self,
        faixa: &Faixa,
        mp3: bool,
        destino: &mut dyn Write,
        marcha: &Marcha,
    ) -> Result<(), Erro> {
        let formato = if mp3 { "mp3" } else { "raw" };
        let mut resposta =
            self.pedir_arquivo("stream", &[("id", &faixa.id), ("format", formato)])?;
        // Sem o tamanho anunciado, vale o que veio com a playlist (o do
        // original: o da convertida é outro)
        let esperado = resposta
            .content_length()
            .unwrap_or(if mp3 { 0 } else { faixa.tamanho });
        marcha.recebido.store(0, Ordering::Relaxed);
        marcha.total.store(esperado, Ordering::Relaxed);
        let mut recebido = 0u64;
        let mut bloco = vec![0u8; 64 * 1024];
        loop {
            if marcha.cancelada.load(Ordering::Relaxed) {
                return Err(Erro::Cancelado);
            }
            let n = match resposta.read(&mut bloco) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(erro_de_leitura(e)),
            };
            destino
                .write_all(&bloco[..n])
                .map_err(|e| Erro::Disco(e.to_string()))?;
            recebido += n as u64;
            marcha.recebido.store(recebido, Ordering::Relaxed);
        }
        if recebido == 0 || recebido < esperado {
            return Err(Erro::SemConexao("o download parou no meio".into()));
        }
        Ok(())
    }

    /// A imagem da capa `id`, com até `lado` pixels.
    pub fn capa(&self, id: &str, lado: u32) -> Result<Vec<u8>, Erro> {
        let lado = lado.to_string();
        let resposta = self.pedir_arquivo("getCoverArt", &[("id", id), ("size", &lado)])?;
        let mut imagem = Vec::new();
        resposta
            .take(MAIOR_CAPA)
            .read_to_end(&mut imagem)
            .map_err(erro_de_leitura)?;
        Ok(imagem)
    }

    /// Resposta que é um arquivo. O erro da API vem com HTTP 200 no lugar dele.
    fn pedir_arquivo(
        &self,
        rota: &str,
        parametros: &[(&str, &str)],
    ) -> Result<reqwest::blocking::Response, Erro> {
        let resposta = self.enviar(rota, parametros)?;
        let tipo = resposta
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|t| t.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let e_texto = tipo.starts_with("text/") || tipo.contains("json") || tipo.contains("xml");
        if e_texto || !resposta.status().is_success() {
            return Err(interpretar(resposta).err().unwrap_or(Erro::NaoSubsonic));
        }
        Ok(resposta)
    }

    /// O conteúdo de `subsonic-response`, já conferido.
    fn chamar(&self, rota: &str, parametros: &[(&str, &str)]) -> Result<Conteudo, Erro> {
        interpretar(self.enviar(rota, parametros)?)
    }

    fn enviar(
        &self,
        rota: &str,
        parametros: &[(&str, &str)],
    ) -> Result<reqwest::blocking::Response, Erro> {
        let conta = [
            ("u", self.usuario.as_str()),
            ("s", &self.credencial.sal),
            ("t", &self.credencial.token),
            ("v", VERSAO_API),
            ("c", "Furinar"),
            ("f", "json"),
        ];
        let resposta = self
            .http
            .post(format!("{}/rest/{rota}.view", self.endereco))
            .form(&[&conta, parametros].concat())
            .send()
            .map_err(erro_de_rede)?;
        if resposta.status().is_redirection() {
            let destino = resposta
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|l| l.to_str().ok())
                .and_then(|l| resposta.url().join(l).ok())
                .map(|u| base(&u))
                .unwrap_or_default();
            return Err(Erro::Redireciona(destino));
        }
        Ok(resposta)
    }
}

fn interpretar(resposta: reqwest::blocking::Response) -> Result<Conteudo, Erro> {
    let status = resposta.status();
    let mut corpo = Vec::new();
    resposta
        .take(MAIOR_RESPOSTA)
        .read_to_end(&mut corpo)
        .map_err(erro_de_leitura)?;
    // O erro da API vem com HTTP 200, mas há servidor que muda o status
    let conteudo = serde_json::from_slice::<Envelope>(&corpo)
        .unwrap_or_default()
        .conteudo;
    match conteudo.status.as_deref() {
        Some("ok") => Ok(conteudo),
        Some(_) => Err(recusa(&conteudo.error)),
        None if status.is_success() || status.as_u16() == 404 => Err(Erro::NaoSubsonic),
        None => Err(Erro::Http(status.as_u16())),
    }
}

// Da resposta, só os campos que o Furinar usa: o servidor manda uns 40 por
// faixa, e uma playlist grande inteira na memória passaria dos 40 MB. Os
// valores ficam como vieram (um tipo inesperado num campo não derruba a
// lista) até `texto` e `numero`.

#[derive(Default, Deserialize)]
struct Envelope {
    #[serde(default, rename = "subsonic-response")]
    conteudo: Conteudo,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Conteudo {
    status: Option<String>,
    error: Value,
    #[serde(rename = "type")]
    tipo: Option<String>,
    #[serde(rename = "serverVersion")]
    versao: Option<String>,
    playlists: Option<ListaJson>,
    playlist: Option<PlaylistJson>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ListaJson {
    playlist: Vec<PlaylistJson>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PlaylistJson {
    id: Value,
    name: Value,
    song_count: Value,
    duration: Value,
    owner: Value,
    entry: Vec<FaixaJson>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FaixaJson {
    id: Value,
    title: Value,
    artist: Value,
    album: Value,
    track: Value,
    disc_number: Value,
    duration: Value,
    created: Value,
    replay_gain: Value,
    size: Value,
    suffix: Value,
    cover_art: Value,
}

/// Texto que não é vazio; id numérico também serve.
fn texto(valor: Value) -> Option<String> {
    match valor {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// O que falta, ou não cabe, conta como zero ("desconhecido").
fn numero(valor: &Value) -> u32 {
    valor.as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0)
}

/// Uma faixa da resposta; sem id não há o que tocar.
fn faixa(f: FaixaJson) -> Option<Faixa> {
    let id = texto(f.id)?;
    let ganho = |quais: &str| f.replay_gain[quais].as_f64().map(|v| v as f32);
    Some(Faixa {
        titulo: texto(f.title).unwrap_or_else(|| id.clone()),
        artista: texto(f.artist),
        album: texto(f.album),
        numero: numero(&f.disc_number).min(999) * 1000 + numero(&f.track).min(999),
        duracao: numero(&f.duration),
        adicionado: f.created.as_str().map_or(0, segundos),
        // O Navidrome já converte o R128 do Opus para esta referência
        ganho: crate::track::fator_replaygain(
            ganho("trackGain").or(ganho("albumGain")),
            ganho("trackPeak").or(ganho("albumPeak")),
        ),
        tamanho: f.size.as_u64().unwrap_or(0),
        sufixo: texto(f.suffix).unwrap_or_default(),
        capa: texto(f.cover_art),
        id,
    })
}

/// "2026-01-02T03:04:05Z" → segundos desde 1970 (0 se não dá para ler).
/// Servidores antigos mandam sem o fuso: vale como UTC.
fn segundos(data: &str) -> u64 {
    chrono::DateTime::parse_from_rfc3339(data)
        .or_else(|_| chrono::DateTime::parse_from_rfc3339(&format!("{data}Z")))
        .map_or(0, |d| d.timestamp().try_into().unwrap_or(0))
}

fn recusa(erro: &Value) -> Erro {
    match erro["code"].as_i64() {
        Some(40) => Erro::Login,
        Some(41) => Erro::SemToken,
        Some(70) => Erro::NaoEncontrado,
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
    fn lista_as_playlists_da_conta() {
        let s = ServidorFalso::novo(|_| {
            Resposta::ok(
                r#","playlists":{"playlist":[
                {"id":"b2","name":"Treino","songCount":2,"duration":431,"owner":"ana","public":false,"changed":"2026-12-01T10:00:00Z"},
                {"id":"a1","name":"Ágio","songCount":0,"duration":0,"owner":"admin","public":true},
                {"name":"sem id"}]}"#,
            )
        });
        let (c, _) = cliente(&s);
        let lista = c.playlists().unwrap();
        assert_eq!(
            s.recebidos()[0].linha,
            "POST /rest/getPlaylists.view HTTP/1.1"
        );
        assert_eq!(lista.len(), 2);
        assert_eq!(
            lista[0],
            Resumo {
                id: "b2".into(),
                nome: "Treino".into(),
                faixas: 2,
                duracao: 431,
                dono: "ana".into(),
            }
        );
        // Sem nenhuma, o Navidrome manda o objeto vazio
        let s = ServidorFalso::novo(|_| Resposta::ok(r#","playlists":{}"#));
        assert_eq!(cliente(&s).0.playlists(), Ok(Vec::new()));
    }

    #[test]
    fn playlist_traz_as_faixas_na_ordem() {
        let s = ServidorFalso::novo(|_| {
            Resposta::ok(
                r#","playlist":{"id":"b2","name":"Treino","songCount":3,"entry":[
                {"id":"z9","isDir":false,"title":"Ação","artist":"Banda","album":"Disco","track":3,"discNumber":2,
                 "year":2020,"size":4211,"suffix":"opus","duration":215,"created":"2026-01-02T03:04:05.123456789Z",
                 "replayGain":{"trackGain":-6.0206,"trackPeak":0.5},"coverArt":"mf-z9_65a"},
                {"id":"a1","title":"Só o título"},
                {"id":"z9","title":"Ação","artist":"","replayGain":{"albumGain":6.0206,"albumPeak":1}}]}"#,
            )
        });
        let (c, credencial) = cliente(&s);
        let p = c.playlist("b2/é&x").unwrap();
        // O id é o pedido: é por ele que a aba se acha
        assert_eq!((p.id.as_str(), p.nome.as_str()), ("b2/é&x", "Treino"));
        let ids: Vec<&str> = p.faixas.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["z9", "a1", "z9"]);
        let f = &p.faixas[0];
        assert_eq!(f.titulo, "Ação");
        assert_eq!(f.artista.as_deref(), Some("Banda"));
        assert_eq!(f.album.as_deref(), Some("Disco"));
        assert_eq!((f.numero, f.duracao), (2003, 215));
        assert_eq!(f.adicionado, 1_767_323_045);
        assert!((f.ganho.unwrap() - 0.5).abs() < 1e-3);
        assert_eq!((f.tamanho, f.sufixo.as_str()), (4211, "opus"));
        assert_eq!(f.capa.as_deref(), Some("mf-z9_65a"));
        // O que falta não derruba a lista
        let f = &p.faixas[1];
        assert_eq!((f.artista.as_deref(), f.duracao, f.ganho), (None, 0, None));
        // Vazio é o mesmo que ausente; e o pico segura o ganho do álbum
        let f = &p.faixas[2];
        assert_eq!((f.artista.as_deref(), f.ganho), (None, Some(1.0)));

        let r = &s.recebidos()[0];
        assert_eq!(r.linha, "POST /rest/getPlaylist.view HTTP/1.1");
        assert_eq!(r.campo("id"), Some("b2%2F%C3%A9%26x"));
        assert_eq!(r.campo("t"), Some(credencial.token.as_str()));
    }

    #[test]
    fn playlist_apagada_ou_cortada_no_meio() {
        let s = ServidorFalso::novo(|_| Resposta::erro(70, "data not found"));
        assert_eq!(cliente(&s).0.playlist("x"), Err(Erro::NaoEncontrado));
        let s = ServidorFalso::novo(|_| {
            Resposta::Cortada(
                br#"{"subsonic-response":{"status":"ok","playlist":{"id":"b2","entry":[{"id":"a"}"#
                    .to_vec(),
            )
        });
        assert!(matches!(
            cliente(&s).0.playlist("b2"),
            Err(Erro::SemConexao(_))
        ));
        // Diz "ok" mas não traz a playlist: não pode virar uma lista vazia
        let s = ServidorFalso::novo(|_| Resposta::ok(""));
        assert_eq!(cliente(&s).0.playlist("b2"), Err(Erro::NaoSubsonic));
        let s = ServidorFalso::novo(|_| Resposta::ok(""));
        assert_eq!(cliente(&s).0.playlists(), Err(Erro::NaoSubsonic));
    }

    fn faixa_de(tamanho: usize) -> Faixa {
        Faixa {
            id: "b2/é&x".into(),
            titulo: "A".into(),
            artista: None,
            album: None,
            numero: 0,
            duracao: 0,
            adicionado: 0,
            ganho: None,
            tamanho: tamanho as u64,
            sufixo: "opus".into(),
            capa: None,
        }
    }

    fn audio(corpo: &[u8]) -> Resposta {
        Resposta::Http(200, vec!["Content-Type: audio/ogg".into()], corpo.to_vec())
    }

    #[test]
    fn baixa_o_original_inteiro() {
        let musica: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        let corpo = musica.clone();
        let s = ServidorFalso::novo(move |_| audio(&corpo));
        let (c, credencial) = cliente(&s);
        let marcha = Marcha::default();
        assert_eq!(marcha.porcento(), None);
        let mut destino = Vec::new();
        c.baixar(&faixa_de(musica.len()), false, &mut destino, &marcha)
            .unwrap();
        assert!(destino == musica);
        assert_eq!(marcha.porcento(), Some(100));

        // Credencial só no corpo, também aqui
        let p = &s.recebidos()[0];
        assert_eq!(p.linha, "POST /rest/stream.view HTTP/1.1");
        assert_eq!(p.campo("id"), Some("b2%2F%C3%A9%26x"));
        assert_eq!(p.campo("format"), Some("raw"));
        assert_eq!(p.campo("t"), Some(credencial.token.as_str()));
        assert!(!p.cabecalhos.contains(&credencial.token));

        c.baixar(&faixa_de(0), true, &mut Vec::new(), &marcha)
            .unwrap();
        assert_eq!(s.recebidos()[1].campo("format"), Some("mp3"));
    }

    /// Pela metade não é a faixa, venha a queda como vier.
    #[test]
    fn download_pela_metade_e_erro() {
        let baixar = |resposta: fn() -> Resposta, faixa: Faixa, mp3| {
            let s = ServidorFalso::novo(move |_| resposta());
            let marcha = Marcha::default();
            cliente(&s).0.baixar(&faixa, mp3, &mut Vec::new(), &marcha)
        };
        // A conexão cai antes do tamanho anunciado
        assert!(matches!(
            baixar(|| Resposta::Cortada(vec![7; 5000]), faixa_de(10_100), false),
            Err(Erro::SemConexao(_))
        ));
        // Sem tamanho anunciado, vale o que a playlist disse
        let sem_tamanho = || Resposta::SemTamanho(vec![7; 5000]);
        assert!(matches!(
            baixar(sem_tamanho, faixa_de(5001), false),
            Err(Erro::SemConexao(_))
        ));
        assert_eq!(baixar(sem_tamanho, faixa_de(5000), false), Ok(()));
        // O convertido tem outro tamanho, e o original pode ter mudado
        assert_eq!(baixar(sem_tamanho, faixa_de(9000), true), Ok(()));
        assert_eq!(baixar(|| audio(&[7; 5000]), faixa_de(9000), false), Ok(()));
        assert!(matches!(
            baixar(|| audio(&[]), faixa_de(0), false),
            Err(Erro::SemConexao(_))
        ));
    }

    /// O erro da API vem com HTTP 200 no lugar da música: não pode virar um
    /// arquivo.
    #[test]
    fn resposta_que_nao_e_musica() {
        let baixar = |resposta: fn() -> Resposta| {
            let s = ServidorFalso::novo(move |_| resposta());
            let mut destino = Vec::new();
            let r = cliente(&s)
                .0
                .baixar(&faixa_de(9), false, &mut destino, &Marcha::default());
            assert!(destino.is_empty());
            r
        };
        assert_eq!(
            baixar(|| Resposta::erro(70, "data not found")),
            Err(Erro::NaoEncontrado)
        );
        assert_eq!(
            baixar(|| Resposta::erro(40, "Wrong username or password")),
            Err(Erro::Login)
        );
        assert_eq!(baixar(|| Resposta::ok("")), Err(Erro::NaoSubsonic));
        assert_eq!(
            baixar(|| Resposta::Http(
                200,
                vec!["Content-Type: text/html; charset=utf-8".into()],
                b"<html>entre na rede</html>".to_vec()
            )),
            Err(Erro::NaoSubsonic)
        );
        assert_eq!(
            baixar(|| Resposta::Http(502, vec![], b"x".to_vec())),
            Err(Erro::Http(502))
        );
        assert_eq!(
            baixar(|| Resposta::Http(302, vec!["Location: http://outro/rest/x".into()], vec![])),
            Err(Erro::Redireciona("http://outro".into()))
        );
    }

    /// O limite de tempo é para o servidor parado, não para o download
    /// inteiro: 180 MB numa rede lenta levam minutos.
    #[test]
    fn download_lento_termina_e_o_parado_desiste() {
        let s = ServidorFalso::novo(|_| Resposta::Lenta {
            corpo: vec![7; 8000],
            bloco: 1000,
            pausa: Duration::from_millis(200),
        });
        let mut destino = Vec::new();
        // 1,6 s no total, com o limite dos testes em 0,7 s
        let r = cliente(&s)
            .0
            .baixar(&faixa_de(0), false, &mut destino, &Marcha::default());
        assert_eq!((r, destino.len()), (Ok(()), 8 * 1000));

        let s = ServidorFalso::novo(|_| Resposta::Lenta {
            corpo: vec![7; 8000],
            bloco: 1000,
            pausa: Duration::from_secs(3),
        });
        let r = cliente(&s)
            .0
            .baixar(&faixa_de(0), false, &mut Vec::new(), &Marcha::default());
        assert_eq!(r, Err(Erro::TempoEsgotado));
    }

    #[test]
    fn download_para_quando_cancelado_ou_sem_disco() {
        let lento = || {
            ServidorFalso::novo(|_| Resposta::Lenta {
                corpo: vec![7; 40000],
                bloco: 1000,
                pausa: Duration::from_millis(50),
            })
        };
        let s = lento();
        let (c, _) = cliente(&s);
        let marcha = Marcha::default();
        let mut destino = Vec::new();
        let r = std::thread::scope(|t| {
            t.spawn(|| {
                for _ in 0..400 {
                    if marcha.porcento().is_some_and(|p| p >= 10) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                marcha.cancelar();
            });
            c.baixar(&faixa_de(0), false, &mut destino, &marcha)
        });
        assert_eq!(r, Err(Erro::Cancelado));
        assert!(destino.len() < 20_000, "{}", destino.len());

        struct Cheio;
        impl Write for Cheio {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let s = lento();
        let r = cliente(&s)
            .0
            .baixar(&faixa_de(0), false, &mut Cheio, &Marcha::default());
        assert!(matches!(r, Err(Erro::Disco(_))), "{r:?}");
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
