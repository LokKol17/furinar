//! Playlists do servidor de música como abas: a lista para escolher, a aba
//! aberta na hora com o que está guardado (`remotas.rs`) e a atualização em
//! segundo plano. Uma consulta de cada vez, cada uma na sua thread; as
//! respostas saem em `processar`, no timer de 250 ms.

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use crate::cofre::Cofre;
use crate::config::ServidorSalvo;
use crate::servidor::{Falha, do_cofre, texto_da_falha, tradutor};
use crate::subsonic::{self, Cliente, Credencial, Playlist, Resumo};
use crate::*;

/// Voltar à aba antes disto não pergunta de novo ao servidor.
const VALIDADE: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
enum Consulta {
    /// As playlists da conta
    Lista,
    /// As faixas da playlist com este id
    Playlist(String),
}

#[derive(Debug, PartialEq)]
enum Dados {
    Lista(Vec<Resumo>),
    Playlist(Playlist),
}

struct Resposta {
    /// A que serviu (pode ter vindo do cofre)
    credencial: Option<Credencial>,
    resultado: Result<Dados, Falha>,
}

struct Andamento {
    /// A conta de quando a consulta saiu
    conta: ServidorSalvo,
    consulta: Consulta,
    rx: Receiver<Resposta>,
}

enum Situacao {
    Buscando,
    Atualizada(Instant),
    Falhou(Falha),
}

#[derive(Default)]
pub struct EstadoAbas {
    fila: VecDeque<Consulta>,
    andamento: Option<Andamento>,
    /// Por id de playlist
    situacoes: HashMap<String, Situacao>,
    /// Id da playlist à vista, para notar quando muda
    vista: Option<String>,
    /// Para escolher; `None` = ainda buscando
    lista: Option<Result<Vec<Resumo>, Falha>>,
}

impl EstadoAbas {
    /// Clique na aba, mesmo na que já está à vista: vale conferir de novo.
    pub(crate) fn revisitar(&mut self) {
        self.vista = None;
    }

    /// Conta trocada ou conferida de novo: o que falhou antes pode dar certo.
    pub(crate) fn conta_mudou(&mut self) {
        self.situacoes.clear();
        self.vista = None;
    }

    fn precisa_atualizar(&self, id: &str, agora: Instant) -> bool {
        match self.situacoes.get(id) {
            Some(Situacao::Buscando) => false,
            Some(Situacao::Atualizada(quando)) => {
                agora.saturating_duration_since(*quando) >= VALIDADE
            }
            Some(Situacao::Falhou(_)) | None => true,
        }
    }
}

/// Faz a consulta com a credencial desta sessão ou, na falta, a do cofre.
/// Bloqueia na rede e no cofre: só fora da thread da interface.
fn consultar(
    conta: &ServidorSalvo,
    credencial: Option<Credencial>,
    consulta: &Consulta,
    cofre: &dyn Cofre,
) -> Resposta {
    let Some(credencial) = credencial.or_else(|| do_cofre(cofre, conta)) else {
        return Resposta {
            credencial: None,
            resultado: Err(Falha::FaltaSenha),
        };
    };
    let resultado = Cliente::novo(&conta.endereco, &conta.usuario, &credencial)
        .and_then(|c| match consulta {
            Consulta::Lista => c.playlists().map(Dados::Lista),
            Consulta::Playlist(id) => c.playlist(id).map(Dados::Playlist),
        })
        .map_err(Falha::Servidor);
    Resposta {
        credencial: Some(credencial),
        resultado,
    }
}

/// "12 faixas · 1 h 5 min · de ana" (o dono só quando é outra pessoa).
fn detalhe(r: &Resumo, usuario: &str, t: &dyn Fn(&str) -> String) -> String {
    let mut texto = match r.faixas {
        1 => t("srv_track_one"),
        n => t("srv_tracks").replace("{n}", &n.to_string()),
    };
    let minutos = (r.duracao.saturating_add(30) / 60).max(u32::from(r.duracao > 0));
    if minutos >= 60 {
        texto.push_str(&format!(" · {} h {} min", minutos / 60, minutos % 60));
    } else if minutos > 0 {
        texto.push_str(&format!(" · {minutos} min"));
    }
    if !r.dono.is_empty() && !r.dono.eq_ignore_ascii_case(usuario) {
        texto.push_str(" · ");
        texto.push_str(&t("srv_by").replace("{u}", &r.dono));
    }
    texto
}

/// Por que não deu, para quem está na aba ou na escolha (o cartão das
/// configurações fala dos campos dele).
fn motivo(falha: &Falha, t: &dyn Fn(&str) -> String) -> String {
    match falha {
        Falha::FaltaSenha => t("srv_need_login"),
        outra => texto_da_falha(outra, t),
    }
}

/// Esquece os dados das faixas do servidor que ninguém mais usa.
fn limpar(estado: &mut EstadoAudio) {
    let mut em_uso: HashSet<String> = estado
        .biblioteca
        .chaves()
        .filter(|k| remotas::e_remota(k))
        .cloned()
        .collect();
    for pasta in &estado.pastas {
        if let Tipo::Playlist { arquivo } = &pasta.tipo {
            em_uso.extend(
                playlists::ler(arquivo)
                    .into_iter()
                    .filter(|k| remotas::e_remota(k)),
            );
        }
    }
    // A que toca pode ter acabado de sair da playlist
    em_uso.extend(chave_atual(estado));
    estado.remotas.limpar(&em_uso);
}

/// Põe a consulta na fila (uma vez só) e a faz se nenhuma está em andamento.
fn pedir(estado: &mut EstadoAudio, consulta: Consulta) {
    let abas = &mut estado.abas_servidor;
    if abas.fila.contains(&consulta)
        || abas
            .andamento
            .as_ref()
            .is_some_and(|a| a.consulta == consulta)
    {
        return;
    }
    if let Consulta::Playlist(id) = &consulta {
        abas.situacoes.insert(id.clone(), Situacao::Buscando);
    }
    abas.fila.push_back(consulta);
    despachar(estado);
}

fn despachar(estado: &mut EstadoAudio) {
    if estado.abas_servidor.andamento.is_some() {
        return;
    }
    let Some(conta) = estado.servidor.salvo.clone() else {
        estado.abas_servidor.fila.clear();
        return;
    };
    let Some(consulta) = estado.abas_servidor.fila.pop_front() else {
        return;
    };
    let credencial = estado.servidor.credencial.clone();
    let (tx, rx) = sync_channel(1);
    let trabalho = {
        let (conta, consulta) = (conta.clone(), consulta.clone());
        move || {
            let _ = tx.send(consultar(&conta, credencial, &consulta, &cofre::Sistema));
        }
    };
    // Sem a thread, o canal nasce fechado e `receber` trata como falha
    if let Err(e) = std::thread::Builder::new()
        .name("furinar-servidor".into())
        .spawn(trabalho)
    {
        eprintln!("servidor de música: {e}");
    }
    estado.abas_servidor.andamento = Some(Andamento {
        conta,
        consulta,
        rx,
    });
}

/// Timer de 250 ms: o que chegou do servidor, e a aba que acabou de ficar à
/// vista (por um clique, na abertura do app, ao fechar a vizinha).
pub(crate) fn processar(estado: &mut EstadoAudio, ui: &MainWindow) {
    receber(estado, ui);
    let id = match estado.pastas.get(estado.aba_visivel).map(|p| &p.tipo) {
        Some(Tipo::Remota { id, .. }) => Some(id),
        _ => None,
    };
    if id == estado.abas_servidor.vista.as_ref() {
        return;
    }
    let id = id.cloned();
    estado.abas_servidor.vista = id.clone();
    if let Some(id) = id
        && estado.abas_servidor.precisa_atualizar(&id, Instant::now())
    {
        pedir(estado, Consulta::Playlist(id));
        publicar_aba(estado, ui);
    }
}

fn receber(estado: &mut EstadoAudio, ui: &MainWindow) {
    let Some(a) = &estado.abas_servidor.andamento else {
        return;
    };
    let resposta = match a.rx.try_recv() {
        Ok(r) => r,
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Resposta {
            credencial: None,
            resultado: Err(Falha::Servidor(subsonic::Erro::SemConexao(
                "a consulta parou no meio".into(),
            ))),
        },
    };
    let Some(Andamento {
        conta, consulta, ..
    }) = estado.abas_servidor.andamento.take()
    else {
        return;
    };
    if estado.servidor.salvo.as_ref() != Some(&conta) {
        // A conta mudou enquanto a resposta vinha: pergunta de novo com a
        // nova (sem conta nenhuma, `despachar` esvazia a fila)
        estado.abas_servidor.fila.push_front(consulta);
    } else {
        if let Err(falha) = &resposta.resultado {
            eprintln!("servidor de música: {falha:?}");
        }
        if resposta.credencial.is_some() {
            estado.servidor.credencial = resposta.credencial;
        }
        match (consulta, resposta.resultado) {
            (Consulta::Lista, Ok(Dados::Lista(mut lista))) => {
                lista.sort_by_cached_key(|p| track::normalizar_busca(&p.nome));
                estado.abas_servidor.lista = Some(Ok(lista));
                publicar_lista(estado, ui);
            }
            (Consulta::Lista, Err(falha)) => {
                estado.abas_servidor.lista = Some(Err(falha));
                publicar_lista(estado, ui);
            }
            (Consulta::Playlist(id), Ok(Dados::Playlist(nova))) => {
                playlist_chegou(estado, ui, &conta.codigo, id, nova);
            }
            (Consulta::Playlist(id), Err(falha)) => {
                playlist_falhou(estado, ui, &conta.codigo, id, falha);
            }
            // `consultar` responde o que foi perguntado
            (_, Ok(_)) => {}
        }
    }
    despachar(estado);
    if estado.abas_servidor.andamento.is_none() {
        // O cliente HTTP, a resposta e a thread já se foram
        Timer::single_shot(Duration::from_millis(500), memoria::aparar);
    }
}

fn aba_da_playlist(estado: &EstadoAudio, codigo: &str, id: &str) -> Option<usize> {
    estado.pastas.iter().position(
        |p| matches!(&p.tipo, Tipo::Remota { codigo: c, id: i } if c == codigo && i == id),
    )
}

fn playlist_chegou(
    estado: &mut EstadoAudio,
    ui: &MainWindow,
    codigo: &str,
    id: String,
    nova: Playlist,
) {
    let mudou = estado.remotas.atualizar(codigo, nova);
    let aba = aba_da_playlist(estado, codigo, &id);
    estado
        .abas_servidor
        .situacoes
        .insert(id.clone(), Situacao::Atualizada(Instant::now()));
    if mudou && let Some(aba) = aba {
        if let Some(p) = estado.remotas.aberta(codigo, &id) {
            estado.pastas[aba].nome = p.nome.clone();
        }
        ponte_playlists::renovar(estado, ui, aba);
        atualizar_abas(estado, ui);
        limpar(estado);
        estado.remotas.salvar();
    }
    publicar_aba(estado, ui);
}

/// Fica o que estava guardado. Só avisa quem está olhando a aba.
fn playlist_falhou(
    estado: &mut EstadoAudio,
    ui: &MainWindow,
    codigo: &str,
    id: String,
    falha: Falha,
) {
    if let Some(aba) = aba_da_playlist(estado, codigo, &id)
        && aba == estado.aba_visivel
        && !estado.pastas[aba].tracks.is_empty()
    {
        let t = tradutor(estado);
        avisar(
            ui,
            &t("srv_update_failed")
                .replace("{nome}", &estado.pastas[aba].nome)
                .replace("{motivo}", &motivo(&falha, &t)),
        );
    }
    estado
        .abas_servidor
        .situacoes
        .insert(id, Situacao::Falhou(falha));
    publicar_aba(estado, ui);
}

/// O que a aba à vista diz quando não tem faixa nenhuma para mostrar.
pub(crate) fn publicar_aba(estado: &EstadoAudio, ui: &MainWindow) {
    let t = tradutor(estado);
    let texto = match estado.pastas.get(estado.aba_visivel) {
        // Com faixas, a lista só está vazia por causa da busca
        Some(p) if p.tracks.is_empty() => match &p.tipo {
            Tipo::Remota { id, .. } => match estado.abas_servidor.situacoes.get(id) {
                Some(Situacao::Atualizada(_)) => t("srv_tab_empty"),
                Some(Situacao::Falhou(falha)) => motivo(falha, &t),
                Some(Situacao::Buscando) | None => t("srv_loading"),
            },
            _ => String::new(),
        },
        _ => String::new(),
    };
    ui.global::<ServidorUi>().set_aba_texto(texto.into());
}

/// A escolha de playlist: as linhas e, sem elas, o porquê.
fn publicar_lista(estado: &EstadoAudio, ui: &MainWindow) {
    let t = tradutor(estado);
    let tela = ui.global::<ServidorUi>();
    let mut linhas = Vec::new();
    let texto = match (&estado.servidor.salvo, &estado.abas_servidor.lista) {
        (None, _) => t("srv_none"),
        (Some(_), None) => t("srv_loading"),
        (Some(_), Some(Err(falha))) => motivo(falha, &t),
        (Some(_), Some(Ok(lista))) if lista.is_empty() => t("srv_list_empty"),
        (Some(conta), Some(Ok(lista))) => {
            linhas.extend(lista.iter().map(|p| PlaylistServidor {
                id: p.id.as_str().into(),
                nome: p.nome.as_str().into(),
                detalhe: detalhe(p, &conta.usuario, &t).into(),
                aberta: estado.remotas.aberta(&conta.codigo, &p.id).is_some(),
            }));
            String::new()
        }
    };
    tela.set_playlists(ModelRc::new(VecModel::from(linhas)));
    tela.set_playlists_estado(texto.into());
}

/// As abas da sessão anterior, com o que está guardado: nada de rede aqui.
pub(crate) fn carregar_abas(estado: &mut EstadoAudio) {
    let Some(conta) = &estado.servidor.salvo else {
        return;
    };
    let abas: Vec<PastaMusical> = estado
        .remotas
        .abertas(&conta.codigo)
        .map(PastaMusical::remota)
        .collect();
    for aba in abas {
        let pos = abas_do_servidor(estado).end;
        inserir_aba(estado, pos, aba);
    }
}

/// Abre a playlist como aba, ou vai para a que já existe. As faixas chegam
/// quando `processar` notar a aba nova.
fn abrir(estado: &mut EstadoAudio, ui: &MainWindow, id: &str) {
    let Some(codigo) = estado.servidor.salvo.as_ref().map(|s| s.codigo.clone()) else {
        return;
    };
    let aba = match aba_da_playlist(estado, &codigo, id) {
        Some(aba) => aba,
        None => {
            let nome = match &estado.abas_servidor.lista {
                Some(Ok(lista)) => lista.iter().find(|p| p.id == id).map(|p| p.nome.clone()),
                _ => None,
            };
            estado.remotas.abrir(&codigo, id, &nome.unwrap_or_default());
            estado.remotas.salvar();
            let Some(aberta) = estado.remotas.aberta(&codigo, id) else {
                return;
            };
            let pasta = PastaMusical::remota(aberta);
            let pos = abas_do_servidor(estado).end;
            inserir_aba(estado, pos, pasta);
            pos
        }
    };
    estado.abas_servidor.revisitar();
    ponte_playlists::mostrar(estado, ui, aba);
    salvar_configuracao(estado);
}

/// A aba da playlist foi fechada: ela não volta na próxima abertura.
pub(crate) fn esquecer(estado: &mut EstadoAudio, codigo: &str, id: &str) {
    estado.remotas.fechar(codigo, id);
    estado.abas_servidor.situacoes.remove(id);
    limpar(estado);
    estado.remotas.salvar();
}

/// O servidor saiu das configurações: as abas dele fecham. As faixas que
/// estão nas favoritas e nas playlists locais continuam lá.
pub(crate) fn conta_removida(estado: &mut EstadoAudio, ui: &MainWindow) {
    estado.abas_servidor.conta_mudou();
    estado.abas_servidor.fila.clear();
    estado.abas_servidor.lista = None;
    let abas = abas_do_servidor(estado);
    for aba in abas.rev() {
        fechar_pasta(estado, ui, aba);
    }
}

/// Liga os callbacks da UI desta área.
pub(crate) fn ligar(ui: &MainWindow, estado: &Rc<RefCell<EstadoAudio>>) {
    let tela = ui.global::<ServidorUi>();
    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        tela.on_escolher(move || {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            // Sempre a lista de agora, nunca a da última vez
            e.abas_servidor.lista = None;
            if e.servidor.salvo.is_some() {
                pedir(&mut e, Consulta::Lista);
            }
            publicar_lista(&e, &ui);
            ui.global::<ServidorUi>().set_escolhendo(true);
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        tela.on_abrir_playlist(move |id| {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            ui.global::<ServidorUi>().set_escolhendo(false);
            abrir(&mut estado.borrow_mut(), &ui, &id);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cofre::falso::Memoria;
    use crate::servidor_falso::{Resposta as Http, ServidorFalso};

    fn conta(s: &ServidorFalso, no_cofre: bool) -> ServidorSalvo {
        ServidorSalvo {
            codigo: "c".into(),
            endereco: s.endereco.clone(),
            usuario: "ana".into(),
            no_cofre,
        }
    }

    fn com_uma_playlist() -> ServidorFalso {
        ServidorFalso::novo(|r| {
            if r.linha.contains("getPlaylists") {
                Http::ok(r#","playlists":{"playlist":[{"id":"p1","name":"Treino"}]}"#)
            } else {
                Http::ok(
                    r#","playlist":{"id":"p1","name":"Treino","entry":[{"id":"a","title":"A"}]}"#,
                )
            }
        })
    }

    /// App recém-aberto: o token vem do cofre e fica para as próximas.
    #[test]
    fn consulta_com_o_token_do_cofre() {
        let s = com_uma_playlist();
        let cofre = Memoria::novo();
        let credencial = Credencial::da_senha("segredo");
        cofre.guardar("c", &credencial.texto()).unwrap();

        let r = consultar(&conta(&s, true), None, &Consulta::Lista, &cofre);
        assert_eq!(r.credencial, Some(credencial.clone()));
        let Ok(Dados::Lista(lista)) = r.resultado else {
            panic!("esperava a lista");
        };
        assert_eq!(lista[0].nome, "Treino");
        assert_eq!(
            s.recebidos()[0].campo("s"),
            credencial.texto().split(':').next()
        );

        // Já com ela na mão, nem olha o cofre
        let consulta = Consulta::Playlist("p1".into());
        let r = consultar(
            &conta(&s, true),
            Some(credencial),
            &consulta,
            &Memoria(None),
        );
        let Ok(Dados::Playlist(p)) = r.resultado else {
            panic!("esperava a playlist");
        };
        assert_eq!(p.faixas[0].titulo, "A");
        for pedido in s.recebidos() {
            assert!(!pedido.corpo.contains("segredo"));
        }
    }

    #[test]
    fn sem_token_nao_sai_para_a_rede() {
        let s = com_uma_playlist();
        for (no_cofre, cofre) in [(false, Memoria::novo()), (true, Memoria(None))] {
            let r = consultar(&conta(&s, no_cofre), None, &Consulta::Lista, &cofre);
            assert_eq!(r.resultado, Err(Falha::FaltaSenha));
            assert_eq!(r.credencial, None);
        }
        assert!(s.recebidos().is_empty());
    }

    #[test]
    fn pergunta_de_novo_so_quando_vale() {
        let agora = Instant::now();
        let mut e = EstadoAbas::default();
        assert!(e.precisa_atualizar("p1", agora), "nunca buscada");
        e.situacoes.insert("p1".into(), Situacao::Buscando);
        assert!(!e.precisa_atualizar("p1", agora));
        e.situacoes.insert("p1".into(), Situacao::Atualizada(agora));
        assert!(!e.precisa_atualizar("p1", agora + Duration::from_secs(5)));
        assert!(e.precisa_atualizar("p1", agora + VALIDADE));
        let falha = Falha::Servidor(subsonic::Erro::TempoEsgotado);
        e.situacoes.insert("p1".into(), Situacao::Falhou(falha));
        assert!(e.precisa_atualizar("p1", agora));
    }

    #[test]
    fn linha_da_escolha() {
        let lang = translations::get_translations("pt-br");
        let t = |k: &str| lang.get(k).copied().unwrap_or("").to_string();
        let mut r = Resumo {
            id: "p1".into(),
            nome: "Treino".into(),
            faixas: 12,
            duracao: 3905,
            dono: "ana".into(),
        };
        assert_eq!(detalhe(&r, "Ana", &t), "12 faixas · 1 h 5 min");
        assert_eq!(detalhe(&r, "bia", &t), "12 faixas · 1 h 5 min · de ana");
        r.faixas = 1;
        r.duracao = 200;
        r.dono.clear();
        assert_eq!(detalhe(&r, "bia", &t), "1 faixa · 3 min");
        r.faixas = 0;
        r.duracao = 0;
        assert_eq!(detalhe(&r, "bia", &t), "0 faixas");
    }

    /// Fechar a aba não pode apagar o nome de uma favorita, de uma faixa já
    /// tocada ou de uma que está numa playlist local.
    #[test]
    fn limpar_respeita_a_biblioteca_e_as_playlists_locais() {
        let arquivo =
            std::env::temp_dir().join(format!("furinar-limpar-{}.m3u8", std::process::id()));
        fs::write(&arquivo, "#EXTM3U\nsubsonic://c/lista\n").unwrap();
        let mut e = EstadoAudio::default();
        e.pastas.push(PastaMusical::playlist(arquivo.clone()));
        e.remotas.abrir("c", "p1", "Treino");
        let faixas = ["favorita", "ouvida", "lista", "solta"]
            .map(|id| subsonic::Faixa {
                id: id.into(),
                titulo: id.into(),
                artista: None,
                album: None,
                numero: 0,
                duracao: 0,
                adicionado: 0,
                ganho: None,
                tamanho: 0,
                sufixo: String::new(),
                capa: None,
            })
            .to_vec();
        e.remotas.atualizar(
            "c",
            Playlist {
                id: "p1".into(),
                nome: "Treino".into(),
                faixas,
            },
        );
        e.biblioteca.alternar_favorita("subsonic://c/favorita");
        e.biblioteca.contar("subsonic://c/ouvida");
        e.remotas.fechar("c", "p1");
        limpar(&mut e);
        fs::remove_file(&arquivo).unwrap();
        for (id, fica) in [
            ("favorita", true),
            ("ouvida", true),
            ("lista", true),
            ("solta", false),
        ] {
            let chave = format!("subsonic://c/{id}");
            assert_eq!(e.remotas.faixa(&chave).is_some(), fica, "{id}");
        }
    }
}
