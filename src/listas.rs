//! Abas e listas: scan, ordem de exibição, listas especiais (favoritas,
//! mais tocadas, álbum) e o que a lista da UI mostra.

use crate::*;

/// Marca na UI a posição da faixa atual na lista visível.
///
/// Só destaca quando a aba visível é a mesma de onde a faixa vem: marcar
/// "tocando" numa lista que não é a de origem confunde.
pub(crate) fn atualizar_selecao_visivel(estado: &EstadoAudio, ui: &MainWindow) {
    let pos = if estado.pasta_reproducao == Some(estado.aba_visivel) {
        estado
            .indice_atual
            .and_then(|idx| estado.indices_visiveis.iter().position(|&i| i == idx))
    } else {
        None
    };
    ui.set_indice_selecionado(pos.map_or(-1, |p| p as i32));
    ui.set_linha_tocando(pos.map_or(-1, |p| p as i32));
}

/// Reconstrói a lista da aba visível aplicando o filtro e atualiza a seleção.
pub(crate) fn atualizar_lista(estado: &mut EstadoAudio, ui: &MainWindow) {
    let indices = ordem_lista(estado, estado.aba_visivel, &estado.filtro);
    let modelo: Vec<LinhaLista> = match estado.pastas.get(estado.aba_visivel) {
        Some(pasta) => indices
            .iter()
            .map(|&i| LinhaLista {
                texto: texto_exibicao(&pasta.tracks[i]).into(),
                favorita: pasta
                    .chave_faixa(i)
                    .is_some_and(|k| estado.biblioteca.e_favorita(&k)),
                video: ffmpeg::e_video(Path::new(&pasta.tracks[i].path)),
            })
            .collect(),
        None => Vec::new(),
    };

    estado.indices_visiveis = indices;
    ui.set_musicas(ModelRc::new(VecModel::from(modelo)));
    ui.set_ordem_atual(
        estado
            .pastas
            .get(estado.aba_visivel)
            .map_or(0, |p| p.ordem.indice() as i32),
    );
    let pasta = estado.pastas.get(estado.aba_visivel);
    ui.set_midia_atual(pasta.map_or(0, |p| p.midia.indice() as i32));
    // O filtro só aparece em aba com vídeo (ou já filtrada)
    ui.set_aba_tem_video(pasta.is_some_and(|p| {
        p.midia != Midia::Tudo || p.tracks.iter().any(|t| ffmpeg::e_video(Path::new(&t.path)))
    }));
    abas_servidor::publicar_aba(estado, ui);
    atualizar_favorita_atual(estado, ui);

    atualizar_selecao_visivel(estado, ui);
    atualizar_painel(estado, ui);
    // O filtro da aba que toca muda a ordem de navegação
    atualizar_fila(estado);
}

/// Espelha a lista de pastas e os índices das abas na UI.
pub(crate) fn atualizar_abas(estado: &EstadoAudio, ui: &MainWindow) {
    let lang = translations::get_translations(&estado.idioma);
    let nomes: Vec<SharedString> = estado
        .pastas
        .iter()
        .map(|p| match p.tipo {
            Tipo::Favoritas => lang.get("tab_favorites").copied().unwrap_or("").into(),
            Tipo::MaisTocadas => lang.get("tab_most_played").copied().unwrap_or("").into(),
            _ => p.nome.as_str().into(),
        })
        .collect();
    ui.set_abas(ModelRc::new(VecModel::from(nomes)));
    ui.set_fim_playlists(fim_playlists(estado) as i32);
    let do_servidor = abas_do_servidor(estado);
    ui.set_inicio_servidor(do_servidor.start as i32);
    ui.set_fim_servidor(do_servidor.end as i32);
    let nomes_playlists: Vec<SharedString> = estado
        .pastas
        .iter()
        .filter(|p| p.e_playlist())
        .map(|p| p.nome.as_str().into())
        .collect();
    ui.set_playlist_nomes(ModelRc::new(VecModel::from(nomes_playlists)));
    let visivel = estado.pastas.get(estado.aba_visivel);
    ui.set_aba_e_playlist(visivel.is_some_and(PastaMusical::e_playlist));
    ui.set_aba_ativa(estado.aba_visivel as i32);
    ui.set_aba_tocando(estado.pasta_reproducao.map_or(-1, |i| i as i32));
}

/// Escaneia a pasta na primeira vez que ela é necessária. Idempotente.
pub(crate) fn garantir_pasta_carregada(estado: &mut EstadoAudio, indice: usize) {
    let escanear_sub = estado.escanear_subpastas;
    let Some(pasta) = estado.pastas.get(indice) else {
        return;
    };
    if pasta.carregada {
        return;
    }
    let chaves: Vec<String> = match &pasta.tipo {
        Tipo::Playlist { arquivo } => playlists::ler(arquivo),
        Tipo::Favoritas => estado.biblioteca.favoritas().to_vec(),
        Tipo::MaisTocadas => estado
            .biblioteca
            .mais_tocadas(biblioteca::TAMANHO_MAIS_TOCADAS)
            .into_iter()
            .map(String::from)
            .collect(),
        Tipo::Pasta => Vec::new(),
        Tipo::Remota { codigo, id } => estado
            .remotas
            .aberta(codigo, id)
            .map(|p| p.faixas.clone())
            .unwrap_or_default(),
        // A aba do álbum já nasce com as faixas
        Tipo::Album { .. } => return,
    };
    if pasta.tipo != Tipo::Pasta {
        let tracks = faixas_por_chave(&estado.pastas, &chaves, &estado.metadados, &estado.remotas);
        let pasta = &mut estado.pastas[indice];
        pasta.tracks = tracks;
        pasta.carregada = true;
        return;
    }

    let tracks = escanear(
        &estado.pastas[indice].caminho,
        escanear_sub,
        &estado.metadados,
    );
    let pasta = &mut estado.pastas[indice];
    pasta.tracks = tracks;
    pasta.carregada = true;
}

/// Faixas de uma pasta, em ordem de nome, com as correções da web por cima.
pub(crate) fn escanear(
    caminho: &Path,
    recursivo: bool,
    banco: &metadados::Banco,
) -> Vec<TrackInfo> {
    let mut tracks = Vec::new();
    coletar_arquivos_audio(caminho, caminho, recursivo, &mut tracks);
    ffmpeg::gravar_cache();
    tracks.sort_by(|a, b| a.path.cmp(&b.path));
    banco.aplicar(&mut tracks, |t| chave_faixa(caminho, &t.path));
    tracks
}

/// Faixas das listas especiais, a partir dos caminhos. Quem já está numa pasta
/// carregada vem de lá (sem ler o arquivo de novo); a do servidor de música,
/// do que está guardado dela; o resto é lido agora. O que sumiu fica de fora.
pub(crate) fn faixas_por_chave(
    pastas: &[PastaMusical],
    chaves: &[String],
    banco: &metadados::Banco,
    remotas: &remotas::Remotas,
) -> Vec<TrackInfo> {
    let mut conhecidas: HashMap<String, &TrackInfo> = HashMap::new();
    for pasta in pastas
        .iter()
        .filter(|p| p.tipo == Tipo::Pasta && p.carregada)
    {
        for t in &pasta.tracks {
            conhecidas.insert(chave_faixa(&pasta.caminho, &t.path), t);
        }
    }
    chaves
        .iter()
        .filter_map(|chave| {
            let mut t = match conhecidas.get(chave) {
                Some(t) => (*t).clone(),
                None => {
                    let mut t = if remotas::e_remota(chave) {
                        remotas.faixa(chave)?
                    } else {
                        let caminho = Path::new(chave);
                        if !caminho.is_file() {
                            return None;
                        }
                        track::ler_faixa(caminho, chave.clone())
                    };
                    if let Some(c) = banco.correcao(chave) {
                        c.aplicar(&mut t);
                    }
                    t
                }
            };
            t.path = chave.clone();
            Some(t)
        })
        .collect()
}

/// Ordem de exibição e navegação de uma lista: filtro da busca e depois a
/// ordem escolhida para a aba.
pub(crate) fn ordem_lista(estado: &EstadoAudio, indice: usize, filtro: &str) -> Vec<usize> {
    let Some(pasta) = estado.pastas.get(indice) else {
        return Vec::new();
    };
    let mut ordem = ordem_filtrada(&pasta.tracks, filtro);
    if pasta.midia != Midia::Tudo {
        ordem.retain(|&i| {
            pasta
                .midia
                .aceita(ffmpeg::e_video(Path::new(&pasta.tracks[i].path)))
        });
    }
    track::ordenar(&mut ordem, &pasta.tracks, pasta.ordem, |i| {
        pasta
            .chave_faixa(i)
            .map_or(0, |k| estado.biblioteca.reproducoes(&k))
    });
    ordem
}

/// Acha de novo a faixa atual na lista que toca, pelo nome: depois de um
/// reescaneio ou de uma lista especial remontada, as posições mudam.
/// `false` quando ela não está mais lá.
pub(crate) fn reposicionar_atual(estado: &mut EstadoAudio) -> bool {
    let (Some(p), Some(nome)) = (estado.pasta_reproducao, estado.arquivo_atual.as_deref()) else {
        return true;
    };
    let novo = estado
        .pastas
        .get(p)
        .and_then(|pasta| pasta.tracks.iter().position(|t| t.path == nome));
    estado.indice_atual = novo;
    novo.is_some()
}

/// Remonta uma lista especial depois que as favoritas ou as contagens
/// mudaram. Se ela está tocando e a faixa atual sairia dela, espera: a lista
/// seria puxada debaixo do que toca. Volta a ser montada na próxima visita.
pub(crate) fn renovar_especial(estado: &mut EstadoAudio, ui: &MainWindow, indice: usize) {
    let Some(pasta) = estado.pastas.get_mut(indice) else {
        return;
    };
    pasta.carregada = false;
    let visivel = estado.aba_visivel == indice;
    let tocando = estado.pasta_reproducao == Some(indice);
    if !visivel && !tocando {
        return;
    }
    let antes = std::mem::take(&mut estado.pastas[indice].tracks);
    garantir_pasta_carregada(estado, indice);
    if tocando {
        if !reposicionar_atual(estado) {
            // Fica como estava até a faixa acabar
            let pasta = &mut estado.pastas[indice];
            pasta.tracks = antes;
            pasta.carregada = false;
            reposicionar_atual(estado);
            if visivel {
                atualizar_lista(estado, ui);
            }
            return;
        }
        estado.sacola_shuffle.clear();
        estado.sorteio.clear();
    }
    if visivel {
        atualizar_lista(estado, ui);
    }
}

/// Abre uma pasta: entra como nova aba, ou só troca para a aba já existente.
/// Não interfere na reprodução em andamento.
pub(crate) fn abrir_pasta(estado: &mut EstadoAudio, ui: &MainWindow, caminho: PathBuf) {
    if let Some(idx) = estado
        .pastas
        .iter()
        .position(|p| p.tipo == Tipo::Pasta && p.caminho == caminho)
    {
        estado.aba_visivel = idx;
        // Pode ser uma pasta que ainda não foi visitada nesta sessão
        garantir_pasta_carregada(estado, idx);
        atualizar_abas(estado, ui);
        atualizar_lista(estado, ui);
        return;
    }

    let tracks = escanear(&caminho, estado.escanear_subpastas, &estado.metadados);
    let mut pasta = PastaMusical::pasta(caminho);
    pasta.tracks = tracks;
    // Já escaneada acima: não passa pelo caminho preguiçoso
    pasta.carregada = true;
    // Antes das abas do servidor e da do álbum, que fica sempre por último
    let pos = abas_do_servidor(estado).start;
    estado.pastas.insert(pos, pasta);
    if let Some(p) = estado.pasta_reproducao.as_mut()
        && *p >= pos
    {
        *p += 1;
    }
    estado.aba_visivel = pos;

    atualizar_abas(estado, ui);
    atualizar_lista(estado, ui);
}

/// Fecha uma aba. Se era a pasta que estava tocando, a reprodução para.
pub(crate) fn fechar_pasta(estado: &mut EstadoAudio, ui: &MainWindow, idx: usize) {
    // As listas especiais não fecham; playlist só sai apagando (a aba
    // voltaria na próxima vez, já que o arquivo continua lá)
    if idx < ESPECIAIS || estado.pastas.get(idx).is_none_or(PastaMusical::e_playlist) {
        return;
    }
    let tipo = estado.pastas[idx].tipo.clone();
    remover_aba(estado, ui, idx);
    if let Tipo::Remota { codigo, id } = tipo {
        abas_servidor::esquecer(estado, &codigo, &id);
    }
}

/// Tira a aba `idx` (já validada) e acerta os índices.
pub(crate) fn remover_aba(estado: &mut EstadoAudio, ui: &MainWindow, idx: usize) {
    if estado.pasta_reproducao == Some(idx) {
        stop_music(estado, ui);
        estado.pasta_reproducao = None;
        estado.indice_atual = None;
        estado.arquivo_atual = None;
    } else if let Some(p) = estado.pasta_reproducao
        && p > idx
    {
        estado.pasta_reproducao = Some(p - 1);
    }

    estado.pastas.remove(idx);

    if estado.aba_visivel > idx {
        estado.aba_visivel -= 1;
    } else if estado.aba_visivel >= estado.pastas.len() {
        // Cai para a última aba restante, que pode nunca ter sido visitada
        estado.aba_visivel = estado.pastas.len().saturating_sub(1);
    }

    let aba = estado.aba_visivel;
    garantir_pasta_carregada(estado, aba);

    atualizar_abas(estado, ui);
    atualizar_lista(estado, ui);
    atualizar_imersivo(estado, ui);
}

/// Põe `pasta` na posição `pos`, deslocando os índices que apontam para as
/// abas dali em diante.
pub(crate) fn inserir_aba(estado: &mut EstadoAudio, pos: usize, pasta: PastaMusical) {
    let pos = pos.min(estado.pastas.len());
    estado.pastas.insert(pos, pasta);
    // Posto no fim não desloca ninguém
    if pos + 1 == estado.pastas.len() {
        return;
    }
    if let Some(p) = estado.pasta_reproducao.as_mut()
        && *p >= pos
    {
        *p += 1;
    }
    if estado.aba_visivel >= pos {
        estado.aba_visivel += 1;
    }
}

/// Fim das abas de playlist (elas vêm logo depois das especiais).
pub(crate) fn fim_playlists(estado: &EstadoAudio) -> usize {
    ESPECIAIS
        + estado.pastas[ESPECIAIS.min(estado.pastas.len())..]
            .iter()
            .take_while(|p| p.e_playlist())
            .count()
}

/// Posições das abas do servidor de música: depois das pastas, antes da aba
/// do álbum. Sem nenhuma, a posição onde entra a primeira.
pub(crate) fn abas_do_servidor(estado: &EstadoAudio) -> std::ops::Range<usize> {
    let inicio = estado
        .pastas
        .iter()
        .position(|p| matches!(p.tipo, Tipo::Remota { .. } | Tipo::Album { .. }))
        .unwrap_or(estado.pastas.len());
    let n = estado.pastas[inicio..]
        .iter()
        .take_while(|p| p.e_remota())
        .count();
    inicio..inicio + n
}

/// Abre (ou troca) a aba do álbum com as faixas do grupo, na ordem do disco,
/// e toca a primeira.
pub(crate) fn abrir_album(estado: &mut EstadoAudio, ui: &MainWindow, grupo: &track::GrupoAlbum) {
    let Some(origem) = estado.pastas.get(estado.aba_visivel) else {
        return;
    };
    let mut tracks: Vec<TrackInfo> = grupo
        .faixas
        .iter()
        .filter_map(|&i| {
            let mut t = origem.tracks.get(i)?.clone();
            t.path = chave_faixa(&origem.caminho, &t.path);
            Some(t)
        })
        .collect();
    tracks.sort_by(|a, b| a.numero.cmp(&b.numero).then_with(|| a.path.cmp(&b.path)));
    let chave_origem = match &origem.tipo {
        Tipo::Album { origem } => origem.clone(),
        _ => origem.chave(),
    };
    abrir_aba_temporaria(estado, ui, chave_origem, grupo.nome.clone(), tracks, 0);
    ui.set_imv_guia(0);
}

/// Põe (ou troca) a aba temporária, sempre a última e nunca salva, com estas
/// faixas (caminhos absolutos em `path`), e toca a de índice `inicio`.
fn abrir_aba_temporaria(
    estado: &mut EstadoAudio,
    ui: &MainWindow,
    origem: String,
    nome: String,
    tracks: Vec<TrackInfo>,
    inicio: usize,
) {
    let mut pasta = PastaMusical::especial(Tipo::Album { origem }, Ordem::Padrao);
    pasta.nome = nome;
    pasta.tracks = tracks;
    pasta.carregada = true;

    // Uma aba temporária só, sempre a última
    let pos = match estado
        .pastas
        .iter()
        .position(|p| matches!(p.tipo, Tipo::Album { .. }))
    {
        Some(pos) => {
            estado.pastas[pos] = pasta;
            if estado.pasta_reproducao == Some(pos) {
                // Mesma aba, faixas novas: a sacola era do álbum anterior
                estado.sacola_shuffle.clear();
                estado.sorteio.clear();
            }
            pos
        }
        None => {
            estado.pastas.push(pasta);
            estado.pastas.len() - 1
        }
    };
    estado.aba_visivel = pos;
    // A busca da aba anterior esconderia faixas do álbum
    estado.filtro.clear();
    ui.set_texto_busca(SharedString::new());
    atualizar_abas(estado, ui);
    atualizar_lista(estado, ui);
    tocar_faixa(estado, ui, pos, inicio);
}

/// Arquivos e pastas abertos de fora ("Abrir com", duplo clique, outra
/// execução): pasta vira aba; um arquivo toca na aba que já o contém ou numa
/// aba temporária com a pasta dele; vários arquivos, numa aba só com eles.
pub(crate) fn abrir_externos(estado: &mut EstadoAudio, ui: &MainWindow, caminhos: Vec<PathBuf>) {
    let (pastas, arquivos): (Vec<PathBuf>, Vec<PathBuf>) =
        caminhos.into_iter().partition(|p| p.is_dir());
    for pasta in pastas {
        abrir_pasta(estado, ui, pasta);
    }
    let [primeiro, ..] = arquivos.as_slice() else {
        return;
    };
    if arquivos.len() == 1 && tocar_onde_esta(estado, ui, primeiro) {
        return;
    }
    let (chaves, nome, origem) = match primeiro.parent() {
        Some(pai) if arquivos.len() == 1 => {
            let chaves = irmaos_de(primeiro, pai);
            let nome = pai.file_name().map_or_else(
                || pai.to_string_lossy().into_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
            (chaves, nome, chave_caminho(pai))
        }
        _ => {
            let chaves: Vec<String> = arquivos.iter().map(|p| chave_caminho(p)).collect();
            let lang = translations::get_translations(&estado.idioma);
            let nome = lang.get("tab_opened").copied().unwrap_or("Opened");
            (chaves, nome.to_string(), String::new())
        }
    };
    let tracks = faixas_por_chave(&estado.pastas, &chaves, &estado.metadados, &estado.remotas);
    let alvo = chave_caminho(primeiro);
    let inicio = tracks.iter().position(|t| t.path == alvo).unwrap_or(0);
    if tracks.is_empty() {
        return;
    }
    let lang = translations::get_translations(&estado.idioma);
    let titulo = tracks[inicio].titulo.clone();
    abrir_aba_temporaria(estado, ui, origem, nome, tracks, inicio);
    avisar(
        ui,
        &format!(
            "{} {titulo}",
            lang.get("toast_playing").copied().unwrap_or("")
        ),
    );
}

/// As faixas da pasta de `arquivo`, em ordem, com ele sempre no meio: aberto
/// de propósito, até o vídeo de fundo da pasta toca.
fn irmaos_de(arquivo: &Path, pai: &Path) -> Vec<String> {
    let mut irmaos = Vec::new();
    coletar_arquivos_audio(pai, pai, false, &mut irmaos);
    let mut chaves: Vec<String> = irmaos.iter().map(|t| chave_faixa(pai, &t.path)).collect();
    let alvo = chave_caminho(arquivo);
    if track::e_arquivo_audio(arquivo) && !chaves.contains(&alvo) {
        chaves.push(alvo);
    }
    chaves.sort();
    chaves
}

/// Toca `arquivo` numa aba de pasta que já o tem. `false` se nenhuma tem.
fn tocar_onde_esta(estado: &mut EstadoAudio, ui: &MainWindow, arquivo: &Path) -> bool {
    let alvo = chave_caminho(arquivo);
    let candidatas: Vec<usize> = (0..estado.pastas.len())
        .filter(|&i| {
            let p = &estado.pastas[i];
            p.tipo == Tipo::Pasta
                && arquivo.starts_with(&p.caminho)
                && (estado.escanear_subpastas || arquivo.parent() == Some(p.caminho.as_path()))
        })
        .collect();
    for idx in candidatas {
        garantir_pasta_carregada(estado, idx);
        let Some(i) = (0..estado.pastas[idx].tracks.len())
            .find(|&i| estado.pastas[idx].chave_faixa(i).as_deref() == Some(alvo.as_str()))
        else {
            continue;
        };
        estado.aba_visivel = idx;
        estado.filtro.clear();
        ui.set_texto_busca(SharedString::new());
        atualizar_abas(estado, ui);
        atualizar_lista(estado, ui);
        tocar_faixa(estado, ui, idx, i);
        return true;
    }
    false
}

/// Reescaneia todas as pastas (a opção de subpastas é global) e reposiciona a
/// faixa atual pelo caminho, já que os índices podem ter mudado.
pub(crate) fn reescaneiar_pastas(estado: &mut EstadoAudio, ui: &MainWindow) {
    let recursivo = estado.escanear_subpastas;
    for pasta in &mut estado.pastas {
        // Pastas ainda não carregadas serão escaneadas com a nova opção quando
        // forem abertas; carregá-las agora só gastaria memória à toa.
        if !pasta.carregada || pasta.tipo != Tipo::Pasta {
            continue;
        }
        pasta.tracks = escanear(&pasta.caminho, recursivo, &estado.metadados);
    }

    // Índices podem ter mudado com o reescaneio; a sacola do shuffle
    // inteligente não serve mais.
    estado.sacola_shuffle.clear();
    estado.sorteio.clear();

    if !reposicionar_atual(estado) {
        // A faixa atual já não está na pasta
        estado.pasta_reproducao = None;
        estado.indice_atual = None;
        estado.arquivo_atual = None;
        stop_music(estado, ui);
    }

    atualizar_abas(estado, ui);
    atualizar_lista(estado, ui);
    atualizar_imersivo(estado, ui);
}

/// Mais uma reprodução da faixa atual. A lista "Mais tocadas" é remontada
/// quando estiver à vista.
pub(crate) fn contar_reproducao(estado: &mut EstadoAudio, ui: &MainWindow) {
    estado.contada = true;
    let Some(chave) = estado
        .pasta_reproducao
        .and_then(|p| estado.pastas.get(p))
        .zip(estado.arquivo_atual.as_deref())
        .map(|(p, nome)| chave_faixa(&p.caminho, nome))
    else {
        return;
    };
    estado.biblioteca.contar(&chave);
    estado.biblioteca.salvar();
    renovar_especial(estado, ui, POS_MAIS_TOCADAS);
    scrobble_ouvida(estado);
}

/// Marca ou desmarca uma faixa como favorita e atualiza o que mostra isso.
pub(crate) fn alternar_favorita(estado: &mut EstadoAudio, ui: &MainWindow, chave: &str) {
    let favorita = estado.biblioteca.alternar_favorita(chave);
    estado.biblioteca.salvar();
    let lang = translations::get_translations(&estado.idioma);
    let aviso = if favorita {
        "toast_fav_on"
    } else {
        "toast_fav_off"
    };
    avisar(ui, lang.get(aviso).copied().unwrap_or(""));
    renovar_especial(estado, ui, POS_FAVORITAS);
    // A estrela das linhas (a lista especial já remontou a sua)
    if estado.aba_visivel != POS_FAVORITAS {
        atualizar_lista(estado, ui);
    }
    atualizar_favorita_atual(estado, ui);
    atualizar_fila(estado);
}

/// Estrela da faixa que toca (modo imersivo e atalho F).
pub(crate) fn atualizar_favorita_atual(estado: &EstadoAudio, ui: &MainWindow) {
    let favorita = chave_atual(estado).is_some_and(|k| estado.biblioteca.e_favorita(&k));
    ui.set_favorita_atual(favorita);
}

pub(crate) fn chave_atual(estado: &EstadoAudio) -> Option<String> {
    let pasta = estado.pastas.get(estado.pasta_reproducao?)?;
    Some(chave_faixa(
        &pasta.caminho,
        estado.arquivo_atual.as_deref()?,
    ))
}

/// Liga os callbacks da UI desta área.
pub(crate) fn ligar(ui: &MainWindow, estado: &Rc<RefCell<EstadoAudio>>) {
    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_abrir_externos(move |linhas| {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            // Vindo de outra execução, a janela pode estar minimizada
            ui.window().set_minimized(false);
            let caminhos = linhas.lines().map(PathBuf::from).collect();
            abrir_externos(&mut estado.borrow_mut(), &ui, caminhos);
        });
    }
    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_abrir_pasta(move || {
            if let Some(caminho) = rfd::FileDialog::new().pick_folder()
                && let Some(ui) = ui_fraca.upgrade()
            {
                let mut e = estado.borrow_mut();
                // Pasta nova: limpa a busca
                e.filtro.clear();
                ui.set_texto_busca("".into());
                abrir_pasta(&mut e, &ui, caminho);
                salvar_configuracao(&e);
            }
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_aba_selecionada(move |indice| {
            if let Some(ui) = ui_fraca.upgrade() {
                let mut e = estado.borrow_mut();
                let idx = indice as usize;
                if idx >= e.pastas.len() {
                    return;
                }
                // Navegar não é reproduzir: só muda o que a lista exibe
                e.aba_visivel = idx;
                e.abas_servidor.revisitar();
                // Carrega as faixas na primeira visita a esta aba
                garantir_pasta_carregada(&mut e, idx);
                atualizar_abas(&e, &ui);
                atualizar_lista(&mut e, &ui);
            }
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_fechar_aba(move |indice| {
            if let Some(ui) = ui_fraca.upgrade() {
                let mut e = estado.borrow_mut();
                fechar_pasta(&mut e, &ui, indice as usize);
                salvar_configuracao(&e);
            }
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_alternar_escanear_subpastas(move |ligado| {
            if let Some(ui) = ui_fraca.upgrade() {
                let mut e = estado.borrow_mut();
                e.escanear_subpastas = ligado;
                salvar_configuracao(&e);
                reescaneiar_pastas(&mut e, &ui);
            }
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_musica_selecionada(move |indice| {
            if let Some(ui) = ui_fraca.upgrade() {
                let mut e = estado.borrow_mut();
                // `indice` é a posição na lista filtrada da aba visível;
                // converte para o índice real e toca a partir dessa pasta.
                let track_idx = match e.indices_visiveis.get(indice as usize) {
                    Some(&i) => i,
                    None => return,
                };
                let pasta_idx = e.aba_visivel;
                tocar_faixa(&mut e, &ui, pasta_idx, track_idx);
            }
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_busca_mudou(move |texto| {
            if let Some(ui) = ui_fraca.upgrade() {
                let mut e = estado.borrow_mut();
                e.filtro = texto.to_string();
                atualizar_lista(&mut e, &ui);
            }
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_ordem_escolhida(move |indice| {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            let aba = e.aba_visivel;
            let Some(pasta) = e.pastas.get_mut(aba) else {
                return;
            };
            pasta.ordem = Ordem::de_indice(indice.max(0) as usize);
            // A ordem nova é a da navegação: a fila em ordem muda, a do
            // shuffle não (sorteio não depende de ordem)
            atualizar_lista(&mut e, &ui);
            salvar_configuracao(&e);
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_midia_escolhida(move |indice| {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            let aba = e.aba_visivel;
            let Some(pasta) = e.pastas.get_mut(aba) else {
                return;
            };
            pasta.midia = Midia::de_indice(indice.max(0) as usize);
            // Muda o que a navegação percorre: o que o shuffle já sorteou
            // pode ter ficado de fora
            if e.pasta_reproducao == Some(aba) {
                e.sacola_shuffle.clear();
                e.sorteio.clear();
            }
            desengatilhar(&mut e, &ui);
            atualizar_lista(&mut e, &ui);
            salvar_configuracao(&e);
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_favorita_alternada(move |posicao| {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            let Some(chave) = e
                .indices_visiveis
                .get(posicao.max(0) as usize)
                .and_then(|&i| e.pastas.get(e.aba_visivel)?.chave_faixa(i))
            else {
                return;
            };
            alternar_favorita(&mut e, &ui, &chave);
        });
    }

    {
        let estado = estado.clone();
        let ui_fraca = ui.as_weak();
        ui.on_alternar_favorita_atual(move || {
            let Some(ui) = ui_fraca.upgrade() else {
                return;
            };
            let mut e = estado.borrow_mut();
            if let Some(chave) = chave_atual(&e) {
                alternar_favorita(&mut e, &ui, &chave);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn do_servidor(id: &str, titulo: &str) -> subsonic::Faixa {
        subsonic::Faixa {
            id: id.into(),
            titulo: titulo.into(),
            artista: Some("Banda".into()),
            album: None,
            numero: 0,
            duracao: 200,
            adicionado: 0,
            ganho: None,
            tamanho: 0,
            sufixo: String::new(),
            capa: None,
        }
    }

    #[test]
    fn video_de_fundo_aberto_de_proposito_entra_na_lista() {
        let pasta =
            std::env::temp_dir().join(format!("furinar-teste-abrir-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        for nome in ["a.mp3", "background.mp4", "c.mp3"] {
            fs::write(pasta.join(nome), b"x").unwrap();
        }
        let nomes = |aberto: &str| -> Vec<String> {
            irmaos_de(&pasta.join(aberto), &pasta)
                .iter()
                .map(|k| k.rsplit('/').next().unwrap().to_string())
                .collect()
        };
        let (musica, fundo) = (nomes("a.mp3"), nomes("background.mp4"));
        fs::remove_dir_all(&pasta).unwrap();
        assert_eq!(musica, ["a.mp3", "c.mp3"]);
        assert_eq!(fundo, ["a.mp3", "background.mp4", "c.mp3"]);
    }

    /// Favoritas, mais tocadas e `.m3u8` misturam arquivos e faixas do
    /// servidor; o que não existe mais em nenhum dos dois fica de fora.
    #[test]
    fn listas_misturam_arquivos_e_faixas_do_servidor() {
        let mut e = EstadoAudio::default();
        e.remotas.abrir("c", "p1", "Treino");
        e.remotas.atualizar(
            "c",
            subsonic::Playlist {
                id: "p1".into(),
                nome: "Treino".into(),
                faixas: vec![do_servidor("a", "A"), do_servidor("b", "B")],
            },
        );
        e.metadados.corrigir(
            "subsonic://c/b",
            metadados::Correcao {
                titulo: "Corrigida".into(),
                ..Default::default()
            },
        );
        let arquivo = chave_caminho(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.mp3"),
        );
        let chaves = [
            "subsonic://c/b".to_string(),
            arquivo.clone(),
            "subsonic://c/sumiu".to_string(),
            "/nao/existe.mp3".to_string(),
            "subsonic://c/a".to_string(),
        ];
        let tracks = faixas_por_chave(&[], &chaves, &e.metadados, &e.remotas);
        let vistas: Vec<&str> = tracks.iter().map(|t| t.path.as_str()).collect();
        assert_eq!(
            vistas,
            ["subsonic://c/b", arquivo.as_str(), "subsonic://c/a"]
        );
        // A correção feita no Furinar vale também para ela
        assert_eq!(tracks[0].titulo, "Corrigida");
        assert_eq!(tracks[2].titulo, "A");

        // A aba da playlist, na ordem do servidor
        let aba = PastaMusical::remota(e.remotas.aberta("c", "p1").unwrap());
        assert_eq!(aba.nome, "Treino");
        assert_eq!(aba.chave(), "subsonic://c/playlist/p1");
        e.pastas.push(aba);
        garantir_pasta_carregada(&mut e, 0);
        assert_eq!(e.pastas[0].tracks.len(), 2);
        assert_eq!(e.pastas[0].chave_faixa(0).unwrap(), "subsonic://c/a");
    }

    /// As abas do servidor ficam depois das pastas e antes da do álbum.
    #[test]
    fn lugar_das_abas_do_servidor() {
        let aberta = |id: &str| remotas::Aberta {
            codigo: "c".into(),
            id: id.into(),
            nome: id.into(),
            faixas: Vec::new(),
        };
        let mut e = EstadoAudio::default();
        e.pastas
            .push(PastaMusical::especial(Tipo::Favoritas, Ordem::Padrao));
        e.pastas
            .push(PastaMusical::especial(Tipo::MaisTocadas, Ordem::Padrao));
        e.pastas.push(PastaMusical::pasta(PathBuf::from("/m")));
        assert_eq!(abas_do_servidor(&e), 3..3);
        let album = Tipo::Album {
            origem: String::new(),
        };
        e.pastas.push(PastaMusical::especial(album, Ordem::Padrao));
        assert_eq!(abas_do_servidor(&e), 3..3);
        for id in ["x", "y"] {
            let pos = abas_do_servidor(&e).end;
            inserir_aba(&mut e, pos, PastaMusical::remota(&aberta(id)));
        }
        assert_eq!(abas_do_servidor(&e), 3..5);
        assert_eq!(e.pastas[4].nome, "y");
        assert!(matches!(e.pastas[5].tipo, Tipo::Album { .. }));
        assert_eq!(fim_playlists(&e), 2);
    }
}
