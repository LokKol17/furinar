//! Capas das faixas do servidor de música, para as miniaturas. A faixa que
//! ainda não foi baixada não tem de onde tirar a capa: ela vem da API.
//!
//! Bloqueia na rede e no cofre: só nas threads de `miniaturas.rs`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::cofre;
use crate::config::ServidorSalvo;
use crate::estado::EstadoAudio;
use crate::remotas;
use crate::servidor::do_cofre;
use crate::subsonic::{Cliente, Credencial, Erro};

pub struct CapasServidor {
    conta: ServidorSalvo,
    credencial: Option<Credencial>,
    /// Criado no primeiro pedido: com tudo no cache, nem existe
    cliente: OnceLock<Option<Cliente>>,
    /// Sem rede ou sem conta: não insiste a cada linha da lista. Vale até o
    /// painel abrir de novo.
    desistiu: AtomicBool,
}

impl CapasServidor {
    pub fn novo(conta: ServidorSalvo, credencial: Option<Credencial>) -> Self {
        Self {
            conta,
            credencial,
            cliente: OnceLock::new(),
            desistiu: AtomicBool::new(false),
        }
    }

    /// Com a conta em uso (`None` sem servidor).
    pub fn do_estado(estado: &EstadoAudio) -> Option<Arc<Self>> {
        let conta = estado.servidor.salvo.clone()?;
        let credencial = estado.servidor.credencial.clone();
        Some(Arc::new(Self::novo(conta, credencial)))
    }

    /// A imagem da capa `id` da faixa `chave`. `Ok(None)`: o servidor diz que
    /// não tem. `Err`: agora não deu, e outra hora pode dar.
    pub fn buscar(&self, chave: &str, id: &str, lado: u32) -> Result<Option<Vec<u8>>, ()> {
        if remotas::codigo_da_faixa(chave) != Some(&self.conta.codigo)
            || self.desistiu.load(Ordering::Relaxed)
        {
            return Err(());
        }
        let cliente = self.cliente.get_or_init(|| self.conectar());
        match cliente.as_ref().ok_or(())?.capa(id, lado) {
            Ok(imagem) => Ok(Some(imagem)),
            Err(Erro::NaoEncontrado) => Ok(None),
            Err(erro) => {
                // Uma recusa pode ser só desta capa; o resto vale para todas
                if !matches!(erro, Erro::Http(_) | Erro::Recusa(_) | Erro::NaoSubsonic)
                    && !self.desistiu.swap(true, Ordering::Relaxed)
                {
                    eprintln!("capas do servidor: {erro:?}");
                }
                Err(())
            }
        }
    }

    fn conectar(&self) -> Option<Cliente> {
        let credencial = match &self.credencial {
            Some(c) => c.clone(),
            None => do_cofre(&cofre::Sistema, &self.conta)?,
        };
        Cliente::novo(&self.conta.endereco, &self.conta.usuario, &credencial).ok()
    }
}
