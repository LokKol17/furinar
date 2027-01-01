/* ============================================================
   FURINAR — Script do site
   O texto em inglês mora no index.html; aqui fica só o português.
   ============================================================ */

(function () {
  'use strict';

  const pt = {
    'nav.news': 'Novidades',
    'nav.features': 'Recursos',
    'nav.download': 'Download',
    'nav.cta': 'Baixar',
    'nav.instalar': 'Instalar',
    'nav.computador': 'Windows e Linux',

    'hero.title': 'Sua música.<br><em>Nada além.</em>',
    'hero.subtitle': 'Um player de música nativo para Windows, Linux e Android. Abre rápido e não atrapalha.',
    'hero.download_win': 'Baixar para Windows',
    'hero.download_linux': 'Baixar para Linux',
    'hero.download_android': 'Baixar para Android',
    'hero.download_outros': 'Para Windows e Linux',
    'hero.tambem_android': 'Também tem para Android',
    'hero.legenda': 'O modo tela cheia, gravado do próprio app. As músicas foram inventadas para a demo.',
    'hero.ram': '<strong>12–20 MB</strong> de RAM tocando',

    'news.versao': 'Novo na 1.13',
    'news.title': 'Seu servidor de música, numa aba',
    'news.p1': 'Conecte o Navidrome, o Gonic ou qualquer servidor com a API Subsonic e abra as playlists dele ao lado das suas pastas. As faixas tocam no formato original, e o que você já ouviu fica guardado em disco, então toca até sem rede.',
    'news.p2': 'Sua senha nunca é salva: o Furinar guarda só um token de acesso, no cofre de senhas do sistema.',
    'news.p3': 'Arquivos <strong>.opus</strong> agora também tocam, sem precisar do FFmpeg.',
    'news.more': 'Ver tudo o que mudou',

    'f1.title': 'Aperte F11 e só escute',
    'f1.p': 'A capa define a cor de destaque, suas imagens ou vídeos viram o fundo e o espectro acompanha a música. A grade de álbuns e a fila ficam num painel, a uma tecla de distância. Ao sair, a memória usada é liberada.',
    'f2.title': 'Cada pasta é uma aba',
    'f2.p': 'Abra quantas pastas quiser e troque entre elas sem parar a música. Favoritas e Mais tocadas juntam faixas de todas, a busca filtra enquanto você digita, e cada aba lembra a própria ordem.',
    'f2.p2': 'As playlists são arquivos .m3u8, que outros players também abrem.',
    'f3.title': 'Letras que acompanham',
    'f3.p': 'O Furinar lê arquivos .lrc e as letras de dentro das faixas, e pode buscar as que faltam no LRCLIB. Na tela cheia, a linha enche no ritmo do canto, palavra por palavra quando o arquivo traz esses tempos.',
    'f4.title': 'Pequeno quando você está ocupado',
    'f4.p': 'Aperte <kbd>M</kbd> e a janela vira uma barrinha que fica por cima de tudo. As teclas de mídia do teclado também funcionam, assim como os botões da barra de tarefas do Windows e os controles de mídia do Linux.',

    'also.title': 'Ele também faz isto',
    'also.t1': 'Reprodução caprichada',
    'also.d1': 'Sem silêncio entre faixas, crossfade opcional, ReplayGain e um aleatório que toca tudo uma vez antes de repetir.',
    'also.t2': 'Conserto de tags',
    'also.d2': 'Encontra título, artista e capa certos no MusicBrainz, até pelo som. Seus arquivos só mudam se você pedir.',
    'also.t3': 'Discord e scrobble',
    'also.d3': 'Mostra o que você está ouvindo e registra no ListenBrainz ou no Last.fm.',
    'also.t4': 'Temporizador de sono',
    'also.d4': 'Baixa o volume aos poucos e pausa. Na próxima vez, o Furinar abre onde você parou.',
    'also.t5': 'Muitos formatos',
    'also.d5': 'MP3, FLAC, WAV, OGG, Opus, M4A e MP4. Com o FFmpeg, também MKV, WebM e AVI.',
    'also.t6': 'Atualização pelo app',
    'also.d6': 'Avisa quando sai uma versão nova e confere o download antes de instalar.',

    'light.title': 'Sem engine de navegador.<br>Sem peso desnecessário.',
    'light.body': 'Muitos players carregam um navegador inteiro para desenhar a interface. O Furinar é um único binário nativo, feito com <strong>Rust e Slint</strong>. Tocando, usa cerca de 12 MB de RAM no Windows e 20 MB no Linux.',
    'light.card_browser': 'Aba do navegador',
    'light.card_note': 'Uso aproximado de RAM',

    'download.title': 'Pronto para ouvir?',
    'download.sub': 'Gratuito e de código aberto. Sem conta e sem precisar de administrador.',
    'download.win_note': 'Instalador, 64 bits',
    'download.win_portable': 'Ou o .exe portátil',
    'download.linux_note': 'Pacote com script de instalação, 64 bits',
    'download.btn_win': 'Baixar instalador',
    'download.btn_linux': 'Baixar .tar.gz',
    'download.android_note': 'Android 8.0 ou mais novo, 3 MB',
    'download.android_ver': 'Ver o que ele faz',
    'download.btn_android': 'Baixar APK',
    'download.android_passos': 'Como instalar no Android',
    'download.other': 'Outras formas de instalar no Linux',
    'install.universal': 'Qualquer distribuição',
    'install.note': 'Os pacotes nativos são feitos a partir do código-fonte. Você precisa do Rust e das <a href="https://github.com/LokKol17/furinar/blob/master/README.pt-BR.md">dependências de compilação</a>; comece clonando o repositório:',
    'install.clone': 'Baixar o código-fonte',
    'install.deb': 'Debian e Ubuntu',
    'install.arch': 'Arch e Manjaro',
    'copy.btn': 'Copiar',

    'links.releases': 'Todas as versões',
    'links.github': 'Repositório no GitHub',
    'links.docs': 'Documentação',
    'links.license': 'Licença',
    'footer.tagline': 'Um player de áudio leve, rápido e bonito.',
    'footer.back_to_top': 'Voltar ao topo',
    'footer.feito': 'Mantido por',
    'footer.copy': 'BSD-3-Clause · Código aberto · Projeto de fã inspirado em Furina, de <em>Genshin Impact</em> (HoYoverse) · Sem afiliação oficial',

    'and.title': 'No celular também',
    'and.p1': 'Um toque embaralha a biblioteca inteira, e o app pega as cores da capa que está tocando.',
    'and.p2': 'Ele toca as músicas do celular e as do seu servidor Navidrome, com letras que enchem no ritmo do canto.',
    'and.p3': 'Gratuito, com uns 3 MB, sem anúncios e sem conta.',
    'and.ver': 'Conhecer o Furinar para Android',
    'and.passo1': 'No celular, baixe o <code>furinar-android.apk</code>.',
    'and.passo2': 'Abra o arquivo. O Android pede para você permitir que o navegador instale apps, o que é normal para apps de fora da Play Store.',
    'and.passo3': 'Abra o Furinar e permita o acesso às músicas. Pronto.',
    'and.hero': 'Sua música.<br><em>No seu celular.</em>',
    'and.sub': 'Abra, embaralhe e guarde o celular. O Furinar toca os seus arquivos e o seu servidor Navidrome, nas cores da capa.',
    'and.codigo': 'Ver o código',
    'and.nota': 'Gratuito e de código aberto. Android 8.0 ou mais novo, 3 MB. Ainda é uma prévia, a caminho da 1.0.',
    'and.s.t': 'Um botão para tudo',
    'and.s.p': 'Embaralhe a biblioteca inteira, ou só um gênero, uma década ou as favoritas. Os artistas se alternam, e o que você ouviu há pouco fica para depois. Tocou sem querer? Desfazer traz a fila de volta.',
    'and.m.t': 'A música, desenhada como maré',
    'and.m.p': 'A barra de progresso é a própria música. As ondas sobem e descem com o volume dela, e você vê o verso calmo e o refrão antes de chegarem.',
    'and.l.t': 'Letras que cantam junto',
    'and.l.p': 'Linha por linha, ou palavra por palavra quando o arquivo traz os tempos. Toque numa linha para ir até ela. As que faltam são buscadas no LRCLIB.',
    'and.serv.t': 'Celular e servidor, uma biblioteca só',
    'and.serv.p1': 'Conecte o Navidrome ou qualquer servidor com a API Subsonic. Uma música que está nos dois lugares aparece uma vez só, e toca do celular. Baixe músicas, álbuns e playlists para ouvir sem internet.',
    'and.serv.p2': 'O servidor manda o arquivo original, nunca uma cópia convertida. Sua senha nunca é guardada, só um código de acesso cifrado.',
    'and.t1': 'Toca tudo em sequência',
    'and.d1': 'Sem silêncio entre as músicas, com transição opcional e o mesmo volume para todas.',
    'and.t2': 'Equalizador e velocidade',
    'and.d2': 'Dez faixas com ajustes prontos, e velocidade de 0,5× a 2×.',
    'and.t3': 'Clipes',
    'and.d3': 'MP4, MKV, WebM e AVI das pastas que você escolher, com a letra por cima.',
    'and.t4': 'No carro e na tela inicial',
    'and.d4': 'Android Auto, widget, tela de bloqueio e botões do fone.',
    'and.t5': 'Gêneros e décadas',
    'and.d5': 'Cruze um com o outro: jazz dos anos 90, por exemplo. Dá para importar playlists .m3u8.',
    'and.t6': 'Seu histórico é seu',
    'and.d6': 'Last.fm e ListenBrainz, se você quiser. Playlists e contagens cabem num arquivo de cópia.',
    'and.priv.t': 'Sem anúncios, sem conta, sem rastreadores',
    'and.priv.p': 'Por conta própria, o Furinar usa a internet para duas coisas: as letras que faltam, enviando ao LRCLIB título, artista, álbum e duração, e uma olhada por dia se saiu versão nova. Dá para desligar as duas. <a class="link-no-texto" href="https://github.com/LokKol17/furinar-mobile/blob/master/README.pt-BR.md#o-que-vai-para-a-internet">Tudo o que ele envia, e para quem</a>.',
    'and.inst.t': 'Instale em um minuto',
    'and.inst.p': 'Para atualizar, instale a versão nova por cima da antiga: nada se perde. O Furinar avisa quando sai uma.',
    'and.qr': 'Está no computador? Aponte a câmera do celular para cá.',
    'and.rodape': 'Sua música, nas cores da capa.',

    'alt.celular': 'O Furinar num celular: uma playlist, três capas que mudam as cores do app e a letra enchendo no ritmo do canto',
    'alt.celular_inicio': 'Início: a música que está tocando, um botão que embaralha as 174 músicas e cartões de gêneros e décadas',
    'alt.celular_player': 'O player: a capa vira o próprio reflexo, e a barra de progresso é uma onda',
    'alt.celular_letra': 'Letra sincronizada, com a linha atual enchendo no ritmo do canto',
    'alt.celular_servidor': 'Uma lista em que ícones dizem o que está no servidor, o que foi baixado e o que está no celular',
    'alt.qr': 'Código QR desta página',
    'alt.imersivo': 'O Furinar em tela cheia: a letra enche palavra por palavra sobre um mar ao luar, e o painel da biblioteca abre à direita',
    'alt.servidor': 'Janela de playlists do servidor, com nome, número de faixas e duração de cada uma',
    'alt.albuns': 'Tela cheia com a grade de álbuns aberta: capas, artistas e número de faixas',
    'alt.biblioteca': 'Tela cheia com o painel da biblioteca aberto, listando as faixas com suas capas',
    'alt.letra': 'Tela cheia mostrando só a letra sobre o fundo',
    'alt.janela': 'A janela normal: escolher uma faixa, marcar como favorita, abrir a letra e trocar para o tema claro',
    'alt.letra_janela': 'Letra sincronizada na janela normal, com a linha atual em dourado',
    'alt.mini': 'Mini player: capa, nome da faixa e botões de reprodução numa barrinha',
  };

  // Rótulos que não aparecem no index.html
  const rotulos = {
    en: { copiado: 'Copied!', pausar: 'Pause the demo', tocar: 'Play the demo' },
    pt: { copiado: 'Copiado!', pausar: 'Pausar a demo', tocar: 'Tocar a demo' },
  };

  // ============================================================
  // IDIOMA
  // ============================================================
  let idioma = 'en';
  try {
    const salvo = localStorage.getItem('furinar_lang');
    if (salvo === 'en' || salvo === 'pt') idioma = salvo;
    else if ((navigator.language || '').toLowerCase().startsWith('pt')) idioma = 'pt';
  } catch (e) {}

  // Tudo o que muda com o idioma: [elemento, chave, como ler, como escrever]
  const textos = [];
  const juntar = (atributo, ler, escrever) =>
    document.querySelectorAll(`[${atributo}]`).forEach((el) =>
      textos.push({ el, chave: el.getAttribute(atributo), en: ler(el), escrever })
    );
  juntar('data-i18n', (el) => el.innerHTML, (el, t) => { el.innerHTML = t; });
  juntar('data-i18n-alt', (el) => el.alt, (el, t) => { el.alt = t; });
  juntar('data-i18n-rotulo', (el) => el.getAttribute('aria-label'), (el, t) => el.setAttribute('aria-label', t));

  const demos = [];

  function aplicarIdioma() {
    document.documentElement.lang = idioma === 'pt' ? 'pt-BR' : 'en';
    textos.forEach(({ el, chave, en, escrever }) => escrever(el, (idioma === 'pt' && pt[chave]) || en));

    // As fotos e os vídeos existem com a interface nos dois idiomas
    const pasta = idioma === 'pt' ? 'site/pt-br/' : 'site/en/';
    document.querySelectorAll('main img, .hero video, main video').forEach((el) => {
      ['src', 'poster'].forEach((atributo) => {
        const antes = el.getAttribute(atributo);
        const depois = antes && antes.replace(/^((?:\.\.\/)?)site\/(en|pt-br)\//, `$1${pasta}`);
        if (depois !== antes) el.setAttribute(atributo, depois);
      });
    });
    demos.forEach((atualizar) => atualizar());

    document.querySelectorAll('.lang-opt').forEach((el) => {
      el.classList.toggle('active', el.classList.contains(`lang-${idioma}`));
    });
  }

  document.querySelectorAll('#lang-btn, #mobile-lang-btn').forEach((botao) => {
    botao.addEventListener('click', () => {
      idioma = idioma === 'en' ? 'pt' : 'en';
      try { localStorage.setItem('furinar_lang', idioma); } catch (e) {}
      aplicarIdioma();
    });
  });

  // ============================================================
  // VÍDEOS: tocam só enquanto aparecem na tela, e dá para pausar
  // ============================================================
  const semMovimento = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  document.querySelectorAll('.midia').forEach((caixa) => {
    const video = caixa.querySelector('video');
    const botao = caixa.querySelector('.midia-botao');
    let querTocar = !semMovimento;
    let visivel = false;

    // Sem JavaScript ficam os controles do navegador
    video.removeAttribute('controls');
    botao.hidden = false;

    const atualizar = () => {
      if (querTocar && visivel) video.play().catch(() => {});
      else video.pause();
      botao.classList.toggle('parado', !querTocar);
      botao.setAttribute('aria-label', rotulos[idioma][querTocar ? 'pausar' : 'tocar']);
    };
    demos.push(atualizar);

    botao.addEventListener('click', () => {
      querTocar = !querTocar;
      atualizar();
    });

    new IntersectionObserver((entradas) => {
      visivel = entradas[entradas.length - 1].isIntersecting;
      atualizar();
    }, { threshold: 0.15 }).observe(video);
  });

  aplicarIdioma();

  // ============================================================
  // ANDROID: o botão baixa o APK da última versão. O endereço "latest" do
  // GitHub ignora as prévias; sem resposta, fica o link da página de versões.
  // ============================================================
  const noAndroid = document.documentElement.classList.contains('android');
  const passos = document.getElementById('android-install-details');
  if (noAndroid && passos) passos.open = true;

  if (noAndroid || !passos) {
    fetch('https://api.github.com/repos/LokKol17/furinar-mobile/releases?per_page=5')
      .then((r) => (r.ok ? r.json() : []))
      .then((versoes) => {
        const apk = versoes.flatMap((v) => v.assets).find((a) => a.name === 'furinar-android.apk');
        if (apk) document.querySelectorAll('[data-apk]').forEach((a) => { a.href = apk.browser_download_url; });
      })
      .catch(() => {});
  }

  // ============================================================
  // COPIAR COMANDOS
  // ============================================================
  document.querySelectorAll('.copy-btn').forEach((botao) => {
    const texto = botao.querySelector('.copy-text');
    botao.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(botao.dataset.copy);
      } catch (e) {
        return;
      }
      botao.classList.add('copied');
      texto.textContent = rotulos[idioma].copiado;
      setTimeout(() => {
        botao.classList.remove('copied');
        texto.textContent = idioma === 'pt' ? pt['copy.btn'] : 'Copy';
      }, 2000);
    });
  });

  // ============================================================
  // BARRA DO TOPO E MENU DO CELULAR
  // ============================================================
  const barra = document.querySelector('.navbar');
  const aoRolar = () => barra.classList.toggle('scrolled', window.scrollY > 16);
  window.addEventListener('scroll', aoRolar, { passive: true });
  aoRolar();

  const abrirMenu = document.querySelector('.nav-burger');
  const menu = document.getElementById('mobile-menu');
  const mostrarMenu = (aberto) => {
    menu.classList.toggle('open', aberto);
    abrirMenu.setAttribute('aria-expanded', String(aberto));
  };
  abrirMenu.addEventListener('click', () => mostrarMenu(!menu.classList.contains('open')));
  menu.querySelectorAll('a').forEach((link) => link.addEventListener('click', () => mostrarMenu(false)));
  document.addEventListener('click', (e) => {
    if (!barra.contains(e.target)) mostrarMenu(false);
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && menu.classList.contains('open')) {
      mostrarMenu(false);
      abrirMenu.focus();
    }
  });
})();
