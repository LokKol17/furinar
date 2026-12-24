//! Áudio decodificado pelo `ffmpeg` do sistema, para o que o symphonia não
//! abre (Opus, MKV/WebM, AVI...). O `ffmpeg` manda PCM f32 por pipe; uma
//! thread lê em blocos e entrega por um canal limitado, para a thread de
//! áudio nunca esperar por IO.

use std::io::Read;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use rodio::source::SeekError;
use rodio::{ChannelCount, Sample, SampleRate, Source};

use crate::ffmpeg;

const TAXA: u32 = 48_000;
const CANAIS: u16 = 2;
/// Amostras por bloco (~43 ms em estéreo a 48 kHz).
const BLOCO: usize = 4096;
/// Blocos no canal: ~0,3 s decodificados à frente, no máximo.
const BLOCOS_NO_CANAL: usize = 8;
/// Quanto esperar pelo primeiro bloco ao abrir (o `ffmpeg` sobe em ~100 ms).
const ESPERA_INICIAL: Duration = Duration::from_secs(5);

pub struct FonteFfmpeg {
    caminho: PathBuf,
    duracao: Option<Duration>,
    filho: Child,
    rx: Receiver<Vec<f32>>,
    bloco: Vec<f32>,
    pos: usize,
    /// Amostras de silêncio tocadas enquanto o `ffmpeg` não respondia, a
    /// descontar do que chegar. Sem isso a música ficaria atrás da posição
    /// do player e um número ímpar delas trocaria esquerda e direita.
    silencio: usize,
}

impl FonteFfmpeg {
    /// `None` sem `ffmpeg` ou se o arquivo não tem áudio que ele decodifique.
    pub fn abrir(caminho: &Path) -> Option<Self> {
        if !ffmpeg::disponivel() {
            return None;
        }
        // Lofty primeiro (MP4/MOV, sem subir processo); ffprobe para o resto
        let duracao = crate::track::duracao_container(caminho).or_else(|| {
            ffmpeg::sondar(caminho)
                .map(|s| s.duracao)
                .filter(|d| !d.is_zero())
        });
        let (filho, rx) = iniciar(caminho, Duration::ZERO)?;
        let mut fonte = Self {
            caminho: caminho.to_path_buf(),
            duracao,
            filho,
            rx,
            bloco: Vec::new(),
            pos: 0,
            silencio: 0,
        };
        // Primeiro bloco já aqui (fora da thread de áudio): confirma que há
        // áudio e evita começar com silêncio
        fonte.bloco = fonte.rx.recv_timeout(ESPERA_INICIAL).ok()?;
        Some(fonte)
    }

    fn encerrar(&mut self) {
        let _ = self.filho.kill();
        let _ = self.filho.wait();
    }
}

/// `ffmpeg` mandando PCM f32 estéreo 48 kHz pelo stdout, de `inicio` até o
/// fim (ou só `limite`).
fn subir_pcm(caminho: &Path, inicio: Duration, limite: Option<Duration>) -> Option<Child> {
    let mut cmd = ffmpeg::comando("ffmpeg");
    cmd.args(["-v", "error", "-nostdin", "-ss"])
        .arg(format!("{:.3}", inicio.as_secs_f64()))
        .arg("-i")
        .arg(caminho);
    if let Some(l) = limite {
        cmd.arg("-t").arg(format!("{:.3}", l.as_secs_f64()));
    }
    cmd.args(["-vn", "-sn", "-f", "f32le", "-ac"])
        .arg(CANAIS.to_string())
        .arg("-ar")
        .arg(TAXA.to_string())
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// PCM lido direto do pipe, esperando o `ffmpeg`: para quem não toca em
/// tempo real (impressão digital do AcoustID, numa thread própria).
pub struct PcmBloqueante {
    filho: Child,
    leitor: std::io::BufReader<std::process::ChildStdout>,
}

impl PcmBloqueante {
    /// Os primeiros `limite` do áudio. `None` sem `ffmpeg`.
    pub fn abrir(caminho: &Path, limite: Duration) -> Option<Self> {
        if !ffmpeg::disponivel() {
            return None;
        }
        let mut filho = subir_pcm(caminho, Duration::ZERO, Some(limite))?;
        let saida = filho.stdout.take()?;
        Some(Self {
            filho,
            leitor: std::io::BufReader::with_capacity(BLOCO * 4, saida),
        })
    }

    pub fn taxa(&self) -> u32 {
        TAXA
    }

    pub fn canais(&self) -> u32 {
        CANAIS as u32
    }
}

impl Iterator for PcmBloqueante {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let mut b = [0u8; 4];
        self.leitor.read_exact(&mut b).ok()?;
        Some(f32::from_le_bytes(b))
    }
}

impl Drop for PcmBloqueante {
    fn drop(&mut self) {
        let _ = self.filho.kill();
        let _ = self.filho.wait();
    }
}

/// Sobe o `ffmpeg` a partir de `inicio` e a thread que lê o pipe.
fn iniciar(caminho: &Path, inicio: Duration) -> Option<(Child, Receiver<Vec<f32>>)> {
    let mut filho = subir_pcm(caminho, inicio, None)?;
    let saida = filho.stdout.take()?;
    let (tx, rx) = mpsc::sync_channel(BLOCOS_NO_CANAL);
    let lancou = std::thread::Builder::new()
        .name("furinar-audio-ffmpeg".into())
        .spawn(move || ler_pipe(saida, &tx));
    if lancou.is_err() {
        let _ = filho.kill();
        let _ = filho.wait();
        return None;
    }
    Some((filho, rx))
}

/// Lê f32 little-endian do pipe até o fim (ou até a fonte ser solta).
fn ler_pipe(mut saida: impl Read, tx: &mpsc::SyncSender<Vec<f32>>) {
    let mut bruto = vec![0u8; BLOCO * 4];
    // Bytes de uma amostra cortada entre duas leituras
    let mut sobra = 0usize;
    loop {
        let lidos = match saida.read(&mut bruto[sobra..]) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        let total = sobra + lidos;
        let inteiros = total / 4 * 4;
        let (amostras, _) = bruto[..inteiros].as_chunks::<4>();
        let bloco: Vec<f32> = amostras.iter().map(|b| f32::from_le_bytes(*b)).collect();
        bruto.copy_within(inteiros..total, 0);
        sobra = total - inteiros;
        if !bloco.is_empty() && tx.send(bloco).is_err() {
            return;
        }
    }
}

impl Drop for FonteFfmpeg {
    fn drop(&mut self) {
        self.encerrar();
    }
}

impl Iterator for FonteFfmpeg {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        while self.pos >= self.bloco.len() {
            match self.rx.try_recv() {
                Ok(b) => {
                    self.pos = self.silencio.min(b.len());
                    self.silencio -= self.pos;
                    self.bloco = b;
                }
                // Decodificação atrasou (ou acabou de vir um seek): silêncio
                // em vez de travar a thread de áudio inteira
                Err(TryRecvError::Empty) => {
                    self.silencio += 1;
                    return Some(0.0);
                }
                Err(TryRecvError::Disconnected) => return None,
            }
        }
        let amostra = self.bloco[self.pos];
        self.pos += 1;
        Some(amostra as Sample)
    }
}

impl Source for FonteFfmpeg {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::new(CANAIS).expect("CANAIS > 0")
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(TAXA).expect("TAXA > 0")
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duracao
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.encerrar();
        let (filho, rx) = iniciar(&self.caminho, pos).ok_or_else(|| {
            SeekError::Other(std::sync::Arc::new(std::io::Error::other(
                "ffmpeg não abriu",
            )))
        })?;
        self.filho = filho;
        self.rx = rx;
        self.bloco.clear();
        self.pos = 0;
        self.silencio = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WebM com Opus (o caso que o symphonia não abre), gerado pelo ffmpeg.
    fn webm_de_teste(nome: &str, segundos: u32) -> Option<PathBuf> {
        if !ffmpeg::disponivel() {
            eprintln!("sem ffmpeg: teste pulado");
            return None;
        }
        let caminho =
            std::env::temp_dir().join(format!("furinar-teste-{nome}-{}.webm", std::process::id()));
        let ok = ffmpeg::comando("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg(format!("sine=frequency=440:duration={segundos}"))
            .args(["-c:a", "libopus"])
            .arg(&caminho)
            .status()
            .is_ok_and(|s| s.success());
        ok.then_some(caminho)
    }

    /// Amostras até o fim, esperando os blocos (o `next` devolve silêncio
    /// quando o canal está momentaneamente vazio).
    fn contar_ate_o_fim(f: &mut FonteFfmpeg) -> usize {
        let mut n = 0;
        while f.next().is_some() {
            n += 1;
            if f.pos >= f.bloco.len() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        n
    }

    #[test]
    fn webm_opus_toca_inteiro_e_faz_seek() {
        let Some(caminho) = webm_de_teste("opus", 2) else {
            return;
        };
        let mut f = FonteFfmpeg::abrir(&caminho).expect("webm deve abrir");
        assert_eq!(f.channels().get(), 2);
        let duracao = f.total_duration().unwrap().as_secs_f64();
        assert!((duracao - 2.0).abs() < 0.1, "duração {duracao}");

        // Tolerância: silêncio de espera entre blocos entra na conta
        let amostras = contar_ate_o_fim(&mut f) as f64 / (TAXA * CANAIS as u32) as f64;
        assert!(amostras >= 1.9, "tocou só {amostras} s");

        f.try_seek(Duration::from_millis(1500)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let resto = contar_ate_o_fim(&mut f) as f64 / (TAXA * CANAIS as u32) as f64;
        assert!(resto < 1.0, "depois do seek tocou {resto} s");
        let _ = std::fs::remove_file(caminho);
    }

    fn fixture_opus() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.opus")
    }

    /// Maior amplitude de cada canal nas próximas `n` amostras, a partir da
    /// posição par/ímpar `lidas` do fluxo.
    fn picos(f: &mut FonteFfmpeg, lidas: usize, n: usize) -> (f32, f32) {
        let mut pico = [0f32; 2];
        for i in lidas..lidas + n {
            let a = f.next().expect("não deve acabar aqui");
            pico[i % 2] = pico[i % 2].max(a.abs());
        }
        (pico[0], pico[1])
    }

    /// Depois do seek a fonte toca silêncio até o `ffmpeg` responder. Esse
    /// tempo não pode trocar esquerda e direita nem atrasar a música em
    /// relação à posição do player (letra e barra andam por ela).
    #[test]
    fn silencio_do_seek_nao_troca_os_canais_nem_atrasa() {
        if !ffmpeg::disponivel() {
            eprintln!("sem ffmpeg: teste pulado");
            return;
        }
        // Esquerda 0,4 e direita 0,1
        let mut f = FonteFfmpeg::abrir(&fixture_opus()).expect("opus deve abrir");
        let (e, d) = picos(&mut f, 0, 4000);
        assert!(e > 2.0 * d, "antes do seek: {e} / {d}");

        f.try_seek(Duration::from_secs(1)).unwrap();
        // Ímpar de propósito: 4801 amostras (50 ms) de silêncio
        let silencio = 4801;
        for _ in 0..silencio {
            assert_eq!(f.next(), Some(0.0), "o ffmpeg respondeu cedo demais");
        }
        std::thread::sleep(Duration::from_millis(500));
        let (e, d) = picos(&mut f, silencio, 4000);
        assert!(e > 2.0 * d, "depois do seek: {e} / {d}");

        // 1 s do seek até o fim, contando o silêncio
        let total = silencio + 4000 + contar_ate_o_fim(&mut f);
        let segundos = total as f64 / (TAXA * CANAIS as u32) as f64;
        assert!((segundos - 1.0).abs() < 0.03, "tocou {segundos} s");
    }

    #[test]
    fn arquivo_sem_audio_nao_abre() {
        if !ffmpeg::disponivel() {
            return;
        }
        let caminho =
            std::env::temp_dir().join(format!("furinar-teste-vazio-{}.webm", std::process::id()));
        std::fs::write(&caminho, b"nada aqui").unwrap();
        assert!(FonteFfmpeg::abrir(&caminho).is_none());
        let _ = std::fs::remove_file(caminho);
    }
}
