//! Opus decodificado no próprio app (o symphonia não tem o codec): ele lê as
//! páginas do Ogg e o `opus-pure` decodifica os pacotes.

use std::fs::File;
use std::path::Path;
use std::time::Duration;

use opus_pure::OpusDecoder;
use rodio::source::SeekError;
use rodio::{ChannelCount, Sample, SampleRate, Source};
use symphonia::core::codecs::{CODEC_TYPE_OPUS, CodecParameters};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// O Opus sempre decodifica a 48 kHz, seja qual for a taxa da gravação.
const TAXA: SampleRate = SampleRate::new(48_000).unwrap();
/// Maior pacote possível (120 ms), em quadros.
const MAX_QUADROS: usize = 5760;
/// Depois de um salto o decodificador leva um tempo para convergir: o seek
/// começa esse tanto antes do alvo e descarta. A RFC 7845 (4.6) pede ao menos
/// 80 ms; com 160 ms o erro que sobra é uns 15 vezes menor.
const PRE_ROLAGEM: u64 = 7680;

/// O que interessa do cabeçalho `OpusHead` (RFC 7845, 5.1).
struct Cabecalho {
    canais: ChannelCount,
    /// Quadros de preparação do codificador, que não são música
    pre_skip: u64,
    /// "Output gain", já linear: obrigatório aplicar
    ganho: f32,
}

impl Cabecalho {
    /// `None` com mais de dois canais: esses ficam para o `ffmpeg`.
    fn ler(dados: &[u8]) -> Option<Self> {
        let canais = u16::from(*dados.get(9)?);
        let mapeamento = *dados.get(18)?;
        if mapeamento != 0 || !(1..=2).contains(&canais) {
            return None;
        }
        let ganho_q8 = i16::from_le_bytes([dados[16], dados[17]]);
        Some(Self {
            canais: ChannelCount::new(canais)?,
            pre_skip: u64::from(u16::from_le_bytes([dados[10], dados[11]])),
            ganho: 10f32.powf(f32::from(ganho_q8) / 256.0 / 20.0),
        })
    }
}

/// Fim da música na contagem do Ogg, sem o enchimento do último pacote.
/// `None` se o arquivo está cortado (falta a última página).
fn fim_da_musica(p: &CodecParameters, pre_skip: u64) -> Option<u64> {
    let fim = (p.start_ts + p.n_frames?).saturating_sub(u64::from(p.padding.unwrap_or(0)));
    // Com uma página só (menos de 1 s), o symphonia toma o enchimento do fim
    // por atraso do começo e o põe no lugar do pre-skip
    let atraso = p.delay.map_or(0, u64::from);
    Some(if atraso == pre_skip {
        fim
    } else {
        fim.saturating_sub(atraso)
    })
}

/// Fonte do rodio para um arquivo Ogg Opus mono ou estéreo.
///
/// As posições (`de`, `ate`) estão na contagem do Ogg: quadros a 48 kHz
/// desde o começo do fluxo, com o pre-skip incluído.
pub struct FonteOpus {
    leitor: Box<dyn FormatReader>,
    trilha: u32,
    decodificador: OpusDecoder,
    cabecalho: Cabecalho,
    /// Onde a música começa, já depois do pre-skip
    comeco: u64,
    /// Só entrega quadros a partir daqui (pre-skip, ou o alvo do seek)
    de: u64,
    /// Fim da música; `u64::MAX` num arquivo cortado
    ate: u64,
    duracao: Option<Duration>,
    pcm: Vec<f32>,
    /// Trecho de `pcm` ainda por entregar, em amostras
    pos: usize,
    fim: usize,
    acabou: bool,
}

impl FonteOpus {
    /// `None` se o arquivo não é Ogg Opus, ou tem mais de dois canais.
    pub fn abrir(caminho: &Path) -> Option<Self> {
        let arquivo =
            MediaSourceStream::new(Box::new(File::open(caminho).ok()?), Default::default());
        let mut dica = Hint::new();
        dica.with_extension("ogg");
        // Sem o modo gapless do symphonia: ele não desconta o pre-skip
        let leitor = symphonia::default::get_probe()
            .format(
                &dica,
                arquivo,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .ok()?
            .format;
        let trilha = leitor
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec == CODEC_TYPE_OPUS)?;
        let p = &trilha.codec_params;
        let cabecalho = Cabecalho::ler(p.extra_data.as_deref()?)?;
        let comeco = p.start_ts + cabecalho.pre_skip;
        let ate = fim_da_musica(p, cabecalho.pre_skip);
        let canais = usize::from(cabecalho.canais.get());
        Some(Self {
            trilha: trilha.id,
            decodificador: OpusDecoder::new(TAXA.get() as i32, canais).ok()?,
            comeco,
            de: comeco,
            ate: ate.unwrap_or(u64::MAX),
            duracao: match ate {
                Some(ate) => Some(quadros_em_tempo(ate.saturating_sub(comeco))),
                None => crate::track::duracao_container(caminho),
            },
            pcm: vec![0.0; MAX_QUADROS * canais],
            pos: 0,
            fim: 0,
            acabou: false,
            cabecalho,
            leitor,
        })
    }

    /// Decodifica até ter o que entregar; `false` no fim da música.
    fn encher(&mut self) -> bool {
        let canais = usize::from(self.cabecalho.canais.get());
        while !self.acabou {
            let pacote = match self.leitor.next_packet() {
                Ok(p) if p.track_id() == self.trilha => p,
                Ok(_) | Err(Error::DecodeError(_)) => continue,
                // Fim do arquivo, erro de leitura ou outro fluxo emendado
                Err(_) => break,
            };
            if pacote.ts() >= self.ate {
                break;
            }
            let quadros = self
                .decodificador
                .decode(&pacote.data, MAX_QUADROS, &mut self.pcm)
                .unwrap_or_else(|_| {
                    // Pacote estragado: silêncio no lugar, para não adiantar
                    let quadros = (pacote.dur() as usize).min(MAX_QUADROS);
                    self.pcm[..quadros * canais].fill(0.0);
                    quadros
                });
            let no_pacote = |limite: u64| {
                (limite.saturating_sub(pacote.ts())).min(quadros as u64) as usize * canais
            };
            self.pos = no_pacote(self.de);
            self.fim = no_pacote(self.ate);
            if self.pos < self.fim {
                return true;
            }
        }
        self.acabou = true;
        false
    }
}

fn quadros_em_tempo(quadros: u64) -> Duration {
    let taxa = u64::from(TAXA.get());
    Duration::from_secs(quadros / taxa)
        + Duration::from_nanos(quadros % taxa * 1_000_000_000 / taxa)
}

impl Iterator for FonteOpus {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.pos >= self.fim && !self.encher() {
            return None;
        }
        let amostra = self.pcm[self.pos] * self.cabecalho.ganho;
        self.pos += 1;
        Some(amostra)
    }
}

impl Source for FonteOpus {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.cabecalho.canais
    }

    fn sample_rate(&self) -> SampleRate {
        TAXA
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duracao
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let canais = usize::from(self.cabecalho.canais.get());
        let decodificador = OpusDecoder::new(TAXA.get() as i32, canais)
            .map_err(|e| SeekError::Other(std::sync::Arc::new(e)))?;
        let quadros = pos.as_nanos() * u128::from(TAXA.get()) / 1_000_000_000;
        let alvo = self
            .comeco
            .saturating_add(u64::try_from(quadros).unwrap_or(u64::MAX))
            .min(self.ate);
        let primeiro = self.comeco - self.cabecalho.pre_skip;
        let resultado = self.leitor.seek(
            SeekMode::Accurate,
            SeekTo::TimeStamp {
                ts: alvo.saturating_sub(PRE_ROLAGEM).max(primeiro),
                track_id: self.trilha,
            },
        );
        self.decodificador = decodificador;
        self.de = alvo;
        self.pos = 0;
        self.fim = 0;
        // Só falha num arquivo cortado, com o alvo depois do que existe:
        // a faixa acaba ali
        self.acabou = resultado.is_err();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.opus")
    }

    /// CRC das páginas Ogg (polinômio 0x04c11db7, sem reflexão).
    fn crc(pagina: &[u8]) -> u32 {
        pagina.iter().fold(0u32, |r, &b| {
            (0..8).fold(r ^ (u32::from(b) << 24), |r, _| {
                (r << 1) ^ if r >> 31 == 1 { 0x04c1_1db7 } else { 0 }
            })
        })
    }

    /// A fixture com o cabeçalho `OpusHead` (primeira página) alterado.
    fn com_cabecalho(nome: &str, mudar: impl Fn(&mut [u8])) -> PathBuf {
        let mut dados = std::fs::read(fixture()).unwrap();
        // 27 bytes fixos + 1 segmento + 19 do OpusHead
        let pagina = &mut dados[..47];
        mudar(&mut pagina[28..]);
        pagina[22..26].fill(0);
        let soma = crc(pagina);
        pagina[22..26].copy_from_slice(&soma.to_le_bytes());
        temporario(nome, &dados)
    }

    fn temporario(nome: &str, dados: &[u8]) -> PathBuf {
        let destino = std::env::temp_dir().join(format!(
            "furinar-teste-opus-{nome}-{}.opus",
            std::process::id()
        ));
        std::fs::write(&destino, dados).unwrap();
        destino
    }

    /// Maior amplitude de cada canal.
    fn picos(amostras: &[Sample]) -> (f32, f32) {
        let pico = |canal: usize| {
            amostras
                .iter()
                .skip(canal)
                .step_by(2)
                .fold(0f32, |m, a| m.max(a.abs()))
        };
        (pico(0), pico(1))
    }

    /// 2 s exatos: sem o pre-skip do começo nem o enchimento do último
    /// pacote, ou a emenda entre faixas teria um buraco.
    #[test]
    fn decodifica_o_tamanho_exato_com_os_canais_certos() {
        let f = FonteOpus::abrir(&fixture()).expect("opus deve abrir");
        assert_eq!(f.channels().get(), 2);
        assert_eq!(f.sample_rate().get(), 48_000);
        assert_eq!(f.total_duration(), Some(Duration::from_secs(2)));
        let amostras: Vec<Sample> = f.collect();
        assert_eq!(amostras.len(), 2 * 96_000);
        let (e, d) = picos(&amostras[48_000..144_000]);
        assert!(
            (e - 0.4).abs() < 0.02 && (d - 0.1).abs() < 0.02,
            "{e} / {d}"
        );
    }

    /// O seek cai na amostra pedida e já com o som certo (sem
    /// decodificar um pouco antes do alvo, o começo sai distorcido).
    #[test]
    fn seek_cai_na_amostra_pedida() {
        let inteira: Vec<Sample> = FonteOpus::abrir(&fixture()).unwrap().collect();
        let mut f = FonteOpus::abrir(&fixture()).unwrap();
        // Para a frente, para trás, começo, quase no fim
        for ms in [1000u64, 250, 1511, 0, 30, 1990] {
            f.try_seek(Duration::from_millis(ms)).unwrap();
            let esperado = &inteira[ms as usize * 96..];
            let veio: Vec<Sample> = f.by_ref().collect();
            assert_eq!(veio.len(), esperado.len(), "seek em {ms} ms");
            let erro = veio
                .iter()
                .zip(esperado)
                .fold(0f32, |m, (a, b)| m.max((a - b).abs()));
            assert!(erro < 0.01, "seek em {ms} ms: erro de {erro}");
        }
        // Depois do fim: acaba, sem erro
        f.try_seek(Duration::from_secs(60)).unwrap();
        assert_eq!(f.next(), None);
        f.try_seek(Duration::from_secs(1)).unwrap();
        assert!(f.next().is_some(), "volta a tocar depois do fim");
    }

    /// Seek no meio de um quadro estéreo não troca os canais.
    #[test]
    fn seek_nao_troca_os_canais() {
        let mut f = FonteOpus::abrir(&fixture()).unwrap();
        for _ in 0..4801 {
            f.next();
        }
        f.try_seek(Duration::from_millis(777)).unwrap();
        let (e, d) = picos(&f.take(9600).collect::<Vec<_>>());
        assert!(e > 2.0 * d, "{e} / {d}");
    }

    /// RFC 7845, 5.1: o decodificador TEM de aplicar o "output gain".
    #[test]
    fn aplica_o_ganho_do_cabecalho() {
        // -6,02 dB em Q7.8
        let caminho = com_cabecalho("ganho", |h| {
            h[16..18].copy_from_slice(&(-1541i16).to_le_bytes())
        });
        let amostras: Vec<Sample> = FonteOpus::abrir(&caminho).unwrap().collect();
        let _ = std::fs::remove_file(caminho);
        let (e, _) = picos(&amostras[48_000..144_000]);
        assert!((e - 0.2).abs() < 0.01, "{e}");
    }

    /// 5.1 fica para o ffmpeg, que mistura em estéreo.
    #[test]
    fn mais_de_dois_canais_nao_abre() {
        let caminho = com_cabecalho("surround", |h| {
            h[9] = 6;
            h[18] = 1;
        });
        assert!(FonteOpus::abrir(&caminho).is_none());
        let _ = std::fs::remove_file(caminho);
    }

    #[test]
    fn arquivo_quebrado_nao_trava_nem_derruba() {
        let dados = std::fs::read(fixture()).unwrap();
        // Cortado no meio: toca o que tem e acaba
        let cortado = temporario("cortado", &dados[..dados.len() * 2 / 3]);
        let mut f = FonteOpus::abrir(&cortado).expect("cortado ainda abre");
        let n = f.by_ref().count();
        assert!((48_000..192_000).contains(&n), "tocou {n} amostras");
        let _ = f.try_seek(Duration::from_millis(300));
        assert!(f.next().is_some());
        let _ = std::fs::remove_file(cortado);

        // Bytes trocados: o Ogg descarta a página ruim, o resto toca
        let mut sujo = dados.clone();
        let meio = dados.len() * 3 / 4;
        for b in &mut sujo[meio..meio + 200] {
            *b ^= 0x5a;
        }
        let sujo = temporario("sujo", &sujo);
        assert!(FonteOpus::abrir(&sujo).expect("sujo abre").count() > 48_000);
        let _ = std::fs::remove_file(sujo);

        for (nome, conteudo) in [("lixo", &b"nada aqui"[..]), ("vazio", b"")] {
            let c = temporario(nome, conteudo);
            assert!(FonteOpus::abrir(&c).is_none(), "{nome}");
            let _ = std::fs::remove_file(c);
        }
        assert!(FonteOpus::abrir(Path::new("/nao/existe.opus")).is_none());
    }
}
