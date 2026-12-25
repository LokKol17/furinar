//! Servidor de música (API Subsonic): a conta, a conexão e o cartão das
//! configurações. Um servidor só.

use crate::cofre::Cofre;
use crate::config::ServidorSalvo;
use crate::subsonic::{self, Cliente, Credencial};
use crate::*;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

/// O que o app sabe do servidor.
#[derive(Default)]
pub struct EstadoServidor {
    pub salvo: Option<ServidorSalvo>,
    /// Só depois de conectar nesta abertura do app
    pub credencial: Option<Credencial>,
    /// Conexão ou remoção em andamento: a resposta chega por aqui
    pendente: Option<Receiver<Resposta>>,
}

enum Resposta {
    Conexao(Result<Conectado, Falha>),
    /// Servidor removido; `false` = o token ficou no cofre
    Removido(bool),
}

#[derive(Debug, PartialEq)]
pub enum Falha {
    /// Nada digitado e nada guardado que sirva
    FaltaSenha,
    /// A faixa é de um servidor que não está nas configurações
    SemConta,
    Servidor(subsonic::Erro),
}

/// O que está nos campos da tela, com o que já se sabe da conta.
pub struct Conexao {
    pub endereco: String,
    pub usuario: String,
    pub senha: String,
    pub salvo: Option<ServidorSalvo>,
    pub credencial: Option<Credencial>,
}

#[derive(Debug, PartialEq)]
pub struct Conectado {
    pub salvo: ServidorSalvo,
    pub credencial: Credencial,
    /// "Navidrome 0.60.3"
    pub servidor: String,
}

/// Confere a conta no servidor e, com senha nova, guarda o token no cofre.
/// Bloqueia na rede (e no cofre, que pode pedir para ser destrancado): só
/// fora da thread da interface.
pub fn conectar(pedido: Conexao, cofre: &dyn Cofre) -> Result<Conectado, Falha> {
    let endereco = subsonic::normalizar_endereco(&pedido.endereco)
        .ok_or(Falha::Servidor(subsonic::Erro::Endereco))?;
    let usuario = pedido.usuario.trim().to_string();
    if usuario.is_empty() {
        return Err(Falha::FaltaSenha);
    }
    let nova = !pedido.senha.is_empty();
    // Endereço ou usuário diferente: o token guardado não vai junto
    let mesma = pedido
        .salvo
        .as_ref()
        .filter(|s| s.endereco == endereco && s.usuario == usuario);
    let credencial = if nova {
        Credencial::da_senha(&pedido.senha)
    } else {
        let salvo = mesma.ok_or(Falha::FaltaSenha)?;
        pedido
            .credencial
            .or_else(|| do_cofre(cofre, salvo))
            .ok_or(Falha::FaltaSenha)?
    };
    let servidor = Cliente::novo(&endereco, &usuario, &credencial)
        .and_then(|c| c.ping())
        .map_err(Falha::Servidor)?;
    // O primeiro endereço dá o código: remover e cadastrar de novo o mesmo
    // servidor reencontra o que apontava para ele
    let (codigo, mut no_cofre) = pedido
        .salvo
        .map(|s| (s.codigo, s.no_cofre))
        .unwrap_or_else(|| (format!("{:x}", md5::compute(&endereco))[..8].into(), false));
    if nova {
        no_cofre = cofre
            .guardar(&codigo, &credencial.texto())
            .inspect_err(|e| eprintln!("cofre do sistema: {e}"))
            .is_ok();
    }
    Ok(Conectado {
        salvo: ServidorSalvo {
            codigo,
            endereco,
            usuario,
            no_cofre,
        },
        credencial,
        servidor,
    })
}

pub(crate) fn do_cofre(cofre: &dyn Cofre, salvo: &ServidorSalvo) -> Option<Credencial> {
    if !salvo.no_cofre {
        return None;
    }
    let texto = cofre
        .ler(&salvo.codigo)
        .inspect_err(|e| eprintln!("cofre do sistema: {e}"))
        .ok()??;
    Credencial::de_texto(&texto)
}

/// Apaga o token do cofre; `false` se ele ficou lá.
fn esquecer(salvo: &ServidorSalvo, cofre: &dyn Cofre) -> bool {
    !salvo.no_cofre
        || cofre
            .apagar(&salvo.codigo)
            .inspect_err(|e| eprintln!("cofre do sistema: {e}"))
            .is_ok()
}

/// Roda `trabalho` numa thread própria; a resposta sai em `processar`.
fn em_segundo_plano(
    estado: &mut EstadoServidor,
    trabalho: impl FnOnce() -> Resposta + Send + 'static,
) {
    let (tx, rx) = sync_channel(1);
    let criada = std::thread::Builder::new()
        .name("furinar-servidor".into())
        .spawn(move || {
            let _ = tx.send(trabalho());
        });
    estado.pendente = criada.is_ok().then_some(rx);
}

pub(crate) fn texto_da_falha(falha: &Falha, t: &dyn Fn(&str) -> String) -> String {
    use subsonic::Erro;
    match falha {
        Falha::FaltaSenha => t("srv_missing"),
        Falha::SemConta => t("srv_none"),
        Falha::Servidor(e) => match e {
            Erro::Endereco => t("srv_bad_address"),
            Erro::SemConexao(_) => t("srv_offline"),
            Erro::Certificado => t("srv_certificate"),
            Erro::TempoEsgotado => t("srv_timeout"),
            Erro::Redireciona(destino) => t("srv_redirect").replace("{destino}", destino),
            Erro::Login => t("srv_login"),
            Erro::SemToken => t("srv_no_token"),
            Erro::NaoSubsonic => t("srv_not_subsonic"),
            Erro::NaoEncontrado => t("srv_not_found"),
            Erro::Http(n) => t("srv_http_error").replace("{n}", &n.to_string()),
            Erro::Recusa(motivo) => t("srv_refused").replace("{motivo}", motivo),
            // Só dos downloads, que têm avisos próprios (`baixador.rs`)
            Erro::Cancelado | Erro::Disco(_) => String::new(),
        },
    }
}

fn texto_conectado(c: &Conectado, t: &dyn Fn(&str) -> String) -> String {
    let mut texto = t("srv_connected")
        .replace("{servidor}", &c.servidor)
        .replace("{u}", &c.salvo.usuario);
    if !c.salvo.no_cofre {
        texto.push(' ');
        texto.push_str(&t("srv_no_vault"));
    }
    if c.salvo.endereco.starts_with("http://") {
        texto.push(' ');
        texto.push_str(&t("srv_no_https"));
    }
    texto
}

pub(crate) fn tradutor(estado: &EstadoAudio) -> impl Fn(&str) -> String + use<> {
    let lang = translations::get_translations(&estado.idioma);
    move |k| lang.get(k).copied().unwrap_or("").to_string()
}

/// Campos e estado do cartão a partir da conta salva (abertura do app e
/// troca de idioma).
pub(crate) fn publicar(estado: &EstadoAudio, ui: &MainWindow) {
    let cartao = ui.global::<ServidorUi>();
    let salvo = estado.servidor.salvo.as_ref();
    cartao.set_salvo(salvo.is_some());
    cartao.set_dispensa_senha(
        estado.servidor.credencial.is_some() || salvo.is_some_and(|s| s.no_cofre),
    );
    cartao.set_ocupado(estado.servidor.pendente.is_some());
    cartao.set_endereco(salvo.map_or("", |s| s.endereco.as_str()).into());
    cartao.set_usuario(salvo.map_or("", |s| s.usuario.as_str()).into());
    let texto = salvo.map_or(String::new(), |s| {
        tradutor(estado)("srv_saved")
            .replace("{u}", &s.usuario)
            .replace("{servidor}", &s.endereco)
    });
    cartao.set_estado(texto.into());
    baixador::publicar_cache(estado, ui);
}

/// Resposta da thread (timer de 250 ms).
pub(crate) fn processar(estado: &mut EstadoAudio, ui: &MainWindow) {
    let Some(rx) = &estado.servidor.pendente else {
        return;
    };
    let resposta = match rx.try_recv() {
        Ok(r) => Some(r),
        Err(TryRecvError::Empty) => return,
        // A thread morreu sem responder: devolve os botões
        Err(TryRecvError::Disconnected) => None,
    };
    estado.servidor.pendente = None;
    let t = tradutor(estado);
    let texto = match resposta {
        Some(Resposta::Conexao(Ok(c))) => {
            let texto = texto_conectado(&c, &t);
            estado.servidor.salvo = Some(c.salvo);
            estado.servidor.credencial = Some(c.credencial);
            estado.abas_servidor.conta_mudou();
            salvar_configuracao(estado);
            publicar(estado, ui);
            // A senha já virou token: não fica nem no campo
            ui.global::<ServidorUi>().set_senha(SharedString::new());
            texto
        }
        Some(Resposta::Conexao(Err(falha))) => {
            if let Falha::Servidor(e) = &falha {
                eprintln!("servidor de música: {e:?}");
            }
            texto_da_falha(&falha, &t)
        }
        Some(Resposta::Removido(limpo)) => t(if limpo {
            "srv_removed"
        } else {
            "srv_removed_vault"
        }),
        None => String::new(),
    };
    let cartao = ui.global::<ServidorUi>();
    cartao.set_ocupado(false);
    cartao.set_estado(texto.into());
    // O cliente HTTP e a thread já se foram: devolve a memória
    Timer::single_shot(Duration::from_millis(500), memoria::aparar);
}

/// Liga os callbacks do cartão.
pub(crate) fn ligar(ui: &MainWindow, estado: &Rc<RefCell<EstadoAudio>>) {
    let cartao = ui.global::<ServidorUi>();
    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        cartao.on_conectar(move || {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            if e.servidor.pendente.is_some() {
                return;
            }
            let cartao = ui.global::<ServidorUi>();
            let pedido = Conexao {
                endereco: cartao.get_endereco().into(),
                usuario: cartao.get_usuario().into(),
                senha: cartao.get_senha().into(),
                salvo: e.servidor.salvo.clone(),
                credencial: e.servidor.credencial.clone(),
            };
            em_segundo_plano(&mut e.servidor, move || {
                Resposta::Conexao(conectar(pedido, &cofre::Sistema))
            });
            cartao.set_ocupado(e.servidor.pendente.is_some());
            cartao.set_estado(tradutor(&e)("srv_connecting").into());
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        cartao.on_remover(move || {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            if e.servidor.pendente.is_some() {
                return;
            }
            let Some(salvo) = e.servidor.salvo.take() else {
                return;
            };
            e.servidor.credencial = None;
            abas_servidor::conta_removida(&mut e, &ui);
            baixador::conta_removida(&mut e, &ui);
            salvar_configuracao(&e);
            em_segundo_plano(&mut e.servidor, move || {
                Resposta::Removido(esquecer(&salvo, &cofre::Sistema))
            });
            publicar(&e, &ui);
            ui.global::<ServidorUi>().set_senha(SharedString::new());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cofre::falso::Memoria;
    use crate::servidor_falso::{Resposta, ServidorFalso};

    fn pedido(s: &ServidorFalso, senha: &str) -> Conexao {
        Conexao {
            endereco: format!(" {}/ ", s.endereco),
            usuario: " ana ".into(),
            senha: senha.into(),
            salvo: None,
            credencial: None,
        }
    }

    /// Servidor que só aceita a conta `ana` com a senha dada.
    fn com_senha(senha: &'static str) -> ServidorFalso {
        ServidorFalso::novo(move |r| {
            let sal = r.campo("s").unwrap_or_default();
            let certo = format!("{:x}", md5::compute(format!("{senha}{sal}")));
            if r.campo("u") == Some("ana") && r.campo("t") == Some(certo.as_str()) {
                Resposta::ok("")
            } else {
                Resposta::erro(40, "Wrong username or password")
            }
        })
    }

    #[test]
    fn primeira_conexao_guarda_o_token_no_cofre() {
        let s = com_senha("segredo");
        let cofre = Memoria::novo();
        let c = conectar(pedido(&s, "segredo"), &cofre).expect("conecta");
        assert_eq!(c.salvo.endereco, s.endereco);
        assert_eq!(c.salvo.usuario, "ana");
        assert_eq!(c.salvo.codigo.len(), 8);
        assert_eq!(c.servidor, "Navidrome 0.60.3");
        assert!(c.salvo.no_cofre);
        let guardado = &cofre.conteudo()[&c.salvo.codigo];
        assert_eq!(*guardado, c.credencial.texto());
        assert!(!guardado.contains("segredo"));
    }

    #[test]
    fn senha_errada_nao_guarda_nada() {
        let s = com_senha("segredo");
        let cofre = Memoria::novo();
        assert_eq!(
            conectar(pedido(&s, "outra"), &cofre),
            Err(Falha::Servidor(subsonic::Erro::Login))
        );
        assert!(cofre.conteudo().is_empty());
    }

    /// Depois de reabrir o app: campo de senha vazio, token do cofre.
    #[test]
    fn reconecta_com_o_que_esta_no_cofre() {
        let s = com_senha("segredo");
        let cofre = Memoria::novo();
        let primeira = conectar(pedido(&s, "segredo"), &cofre).unwrap();
        let mut p = pedido(&s, "");
        p.salvo = Some(primeira.salvo.clone());
        let segunda = conectar(p, &cofre).unwrap();
        assert_eq!(segunda.salvo, primeira.salvo);
        assert_eq!(segunda.credencial, primeira.credencial);

        // Remover o servidor limpa o cofre
        assert!(esquecer(&segunda.salvo, &cofre));
        assert!(cofre.conteudo().is_empty());
    }

    /// Sem cofre a conta funciona até o app fechar; depois pede a senha.
    #[test]
    fn sem_cofre_vale_so_nesta_sessao() {
        let s = com_senha("segredo");
        let cofre = Memoria(None);
        let c = conectar(pedido(&s, "segredo"), &cofre).unwrap();
        assert!(!c.salvo.no_cofre);

        let mut p = pedido(&s, "");
        p.salvo = Some(c.salvo.clone());
        p.credencial = Some(c.credencial.clone());
        assert_eq!(conectar(p, &cofre).unwrap(), c);
        // Nada a apagar, então nada a avisar; se era para estar lá, avisa
        assert!(esquecer(&c.salvo, &cofre));
        let mut guardada = c.salvo.clone();
        guardada.no_cofre = true;
        assert!(!esquecer(&guardada, &cofre));

        let mut p = pedido(&s, "");
        p.salvo = Some(c.salvo);
        assert_eq!(conectar(p, &cofre), Err(Falha::FaltaSenha));
    }

    /// O token guardado não pode ir para um endereço que a pessoa acabou de
    /// digitar (talvez errado), nem valer para outra conta.
    #[test]
    fn endereco_ou_usuario_novo_pede_a_senha() {
        let antigo = com_senha("segredo");
        let novo = com_senha("segredo");
        let cofre = Memoria::novo();
        let c = conectar(pedido(&antigo, "segredo"), &cofre).unwrap();
        for (alvo, usuario) in [(&novo, "ana"), (&antigo, "bia")] {
            let mut p = pedido(alvo, "");
            p.usuario = usuario.into();
            p.salvo = Some(c.salvo.clone());
            p.credencial = Some(c.credencial.clone());
            assert_eq!(conectar(p, &cofre), Err(Falha::FaltaSenha), "{usuario}");
        }
        assert!(novo.recebidos().is_empty());

        // Com a senha, muda de endereço e mantém o código (os favoritos
        // apontam para ele)
        let mut p = pedido(&novo, "segredo");
        p.salvo = Some(c.salvo.clone());
        let mudou = conectar(p, &cofre).unwrap();
        assert_eq!(mudou.salvo.codigo, c.salvo.codigo);
        assert_eq!(mudou.salvo.endereco, novo.endereco);
        assert_eq!(cofre.conteudo().len(), 1);
    }

    #[test]
    fn campos_vazios_ou_invalidos_nem_saem_para_a_rede() {
        let s = com_senha("segredo");
        let cofre = Memoria::novo();
        let mut p = pedido(&s, "segredo");
        p.endereco = "ftp://x".into();
        assert_eq!(
            conectar(p, &cofre),
            Err(Falha::Servidor(subsonic::Erro::Endereco))
        );
        let mut p = pedido(&s, "segredo");
        p.usuario = " ".into();
        assert_eq!(conectar(p, &cofre), Err(Falha::FaltaSenha));
        assert_eq!(conectar(pedido(&s, ""), &cofre), Err(Falha::FaltaSenha));
        assert!(s.recebidos().is_empty());
    }

    /// Toda falha tem frase nos dois idiomas, sem marcador sobrando.
    #[test]
    fn cada_situacao_tem_frase() {
        use subsonic::Erro;
        for idioma in ["pt-br", "en"] {
            let lang = translations::get_translations(idioma);
            let t = |k: &str| lang.get(k).copied().unwrap_or("").to_string();
            let falhas = [
                Falha::FaltaSenha,
                Falha::Servidor(Erro::Endereco),
                Falha::Servidor(Erro::SemConexao("dns".into())),
                Falha::Servidor(Erro::Certificado),
                Falha::Servidor(Erro::TempoEsgotado),
                Falha::Servidor(Erro::Redireciona("https://b.casa".into())),
                Falha::Servidor(Erro::Login),
                Falha::Servidor(Erro::SemToken),
                Falha::Servidor(Erro::NaoSubsonic),
                Falha::Servidor(Erro::Http(502)),
                Falha::Servidor(Erro::Recusa("trial".into())),
                Falha::Servidor(Erro::NaoEncontrado),
            ];
            let mut textos: Vec<String> = falhas.iter().map(|f| texto_da_falha(f, &t)).collect();
            assert!(textos[5].contains("https://b.casa") && textos[9].contains("502"));

            let mut c = Conectado {
                salvo: ServidorSalvo {
                    codigo: "1a2b3c4d".into(),
                    endereco: "https://musica.casa".into(),
                    usuario: "ana".into(),
                    no_cofre: true,
                },
                credencial: Credencial::da_senha("x"),
                servidor: "Navidrome 0.60.3".into(),
            };
            let curto = texto_conectado(&c, &t);
            assert!(curto.contains("ana") && curto.contains("Navidrome 0.60.3"));
            // Os avisos só aparecem quando valem
            c.salvo.no_cofre = false;
            c.salvo.endereco = "http://musica.casa".into();
            let longo = texto_conectado(&c, &t);
            assert!(longo.contains(&t("srv_no_vault")) && longo.contains(&t("srv_no_https")));
            assert!(!curto.contains(&t("srv_no_vault")) && !curto.contains(&t("srv_no_https")));
            textos.extend([curto, longo]);
            for texto in textos {
                assert!(
                    !texto.is_empty() && !texto.contains('{'),
                    "{idioma}: {texto}"
                );
            }
        }
    }
}
