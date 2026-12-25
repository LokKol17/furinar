//! Servidor HTTP falso para os testes da API Subsonic: responde o que o
//! teste mandar e guarda cada pedido como chegou no fio.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Um pedido recebido.
#[derive(Clone, Default)]
pub struct Recebido {
    /// Primeira linha: "POST /rest/ping.view HTTP/1.1"
    pub linha: String,
    pub cabecalhos: String,
    pub corpo: String,
}

impl Recebido {
    /// Valor de um campo do formulário (sem decodificar o `%xx`).
    pub fn campo(&self, nome: &str) -> Option<&str> {
        self.corpo
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find_map(|(k, v)| (k == nome).then_some(v))
    }
}

pub enum Resposta {
    /// Status, cabeçalhos extras ("Nome: valor") e corpo
    Http(u16, Vec<String>, Vec<u8>),
    /// Anuncia um corpo maior do que manda e derruba a conexão
    Cortada(Vec<u8>),
    /// Áudio sem dizer o tamanho: acaba quando a conexão fecha
    SemTamanho(Vec<u8>),
    /// Áudio que vem de `bloco` em `bloco` bytes, com uma pausa depois de
    /// cada um
    Lenta {
        corpo: Vec<u8>,
        bloco: usize,
        pausa: Duration,
    },
    /// Aceita o pedido e nunca responde (até o cliente desistir)
    Muda,
}

impl Resposta {
    pub fn json(corpo: &str) -> Self {
        Self::Http(
            200,
            vec!["Content-Type: application/json".into()],
            corpo.as_bytes().to_vec(),
        )
    }

    /// `subsonic-response` com status "ok" e o resto do conteúdo.
    pub fn ok(resto: &str) -> Self {
        Self::json(&format!(
            r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1","type":"navidrome","serverVersion":"0.60.3 (34c6f12a)","openSubsonic":true{resto}}}}}"#
        ))
    }

    pub fn erro(codigo: i32, mensagem: &str) -> Self {
        Self::json(&format!(
            r#"{{"subsonic-response":{{"status":"failed","version":"1.16.1","type":"navidrome","serverVersion":"0.60.3 (34c6f12a)","openSubsonic":true,"error":{{"code":{codigo},"message":"{mensagem}"}}}}}}"#
        ))
    }
}

pub struct ServidorFalso {
    /// "http://127.0.0.1:porta"
    pub endereco: String,
    recebidos: Arc<Mutex<Vec<Recebido>>>,
}

impl ServidorFalso {
    pub fn novo(responder: impl Fn(&Recebido) -> Resposta + Send + 'static) -> Self {
        let escuta = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", escuta.local_addr().unwrap());
        let recebidos = Arc::new(Mutex::new(Vec::new()));
        let guardar = recebidos.clone();
        std::thread::spawn(move || {
            for conexao in escuta.incoming().flatten() {
                let _ = atender(conexao, &guardar, &responder);
            }
        });
        Self {
            endereco,
            recebidos,
        }
    }

    pub fn recebidos(&self) -> Vec<Recebido> {
        self.recebidos.lock().unwrap().clone()
    }
}

fn atender(
    mut c: TcpStream,
    guardar: &Mutex<Vec<Recebido>>,
    responder: &impl Fn(&Recebido) -> Resposta,
) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut dados = Vec::new();
    let mut bloco = [0u8; 4096];
    let fim = loop {
        if let Some(p) = dados.windows(4).position(|j| j == b"\r\n\r\n") {
            break p + 4;
        }
        let n = c.read(&mut bloco)?;
        if n == 0 {
            return Ok(());
        }
        dados.extend_from_slice(&bloco[..n]);
    };
    let topo = String::from_utf8_lossy(&dados[..fim]).into_owned();
    let tamanho: usize = topo
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse().ok())
        .unwrap_or(0);
    while dados.len() < fim + tamanho {
        let n = c.read(&mut bloco)?;
        if n == 0 {
            break;
        }
        dados.extend_from_slice(&bloco[..n]);
    }
    let (linha, cabecalhos) = topo.split_once("\r\n").unwrap_or((&topo, ""));
    let recebido = Recebido {
        linha: linha.to_string(),
        cabecalhos: cabecalhos.to_string(),
        corpo: String::from_utf8_lossy(&dados[fim..]).into_owned(),
    };
    guardar.lock().unwrap().push(recebido.clone());
    match responder(&recebido) {
        Resposta::Http(status, extras, corpo) => {
            let extras: String = extras.iter().map(|e| format!("{e}\r\n")).collect();
            write!(
                c,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{extras}\r\n",
                corpo.len()
            )?;
            c.write_all(&corpo)?;
        }
        Resposta::Cortada(corpo) => {
            write!(
                c,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                corpo.len() * 2 + 100
            )?;
            c.write_all(&corpo)?;
        }
        Resposta::SemTamanho(corpo) => {
            write!(
                c,
                "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nConnection: close\r\n\r\n"
            )?;
            c.write_all(&corpo)?;
        }
        Resposta::Lenta {
            corpo,
            bloco,
            pausa,
        } => {
            write!(
                c,
                "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                corpo.len()
            )?;
            for parte in corpo.chunks(bloco) {
                c.write_all(parte)?;
                std::thread::sleep(pausa);
            }
        }
        Resposta::Muda => {
            // Volta quando o cliente fecha (ou no tempo limite de leitura)
            let _ = c.read(&mut bloco);
        }
    }
    Ok(())
}
