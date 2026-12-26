//! Saída de áudio do sistema, e como saber que ela morreu.
//!
//! No Windows o stream fica preso ao aparelho em que foi aberto: tirar o fone
//! acaba com ele, e o que estiver tocando ali para no lugar, sem erro nenhum
//! no player. O aviso vem do cpal, na thread do áudio; `perdida` é a marca que
//! o timer de 250 ms lê (`reproducao::verificar_saida`). Como o Windows pode
//! só parar de pedir som, sem avisar, posição parada também é conferida.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::cpal::{self, StreamError};
use rodio::mixer::Mixer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};

/// Conferências seguidas (uma a cada 250 ms) com a posição parada antes de
/// perguntar pelo aparelho. Disco lento também para a posição: quem decide é
/// o sistema.
const PARADAS: u8 = 2;

pub(crate) struct Saida {
    mixer: Mixer,
    /// Só para o stream continuar vivo (`None` nos testes)
    _aparelho: Option<MixerDeviceSink>,
    id: Option<cpal::DeviceId>,
    perdida: Arc<AtomicBool>,
    posicao: Option<Duration>,
    paradas: u8,
}

impl Saida {
    /// Abre a saída padrão; se ela não abre, a primeira que abrir.
    pub fn abrir() -> Option<Self> {
        let host = cpal::default_host();
        if let Some(aparelho) = host.default_output_device()
            && let Some(saida) = Self::no_aparelho(aparelho, false)
        {
            return Some(saida);
        }
        host.output_devices()
            .ok()?
            .filter(|a| {
                a.description()
                    .is_ok_and(|d| d.driver().is_some_and(|driver| driver != "null"))
            })
            .find_map(|a| Self::no_aparelho(a, true))
    }

    /// `insistir`: tenta também as outras configurações do aparelho.
    fn no_aparelho(aparelho: cpal::Device, insistir: bool) -> Option<Self> {
        let id = aparelho.id().ok();
        // Uma marca por stream: o erro atrasado de um não derruba o seguinte
        let perdida = Arc::new(AtomicBool::new(false));
        let marca = perdida.clone();
        let construtor = DeviceSinkBuilder::from_device(aparelho)
            .ok()?
            .with_error_callback(move |erro| {
                eprintln!("saída de áudio: {erro}");
                if e_o_fim(&erro) {
                    marca.store(true, Ordering::Relaxed);
                }
            });
        let aberto = if insistir {
            construtor.open_sink_or_fallback()
        } else {
            construtor.open_stream()
        }
        .ok()?;
        Some(Self {
            mixer: aberto.mixer().clone(),
            _aparelho: Some(aberto),
            id,
            perdida,
            posicao: None,
            paradas: 0,
        })
    }

    /// Nos testes: nada toca na caixa de som.
    #[cfg(test)]
    pub fn falsa(mixer: Mixer) -> Self {
        Self {
            mixer,
            _aparelho: None,
            id: None,
            perdida: Arc::default(),
            posicao: None,
            paradas: 0,
        }
    }

    /// Nos testes: o que o cpal faz quando o aparelho some.
    #[cfg(test)]
    pub fn derrubar(&self) {
        self.perdida.store(true, Ordering::Relaxed);
    }

    pub fn mixer(&self) -> &Mixer {
        &self.mixer
    }

    pub fn perdida(&self) -> bool {
        self.perdida.load(Ordering::Relaxed)
    }

    /// A cada tique, com a posição do player (`None` se nada toca).
    pub fn conferir(&mut self, posicao: Option<Duration>) {
        if posicao.is_none() || posicao != self.posicao {
            self.posicao = posicao;
            self.paradas = 0;
            return;
        }
        self.paradas = self.paradas.saturating_add(1);
        if self.paradas >= PARADAS && self.aparelho_sumiu() {
            self.perdida.store(true, Ordering::Relaxed);
        }
    }

    /// O aparelho não está mais entre os ligados. No Linux quem troca de
    /// aparelho é o servidor de som (PipeWire, PulseAudio), sem o app saber.
    fn aparelho_sumiu(&self) -> bool {
        cfg!(target_os = "windows")
            && self
                .id
                .as_ref()
                .is_some_and(|id| cpal::default_host().device_by_id(id).is_none())
    }

    /// Não serve para o próximo som: morreu, ou o fone entrou depois dela.
    pub fn velha(&self) -> bool {
        self.perdida() || self.trocou_a_padrao()
    }

    /// A saída padrão do sistema já é outra (ou nenhuma).
    fn trocou_a_padrao(&self) -> bool {
        cfg!(target_os = "windows")
            && self.id.is_some()
            && cpal::default_host()
                .default_output_device()
                .and_then(|a| a.id().ok())
                != self.id
    }
}

/// Erros depois dos quais o stream não toca mais. No Windows qualquer erro
/// encerra a thread do áudio; no Linux ela se recupera sozinha.
fn e_o_fim(erro: &StreamError) -> bool {
    match erro {
        StreamError::DeviceNotAvailable | StreamError::StreamInvalidated => true,
        StreamError::BackendSpecific { .. } => cfg!(target_os = "windows"),
        StreamError::BufferUnderrun => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_fim_do_stream_derruba_a_saida() {
        assert!(e_o_fim(&StreamError::DeviceNotAvailable));
        assert!(e_o_fim(&StreamError::StreamInvalidated));
        assert!(!e_o_fim(&StreamError::BufferUnderrun));
        let outro = StreamError::BackendSpecific {
            err: cpal::BackendSpecificError {
                description: "x".into(),
            },
        };
        assert_eq!(e_o_fim(&outro), cfg!(target_os = "windows"));
    }

    /// A saída do sistema de verdade, tocando só silêncio.
    #[test]
    #[ignore = "abre o aparelho de som"]
    fn saida_do_sistema_abre_e_anda() {
        let saida = Saida::abrir().expect("sem saída de áudio");
        let player = rodio::Player::connect_new(saida.mixer());
        let taxa = std::num::NonZero::new(48_000).unwrap();
        let canais = std::num::NonZero::new(2).unwrap();
        player.append(rodio::source::Zero::new(canais, taxa));
        std::thread::sleep(Duration::from_millis(600));
        assert!(player.get_pos() > Duration::from_millis(200));
        assert!(saida.id.is_some() && !saida.velha());
    }

    /// Disco lento para a posição com o aparelho no lugar: não é perda.
    #[test]
    fn posicao_parada_sozinha_nao_derruba() {
        let (mixer, _) = rodio::mixer::mixer(
            std::num::NonZero::new(2).unwrap(),
            std::num::NonZero::new(48_000).unwrap(),
        );
        let mut saida = Saida::falsa(mixer);
        for _ in 0..50 {
            saida.conferir(Some(Duration::from_secs(3)));
        }
        assert!(saida.paradas >= PARADAS && !saida.perdida());
        saida.conferir(Some(Duration::from_secs(4)));
        assert_eq!(saida.paradas, 0);
    }
}
