//! Cofre de senhas do sistema, para o token do servidor de música: o Secret
//! Service no Linux (KWallet, GNOME Keyring, KeePassXC) e o Gerenciador de
//! Credenciais no Windows. Sem um deles (ou compilado sem `mpris`, que traz o
//! D-Bus), tudo falha e o app pede a senha a cada abertura: nada de guardar
//! em arquivo.
//!
//! Bloqueia, e pode abrir a janela de destrancar o cofre: só fora da thread
//! da interface.

/// Onde fica a credencial do servidor. Trocável nos testes, que não podem
/// tocar no cofre de quem os roda.
pub trait Cofre {
    fn guardar(&self, codigo: &str, segredo: &str) -> Result<(), String>;
    /// `Ok(None)` = o cofre abriu, mas não tem nada deste servidor.
    fn ler(&self, codigo: &str) -> Result<Option<String>, String>;
    fn apagar(&self, codigo: &str) -> Result<(), String>;
}

/// O cofre do sistema em que o Furinar está rodando.
pub struct Sistema;

#[cfg(all(target_os = "linux", feature = "mpris"))]
mod linux {
    use super::{Cofre, Sistema};
    use dbus_secret_service::{EncryptionType, Error, SecretService};
    use std::collections::HashMap;

    /// Quanto esperar a pessoa destrancar o cofre, em segundos.
    const ESPERA_DESTRANCAR: u64 = 120;

    /// Sem cifrar no caminho: o D-Bus da sessão é um socket local do próprio
    /// usuário, e quem pudesse ler dele também poderia pedir ao cofre.
    fn servico() -> Result<SecretService, Error> {
        SecretService::connect_with_max_prompt_timeout(EncryptionType::Plain, ESPERA_DESTRANCAR)
    }

    fn atributos(codigo: &str) -> HashMap<&str, &str> {
        HashMap::from([("application", "furinar"), ("servidor", codigo)])
    }

    impl Cofre for Sistema {
        fn guardar(&self, codigo: &str, segredo: &str) -> Result<(), String> {
            let guardar = || {
                let servico = servico()?;
                let colecao = servico.get_default_collection()?;
                colecao.unlock()?;
                colecao
                    .create_item(
                        "Furinar",
                        atributos(codigo),
                        segredo.as_bytes(),
                        true,
                        "text/plain",
                    )
                    .map(|_| ())
            };
            guardar().map_err(|e: Error| e.to_string())
        }

        fn ler(&self, codigo: &str) -> Result<Option<String>, String> {
            let ler = || {
                let servico = servico()?;
                let achados = servico.search_items(atributos(codigo))?;
                let Some(item) = achados.unlocked.first().or(achados.locked.first()) else {
                    return Ok(None);
                };
                item.unlock()?;
                item.get_secret().map(Some)
            };
            ler()
                .map(|s| s.and_then(|s| String::from_utf8(s).ok()))
                .map_err(|e: Error| e.to_string())
        }

        fn apagar(&self, codigo: &str) -> Result<(), String> {
            let apagar = || {
                let servico = servico()?;
                let achados = servico.search_items(atributos(codigo))?;
                for item in achados.unlocked.iter().chain(&achados.locked) {
                    item.unlock()?;
                    item.delete()?;
                }
                Ok(())
            };
            apagar().map_err(|e: Error| e.to_string())
        }
    }
}

#[cfg(target_os = "windows")]
mod windows_credenciais {
    use super::{Cofre, Sistema};
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };
    use windows::core::{HRESULT, PCWSTR, PWSTR};

    /// "Furinar/<código>" em UTF-16, como aparece no Gerenciador.
    fn alvo(codigo: &str) -> Vec<u16> {
        format!("Furinar/{codigo}\0").encode_utf16().collect()
    }

    fn nao_existe(e: &windows::core::Error) -> bool {
        e.code() == HRESULT::from_win32(ERROR_NOT_FOUND.0)
    }

    impl Cofre for Sistema {
        fn guardar(&self, codigo: &str, segredo: &str) -> Result<(), String> {
            let mut alvo = alvo(codigo);
            let mut segredo = segredo.as_bytes().to_vec();
            let credencial = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(alvo.as_mut_ptr()),
                CredentialBlobSize: segredo.len() as u32,
                CredentialBlob: segredo.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            // SAFETY: os ponteiros são dos vetores acima, vivos até o fim da
            // chamada, que copia o conteúdo
            unsafe { CredWriteW(&credencial, 0) }.map_err(|e| e.to_string())
        }

        fn ler(&self, codigo: &str) -> Result<Option<String>, String> {
            let alvo = alvo(codigo);
            let mut achada: *mut CREDENTIALW = std::ptr::null_mut();
            // SAFETY: em caso de sucesso `achada` aponta para uma credencial
            // válida até o CredFree, com CredentialBlobSize bytes em
            // CredentialBlob (nulo se vazia)
            unsafe {
                match CredReadW(PCWSTR(alvo.as_ptr()), CRED_TYPE_GENERIC, None, &mut achada) {
                    Ok(()) => {}
                    Err(e) if nao_existe(&e) => return Ok(None),
                    Err(e) => return Err(e.to_string()),
                }
                let c = &*achada;
                let bytes = if c.CredentialBlob.is_null() {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
                        .to_vec()
                };
                CredFree(achada as *const _);
                Ok(String::from_utf8(bytes).ok())
            }
        }

        fn apagar(&self, codigo: &str) -> Result<(), String> {
            let alvo = alvo(codigo);
            // SAFETY: `alvo` termina em zero e vive até o fim da chamada
            match unsafe { CredDeleteW(PCWSTR(alvo.as_ptr()), CRED_TYPE_GENERIC, None) } {
                Err(e) if !nao_existe(&e) => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(not(any(all(target_os = "linux", feature = "mpris"), target_os = "windows")))]
impl Cofre for Sistema {
    fn guardar(&self, _: &str, _: &str) -> Result<(), String> {
        Err("sem cofre nesta compilação".into())
    }

    fn ler(&self, _: &str) -> Result<Option<String>, String> {
        Err("sem cofre nesta compilação".into())
    }

    fn apagar(&self, _: &str) -> Result<(), String> {
        Err("sem cofre nesta compilação".into())
    }
}

#[cfg(test)]
pub mod falso {
    use super::Cofre;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    /// `None` = sistema sem cofre.
    #[derive(Clone)]
    pub struct Memoria(pub Option<Arc<Mutex<HashMap<String, String>>>>);

    impl Memoria {
        pub fn novo() -> Self {
            Self(Some(Arc::default()))
        }
        pub fn conteudo(&self) -> HashMap<String, String> {
            self.0.as_ref().unwrap().lock().unwrap().clone()
        }
    }

    impl Cofre for Memoria {
        fn guardar(&self, codigo: &str, segredo: &str) -> Result<(), String> {
            let m = self.0.as_ref().ok_or("sem cofre")?;
            m.lock().unwrap().insert(codigo.into(), segredo.into());
            Ok(())
        }
        fn ler(&self, codigo: &str) -> Result<Option<String>, String> {
            let m = self.0.as_ref().ok_or("sem cofre")?;
            Ok(m.lock().unwrap().get(codigo).cloned())
        }
        fn apagar(&self, codigo: &str) -> Result<(), String> {
            let m = self.0.as_ref().ok_or("sem cofre")?;
            m.lock().unwrap().remove(codigo);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Com um cofre de verdade. Manual: mexe no cofre de quem roda (só no
    /// item de teste) e pode abrir a janela de destrancar.
    #[test]
    #[ignore = "usa o cofre do sistema"]
    fn cofre_do_sistema_guarda_troca_e_apaga() {
        let codigo = "teste-do-furinar";
        Sistema.apagar(codigo).unwrap();
        assert_eq!(Sistema.ler(codigo), Ok(None));
        Sistema.guardar(codigo, "sal:um").unwrap();
        Sistema.guardar(codigo, "sal:dois").unwrap();
        assert_eq!(Sistema.ler(codigo), Ok(Some("sal:dois".into())));
        assert_eq!(Sistema.ler("teste-de-outro"), Ok(None));
        Sistema.apagar(codigo).unwrap();
        assert_eq!(Sistema.ler(codigo), Ok(None));
    }
}
