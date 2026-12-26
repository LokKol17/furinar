//! Fotos e vídeos do README: a interface de verdade, sem janela, seguindo um
//! roteiro (teste manual, `--ignored`). Como usar: `tools/demo/`.
//!
//! O tempo é simulado: cada quadro avança 1/30 s no relógio do Slint e
//! consome 1/30 s de áudio, então o vídeo sai liso por mais devagar que a
//! máquina desenhe. Só o fundo animado segue o relógio de verdade; por isso
//! ele é preparado em câmera lenta, na mesma `lentidao` do roteiro.

use crate::*;
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{
    EventLoopProxy, Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
};
use std::cell::Cell;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

const QUADROS_POR_SEGUNDO: u32 = 30;
const TAXA: u32 = 48_000;

thread_local! {
    static AGORA: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

type Tarefa = Box<dyn FnOnce() + Send>;

struct Plataforma(Rc<MinimalSoftwareWindow>, mpsc::Sender<Tarefa>);

/// O que as threads mandam para a thread da interface (a capa do mini
/// player); roda no começo do quadro seguinte.
struct Fila(mpsc::Sender<Tarefa>);

impl EventLoopProxy for Fila {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }

    fn invoke_from_event_loop(&self, tarefa: Tarefa) -> Result<(), slint::EventLoopError> {
        self.0
            .send(tarefa)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}

impl Platform for Plataforma {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }

    fn duration_since_start(&self) -> Duration {
        AGORA.get()
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Fila(self.1.clone())))
    }
}

/// Quem "ouve" a música. Numa thread à parte porque o seek do rodio espera
/// o áudio andar: na mesma thread da interface, travaria.
struct Ouvinte {
    pedir: mpsc::Sender<u32>,
    pronto: mpsc::Receiver<()>,
    /// Fora dos quadros o áudio anda um fio, o bastante para um seek
    solto: Arc<AtomicBool>,
}

impl Ouvinte {
    fn novo(mut fonte: rodio::mixer::MixerSource) -> Self {
        let (pedir, pedidos) = mpsc::channel::<u32>();
        let (avisar, pronto) = mpsc::channel();
        let solto = Arc::new(AtomicBool::new(false));
        let livre = solto.clone();
        std::thread::spawn(move || {
            loop {
                let amostras = match pedidos.recv_timeout(Duration::from_millis(2)) {
                    Ok(n) => n,
                    Err(mpsc::RecvTimeoutError::Timeout) if livre.load(Ordering::Relaxed) => {
                        fonte.by_ref().take(96).for_each(drop);
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                };
                for _ in 0..amostras {
                    fonte.next();
                }
                let _ = avisar.send(());
            }
        });
        Self {
            pedir,
            pronto,
            solto,
        }
    }

    fn quadro(&self) {
        self.solto.store(false, Ordering::Relaxed);
        self.pedir.send(TAXA * 2 / QUADROS_POR_SEGUNDO).unwrap();
        self.pronto.recv().unwrap();
    }

    fn soltar(&self) {
        self.solto.store(true, Ordering::Relaxed);
    }
}

struct Gravador {
    janela: Rc<MinimalSoftwareWindow>,
    ui: MainWindow,
    estado: Rc<RefCell<EstadoAudio>>,
    audio: Ouvinte,
    tarefas: mpsc::Receiver<Tarefa>,
    pixels: Vec<PremultipliedRgbaColor>,
    largura: u32,
    altura: u32,
    escala: f32,
    ponteiro: (f32, f32),
    mostrar_ponteiro: bool,
    lentidao: f32,
    saida: PathBuf,
    video: Option<Child>,
}

impl Gravador {
    fn quadro(&mut self) {
        let inicio = std::time::Instant::now();
        AGORA.set(AGORA.get() + Duration::from_secs(1) / QUADROS_POR_SEGUNDO);
        self.audio.quadro();
        while let Ok(tarefa) = self.tarefas.try_recv() {
            tarefa();
        }
        slint::platform::update_timers_and_animations();
        // O mini player e a tela cheia pedem o tamanho deles; aqui manda o
        // roteiro
        let tamanho = slint::PhysicalSize::new(self.largura, self.altura);
        if self.janela.size() != tamanho {
            self.janela.set_size(tamanho);
        }
        self.janela.request_redraw();
        let (pixels, largura) = (&mut self.pixels, self.largura as usize);
        self.janela.draw_if_needed(|r| {
            r.render(pixels, largura);
        });
        if self.mostrar_ponteiro {
            self.desenhar_ponteiro();
        }
        let bytes = self.video.is_some().then(|| self.rgba());
        if let (Some(video), Some(bytes)) = (&mut self.video, bytes) {
            let entrada = video.stdin.as_mut().unwrap();
            entrada.write_all(&bytes).expect("ffmpeg parou");
        }
        let passo = Duration::from_secs_f32(self.lentidao / QUADROS_POR_SEGUNDO as f32);
        std::thread::sleep(passo.saturating_sub(inicio.elapsed()));
    }

    fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|p| [p.red, p.green, p.blue, p.alpha])
            .collect()
    }

    fn esperar(&mut self, segundos: f32) {
        for _ in 0..(segundos * QUADROS_POR_SEGUNDO as f32).round() as u32 {
            self.quadro();
        }
    }

    fn evento(&self, evento: WindowEvent) {
        self.audio.soltar();
        self.ui.window().dispatch_event(evento);
    }

    fn posicao(&self) -> slint::LogicalPosition {
        slint::LogicalPosition::new(self.ponteiro.0, self.ponteiro.1)
    }

    /// Leva o ponteiro até lá, acelerando e freando.
    fn mover(&mut self, x: f32, y: f32, segundos: f32) {
        let (x0, y0) = self.ponteiro;
        let passos = (segundos * QUADROS_POR_SEGUNDO as f32).round().max(1.0) as u32;
        for i in 1..=passos {
            let t = i as f32 / passos as f32;
            let t = t * t * (3.0 - 2.0 * t);
            self.ponteiro = (x0 + (x - x0) * t, y0 + (y - y0) * t);
            self.evento(WindowEvent::PointerMoved {
                position: self.posicao(),
            });
            self.quadro();
        }
    }

    fn clicar(&mut self, button: PointerEventButton) {
        let position = self.posicao();
        self.evento(WindowEvent::PointerPressed { position, button });
        self.esperar(0.1);
        self.evento(WindowEvent::PointerReleased { position, button });
        self.quadro();
    }

    fn tecla(&mut self, text: SharedString) {
        self.evento(WindowEvent::KeyPressed { text: text.clone() });
        self.evento(WindowEvent::KeyReleased { text });
        self.quadro();
    }

    fn tamanho(&mut self, largura: f32, altura: f32, escala: f32) {
        self.escala = escala;
        self.largura = (largura * escala).round() as u32;
        self.altura = (altura * escala).round() as u32;
        self.evento(WindowEvent::ScaleFactorChanged {
            scale_factor: escala,
        });
        self.janela
            .set_size(slint::PhysicalSize::new(self.largura, self.altura));
        self.pixels = vec![Default::default(); (self.largura * self.altura) as usize];
        self.quadro();
    }

    /// Seta branca de contorno escuro (a captura não tem o ponteiro).
    fn desenhar_ponteiro(&mut self) {
        const SETA: [(f32, f32); 7] = [
            (0.0, 0.0),
            (0.0, 17.0),
            (4.0, 13.4),
            (6.7, 19.4),
            (9.3, 18.2),
            (6.7, 12.4),
            (12.2, 12.2),
        ];
        const AMOSTRAS: i32 = 4;
        // Distância até a borda e se está dentro
        let medir = |x: f32, y: f32| {
            let (mut dentro, mut perto) = (false, f32::MAX);
            for i in 0..SETA.len() {
                let (a, b) = (SETA[i], SETA[(i + 1) % SETA.len()]);
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    dentro = !dentro;
                }
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let t = ((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy);
                let t = t.clamp(0.0, 1.0);
                perto = perto.min((x - a.0 - t * dx).hypot(y - a.1 - t * dy));
            }
            (dentro, perto)
        };
        let escala = self.escala * 1.25;
        let (px, py) = (self.ponteiro.0 * self.escala, self.ponteiro.1 * self.escala);
        for y in (py - 3.0 * escala) as i32..(py + 22.0 * escala) as i32 {
            for x in (px - 3.0 * escala) as i32..(px + 15.0 * escala) as i32 {
                if x < 0 || y < 0 || x >= self.largura as i32 || y >= self.altura as i32 {
                    continue;
                }
                let (mut claro, mut escuro) = (0, 0);
                for k in 0..AMOSTRAS * AMOSTRAS {
                    let sub = |n: i32| (n as f32 + 0.5) / AMOSTRAS as f32;
                    let sx = (x as f32 + sub(k % AMOSTRAS) - px) / escala;
                    let sy = (y as f32 + sub(k / AMOSTRAS) - py) / escala;
                    match medir(sx, sy) {
                        (true, _) => claro += 1,
                        (false, d) if d < 1.2 => escuro += 1,
                        _ => {}
                    }
                }
                let total = (AMOSTRAS * AMOSTRAS) as u32;
                let resto = total - claro - escuro;
                let p = &mut self.pixels[(y as u32 * self.largura + x as u32) as usize];
                let misturar = |c: u8, sombra: u32| {
                    ((claro * 255 + escuro * sombra + resto * c as u32) / total) as u8
                };
                p.red = misturar(p.red, 11);
                p.green = misturar(p.green, 26);
                p.blue = misturar(p.blue, 43);
                p.alpha = misturar(p.alpha, 255);
            }
        }
    }

    fn foto(&mut self, nome: &str) {
        self.quadro();
        let caminho = self.saida.join(format!("{nome}.png"));
        image::RgbaImage::from_raw(self.largura, self.altura, self.rgba())
            .unwrap()
            .save(&caminho)
            .unwrap();
        println!("foto {}", caminho.display());
    }

    /// Começa um vídeo sem perdas; a conversão final é do `montar.sh`.
    fn gravar(&mut self, nome: &str) {
        let caminho = self.saida.join(format!("{nome}.mkv"));
        println!("vídeo {}", caminho.display());
        self.video = Some(
            Command::new("ffmpeg")
                .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"])
                .args(["-s", &format!("{}x{}", self.largura, self.altura)])
                .args(["-r", &QUADROS_POR_SEGUNDO.to_string(), "-i", "-"])
                .args(["-c:v", "ffv1"])
                .arg(caminho)
                .stdin(Stdio::piped())
                .spawn()
                .expect("ffmpeg"),
        );
    }

    fn parar(&mut self) {
        if let Some(mut filho) = self.video.take() {
            drop(filho.stdin.take());
            assert!(filho.wait().unwrap().success());
        }
    }

    fn executar(&mut self, linha: &str) {
        let (comando, resto) = linha.split_once(' ').unwrap_or((linha, ""));
        let resto = resto.trim();
        let n: Vec<f32> = resto
            .split_whitespace()
            .filter_map(|p| p.parse().ok())
            .collect();
        self.audio.soltar();
        match comando {
            "tamanho" => self.tamanho(n[0], n[1], n.get(2).copied().unwrap_or(1.0)),
            "lentidao" => self.lentidao = n[0],
            "ponteiro" => self.mostrar_ponteiro = resto == "sim",
            "em" => {
                self.ponteiro = (n[0], n[1]);
                self.evento(WindowEvent::PointerMoved {
                    position: self.posicao(),
                });
                self.quadro();
            }
            "mover" => self.mover(n[0], n[1], n.get(2).copied().unwrap_or(0.6)),
            "clique" => self.clicar(PointerEventButton::Left),
            "clique-direito" => self.clicar(PointerEventButton::Right),
            "rolar" => {
                self.evento(WindowEvent::PointerScrolled {
                    position: self.posicao(),
                    delta_x: 0.0,
                    delta_y: n[0],
                });
                self.quadro();
            }
            "tecla" => self.tecla(match resto {
                "F11" => Key::F11.into(),
                "Esc" => Key::Escape.into(),
                "Enter" => Key::Return.into(),
                "Espaco" => Key::Space.into(),
                outra => outra.into(),
            }),
            "digitar" => {
                for c in resto.chars() {
                    self.tecla(c.to_string().into());
                    self.esperar(0.09);
                }
            }
            "aba" => self.ui.invoke_aba_selecionada(n[0] as i32),
            "tocar" => self.ui.invoke_musica_selecionada(n[0] as i32),
            // Posição na faixa, de 0 a 1
            "ir" => self.ui.invoke_progresso_mudou(n[0]),
            "tema" => {
                self.ui.set_tema_escuro(resto == "escuro");
                self.ui.invoke_trocar_tema(resto == "escuro");
            }
            "configuracoes" => self.ui.set_config_aberta(resto == "abrir"),
            "servidor" => self.ui.global::<ServidorUi>().invoke_escolher(),
            "espera" => self.esperar(n[0]),
            "foto" => self.foto(resto),
            "gravar" => self.gravar(resto),
            "parar" => self.parar(),
            _ => panic!("comando desconhecido: {linha}"),
        }
    }
}

/// Servidor de música de faz de conta: `playlists.json` e `<id>.json` são os
/// trechos da resposta, e o áudio da faixa é o arquivo `<id>` da pasta.
fn servidor_da_demo(pasta: PathBuf) -> servidor_falso::ServidorFalso {
    use servidor_falso::Resposta;
    servidor_falso::ServidorFalso::novo(move |r| {
        let id = r.campo("id").unwrap_or("playlists");
        if r.linha.contains("stream") {
            return Resposta::Http(
                200,
                vec!["Content-Type: audio/flac".into()],
                fs::read(pasta.join(id)).unwrap(),
            );
        }
        match fs::read_to_string(pasta.join(format!("{id}.json"))) {
            Ok(trecho) => Resposta::ok(&format!(",{}", trecho.trim())),
            Err(_) => Resposta::ok(""),
        }
    })
}

/// O app como o `main` monta, com a configuração da pasta da demo.
fn montar_app() -> (MainWindow, Rc<RefCell<EstadoAudio>>) {
    let config = AppConfig::carregar();
    let ui = MainWindow::new().unwrap();
    let mut e = EstadoAudio {
        idioma: config.idioma.clone(),
        volume_atual: config.volume,
        modo_loop: config.modo_loop,
        modo_shuffle: config.modo_shuffle,
        crossfade: config.crossfade,
        escanear_subpastas: config.escanear_subpastas,
        fundo_reativo: config.fundo_reativo,
        fundos_globais: config.fundos_tela_cheia.iter().map(PathBuf::from).collect(),
        tema_claro: config.tema_claro,
        biblioteca: Biblioteca::carregar(),
        metadados: metadados::Banco::carregar(),
        remotas: remotas::Remotas::carregar(),
        ..Default::default()
    };
    e.baixador.cache = cache_faixas::Cache::do_sistema();
    ui.set_volume(config.volume);
    ui.set_loop_modo(config.modo_loop as i32);
    ui.set_shuffle_modo(config.modo_shuffle as i32);
    ui.set_tema_escuro(!config.tema_claro);
    ui.set_escanear_subpastas(config.escanear_subpastas);
    ui.set_fundo_reativo(config.fundo_reativo);
    aplicar_idioma(&config.idioma, &ui);
    publicar_crossfade(&e, &ui);
    e.pastas
        .push(PastaMusical::especial(Tipo::Favoritas, Ordem::Padrao));
    e.pastas
        .push(PastaMusical::especial(Tipo::MaisTocadas, Ordem::Padrao));
    ponte_playlists::carregar_abas(&mut e);
    for pasta in &config.pastas {
        let mut aba = PastaMusical::pasta(pasta.into());
        if let Some(&ordem) = config.ordens.get(pasta) {
            aba.ordem = Ordem::de_indice(ordem as usize);
        }
        e.pastas.push(aba);
    }
    let primeira = listas::fim_playlists(&e);
    if let Some(pasta) = std::env::var_os("FURINAR_DEMO_SERVIDOR") {
        e.servidor.salvo = Some(config::ServidorSalvo {
            codigo: "demo".into(),
            endereco: servidor_da_demo(pasta.into()).endereco,
            usuario: "furina".into(),
            no_cofre: false,
        });
        e.servidor.credencial = Some(subsonic::Credencial::da_senha("demo"));
    }
    abas_servidor::carregar_abas(&mut e);
    e.aba_visivel = primeira;
    garantir_pasta_carregada(&mut e, primeira);
    servidor::publicar(&e, &ui);
    atualizar_abas(&e, &ui);
    atualizar_lista(&mut e, &ui);
    let estado = Rc::new(RefCell::new(e));
    listas::ligar(&ui, &estado);
    reproducao::ligar(&ui, &estado);
    ponte_imersivo::ligar(&ui, &estado);
    web_ui::ligar(&ui, &estado);
    plataforma::ligar(&ui, &estado);
    ponte_playlists::ligar(&ui, &estado);
    servidor::ligar(&ui, &estado);
    abas_servidor::ligar(&ui, &estado);
    baixador::ligar(&ui, &estado);
    (ui, estado)
}

/// `FURINAR_DEMO_ROTEIRO=<arquivo> FURINAR_DEMO_SAIDA=<pasta>`, com a
/// configuração e o cache numa pasta à parte.
#[test]
#[ignore = "grava as imagens do README"]
fn gravar_roteiro() {
    for variavel in ["XDG_CONFIG_HOME", "XDG_CACHE_HOME"] {
        assert!(
            std::env::var(variavel).is_ok_and(|p| p.contains("furinar-demo")),
            "rode pelo tools/demo/gravar.sh: a configuração de verdade fica fora disto"
        );
    }
    let roteiro = fs::read_to_string(std::env::var("FURINAR_DEMO_ROTEIRO").unwrap()).unwrap();
    let janela = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (enviar, tarefas) = mpsc::channel();
    slint::platform::set_platform(Box::new(Plataforma(janela.clone(), enviar))).unwrap();
    let (ui, estado) = montar_app();
    let (mixer, audio) = rodio::mixer::mixer(
        std::num::NonZero::new(2).unwrap(),
        std::num::NonZero::new(TAXA).unwrap(),
    );
    estado.borrow_mut().saida_falsa = Some(mixer);

    let timer = Timer::default();
    {
        let (estado, ui) = (estado.clone(), ui.as_weak());
        timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
            let ui = ui.unwrap();
            let mut e = estado.borrow_mut();
            atualizar_progresso(&mut e, &ui);
            processar_web(&mut e, &ui);
            abas_servidor::processar(&mut e, &ui);
            baixador::processar(&mut e, &ui);
            atualizar_mini(&e, &ui);
            if e.imersivo.is_some() {
                atualizar_relogio(&ui);
                atualizar_previa(&mut e, &ui);
            }
        });
    }
    ui.show().unwrap();
    let mut g = Gravador {
        janela,
        ui,
        estado,
        audio: Ouvinte::novo(audio),
        tarefas,
        pixels: vec![],
        largura: 0,
        altura: 0,
        escala: 1.0,
        ponteiro: (-50.0, -50.0),
        mostrar_ponteiro: false,
        lentidao: 0.0,
        saida: std::env::var_os("FURINAR_DEMO_SAIDA").unwrap().into(),
        video: None,
    };
    g.evento(WindowEvent::WindowActiveChanged(true));
    g.tamanho(660.0, 734.0, 1.0);
    for linha in roteiro.lines().map(str::trim) {
        if !linha.is_empty() && !linha.starts_with('#') {
            g.executar(linha);
        }
    }
    g.parar();
    // O estado sai antes da janela, como no app
    stop_music(&mut g.estado.borrow_mut(), &g.ui);
}
