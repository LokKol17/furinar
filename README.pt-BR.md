<div align="center">

<img src="ui/assets/furinar_icon.png" width="112" alt="" />

# Furinar

**Um player de áudio leve, rápido e bonito — inspirado na Hydro Archon.**

[![Release](https://img.shields.io/github/v/release/LokKol17/furinar?style=flat-square&color=3da9d6&label=vers%C3%A3o)](https://github.com/LokKol17/furinar/releases/latest)
![Plataformas](https://img.shields.io/badge/plataforma-Windows%20%7C%20Linux-3da9d6?style=flat-square)
![RAM](https://img.shields.io/badge/RAM-12–20%20MB%20tocando-0b1a2b?style=flat-square)
![Rust](https://img.shields.io/badge/Rust%20%2B%20Slint-c9a050?style=flat-square)
![Licença](https://img.shields.io/badge/licen%C3%A7a-BSD--3--Clause-lightgrey?style=flat-square)

**[⬇ Instalador para Windows](https://github.com/LokKol17/furinar/releases/latest/download/furinar-windows-x86_64-setup.exe)** &nbsp;·&nbsp; **[⬇ Linux](https://github.com/LokKol17/furinar/releases/latest/download/furinar-linux-x86_64.tar.gz)** &nbsp;·&nbsp; **[⬇ Android](https://github.com/LokKol17/furinar-mobile/blob/master/README.pt-BR.md)** &nbsp;·&nbsp; [Como instalar](#-instalação) &nbsp;·&nbsp; [Site](https://lokkol17.github.io/furinar/)

[English](README.md) | Português

<br>

<img src="docs/pt-br/demo-immersive.webp" width="100%" alt="Furinar em tela cheia: a letra se preenche palavra por palavra sobre um mar animado, o espectro acompanha a música e o painel da biblioteca abre à direita" />

</div>

## Pequeno de propósito

A maioria dos players de desktop carrega um navegador inteiro para tocar um MP3. O Furinar é um único binário nativo, escrito em Rust: abre em milissegundos e usa **cerca de 12 MB de RAM tocando no Windows e 20 MB no Linux**, menos que uma aba de navegador ociosa.

E não é por deixar coisas de fora. Gapless e crossfade, letra sincronizada, modo tela cheia com visualizador, playlists, o seu próprio servidor de música, busca de tags e scrobble estão todos aqui, e as partes pesadas só ocupam memória enquanto você usa.

O azul-marinho, o ciano e o dourado são uma homenagem à **Furina**, de *Genshin Impact*. O Furinar é um projeto de fã, sem vínculo com a HoYoverse.

## Destaques

<table>
<tr>
<td width="46%"><img src="docs/pt-br/demo-player.webp" alt="Escolhendo uma faixa, marcando como favorita, abrindo a letra e trocando para o tema claro" /></td>
<td>

### Uma janela, tudo à mão

Suas pastas, favoritas, mais tocadas e playlists são **abas**, e trocar de aba nunca interrompe a música.

- Busca que ignora acentos e maiúsculas
- Ordem por aba, e filtro de áudio ou vídeo
- **Sempre gapless**, com crossfade opcional e volume igualado (ReplayGain e R128)
- Temas claro e escuro, em português e inglês
- MP3, FLAC, Opus, OGG, M4A, WAV e até vídeos como faixas

</td>
</tr>
</table>

### Tela cheia, com a letra cantando junto

Aperte `F11`. A cor de destaque vem da capa, o fundo pode ser imagem, GIF ou vídeo, e a letra se preenche **linha por linha, ou palavra por palavra** quando o arquivo traz os tempos. Sem `.lrc`? O Furinar busca a letra no [LRCLIB](https://lrclib.net).

<table>
<tr>
<td width="50%"><img src="docs/pt-br/furinar_immersive_library.png" alt="Painel da biblioteca aberto sobre o player em tela cheia" /></td>
<td width="50%"><img src="docs/pt-br/immersive-albums.png" alt="Grade de álbuns no painel" /></td>
</tr>
<tr>
<td align="center">Painel da biblioteca (<code>L</code>), com busca e fila</td>
<td align="center">Grade de álbuns: clique em um para tocar</td>
</tr>
<tr>
<td><img src="docs/pt-br/furinar_immersive_lyrics-focus.png" alt="Só a letra sobre o fundo" /></td>
<td><img src="docs/pt-br/immersive-cover.png" alt="Uma faixa sem fundo personalizado, sobre a própria capa desfocada" /></td>
</tr>
<tr>
<td align="center">Só a letra (<code>H</code>)</td>
<td align="center">Sem fundo? A capa desfocada assume</td>
</tr>
</table>

<table>
<tr>
<td>

### Seu servidor de música também

Conecte ao **Navidrome**, ao Gonic ou a qualquer servidor com a API Subsonic, e as playlists dele abrem como abas ao lado das suas pastas.

- As faixas vêm no formato original, e a próxima é baixada antes da hora, então não há pausa
- O que você já tocou fica no disco (até 2 GB, ajustável) e **toca sem rede**
- Sua senha nunca é guardada: só um token, no cofre de senhas do sistema

</td>
<td width="46%"><img src="docs/pt-br/server-playlists.png" alt="Escolhendo uma playlist do servidor de música" /></td>
</tr>
</table>

<table>
<tr>
<td width="46%"><img src="docs/pt-br/furinar_miniplayer.png" alt="Mini player: capa, título e controles" /></td>
<td>

### E não atrapalha

`M` encolhe a janela em um **mini player**. As teclas de mídia, a central de ações do Windows e os controles de mídia do Linux funcionam como esperado, o Discord pode mostrar o que você está ouvindo, e o que você toca vai para o **Last.fm** e o **ListenBrainz**, inclusive o que tocou sem internet.

</td>
</tr>
</table>

<table>
<tr>
<td>

### No celular também

O **[Furinar para Android](https://github.com/LokKol17/furinar-mobile/blob/master/README.pt-BR.md)** toca as músicas do celular e as do mesmo servidor de música. Letra sincronizada, videoclipes e downloads para ouvir sem internet, nas cores da capa. Gratuito, sem anúncios e sem conta. Ainda é uma prévia.

</td>
<td width="20%"><a href="https://github.com/LokKol17/furinar-mobile/blob/master/README.pt-BR.md"><img src="https://raw.githubusercontent.com/LokKol17/furinar-mobile/master/docs/imagens/pt/player.webp" alt="O Furinar no Android: a capa refletida na água, e uma barra de progresso com o desenho do volume da música" /></a></td>
</tr>
</table>

<details>
<summary><b>Todos os recursos, em detalhe</b></summary>

### Reprodução
- MP3, WAV, FLAC, OGG/Vorbis, Opus e M4A (Opus com mais de dois canais precisa do `ffmpeg`)
- Vídeos como faixas: MP4/MOV/M4V tocam direto; MKV/WebM/AVI precisam do `ffmpeg` no PATH. A janela normal toca só o áudio; no modo imersivo o próprio vídeo vira o fundo, em sincronia com a música
- **Gapless** sempre, e **crossfade** opcional de 3, 6 ou 10 s — faixas seguidas do mesmo álbum emendam sem crossfade, para não estragar disco ao vivo
- **ReplayGain**: usa o ganho gravado nas tags para todas as faixas tocarem no mesmo volume. Em arquivos Opus lê o `R128_TRACK_GAIN`, a tag própria do formato
- Loop (desligado / faixa / lista) e dois shuffles: **inteligente** (cada faixa uma vez antes de repetir) e **aleatório**; "anterior" no shuffle volta ao que tocou de verdade
- Fila **"a seguir"** que mostra exatamente o que vai tocar, inclusive no shuffle
- **Temporizador de sono** (15/30/60 min ou fim da faixa), baixando o volume aos poucos
- Ao reabrir, volta pausado na última faixa, na mesma posição e com a mesma fila

### Biblioteca
- **Várias pastas em abas** — navegar entre elas não interrompe o que está tocando
- Tags ID3/Vorbis/MP4 (título, artista, álbum, número, duração), subpastas opcionais
- Busca por título e artista, sem ligar para acento e maiúscula
- **Ordenação por aba**: título, artista, álbum, duração, adicionadas recentemente ou mais tocadas — e filtro **só áudio / só vídeo** nas abas que têm vídeos
- **Favoritas** (estrela ou `F`) e **Mais tocadas**, abas fixas que juntam faixas de todas as pastas
- **Playlists**, cada uma na sua aba: adicione músicas pelo clique direito, pelo `+` que aparece ao passar o mouse na linha ou pelo botão ao lado da estrela na tela cheia; reordene, renomeie e apague. São arquivos `.m3u8` comuns, que outros players abrem, e dá para importar playlists `.m3u`/`.m3u8`
- **Servidor de música** (Navidrome, Gonic ou outro com a API Subsonic): playlists do servidor como abas, ao lado das pastas. As faixas são baixadas no formato original e ficam guardadas (até 2 GB, ajustável), então o que já tocou toca sem rede. Conecte em Configurações › "Servidor de música" e abra as playlists pelo `+` das abas › "Do servidor…"

### Letras
- `.lrc` ao lado da faixa, rolando com a música — clique numa linha para pular até ela
- Letra embutida nas tags (SYLT, USLT, LYRICS) quando não há `.lrc`
- **Estilo karaokê** na tela cheia: a linha atual enche no ritmo do canto (palavra por palavra com LRC estendido, `<mm:ss.xx>`)
- Download do [LRCLIB](https://lrclib.net) para faixas sem letra (ligado por padrão; dá para desligar)

### Modo imersivo (tela cheia)
Botão de tela cheia, `F11` ou `furinar --imersivo`.
- Capa, artista, álbum, ano e detalhes técnicos, com a **cor de destaque tirada da capa**
- **Fundos personalizados**: imagem, GIF/WebP animado ou vídeo (mp4/webm/mkv/mov/avi, via `ffmpeg` do sistema). Vários fundos trocam a cada faixa. Sem fundo, a capa desfocada assume
- **Visualizador de espectro** e fundo que pulsa com os graves (opcional — usa mais CPU)
- **Painel da biblioteca** (`L`): abas, busca (`/`), lista com miniaturas, fila "a seguir" e **grade de álbuns** — clicar num álbum abre uma aba com ele e começa a tocar
- Aviso "a seguir" nos últimos 10 s, modo só letra (`H`), relógio e configurações sem sair da tela cheia
- Os controles somem quando o mouse para; capa e visualizador descem para o pé da tela

### Metadados da web
Tela de informações da faixa (`I`):
- Identifica a faixa no [MusicBrainz](https://musicbrainz.org) pelo nome — ou **pelo som**, com o [AcoustID](https://acoustid.org) (a versão oficial já vem com uma chave; dá para usar a sua)
- Mostra os candidatos com nota de confiança e o que muda; você escolhe o certo
- **Edição à mão**: título, artista, álbum, artista do álbum, gênero, ano, faixa e disco, na guia Editar
- Baixa a capa do [Cover Art Archive](https://coverartarchive.org) quando a faixa e a pasta não têm uma
- **Indexa a aba inteira**: o que tem 90% de confiança ou mais entra sozinho, o resto fica para você revisar
- As correções ficam no Furinar. Só vão para as tags dos arquivos se você marcar "Também salvar no arquivo", e "Restaurar original" desfaz

### Integrações
- **Discord**: "Ouvindo …" no seu perfil, com capa e barra de progresso
- **Scrobble** no [ListenBrainz](https://listenbrainz.org) e no [Last.fm](https://www.last.fm), com fila para quando não houver internet
- Controles de mídia do sistema: MPRIS no Linux, SMTC no Windows (teclas de mídia, central de ações)
- Windows: anterior/play/próxima na miniatura da barra de tarefas e cantos arredondados no Windows 11

### Janela
- **Mini player** (`M`): a janela vira uma barra com capa e controles, sempre por cima no Windows e no X11. No Wayland o app não pode pedir isso; no GNOME, use `Alt+Espaço` → "Sempre no topo"
- Tema claro e escuro, trocados na hora; português e inglês
- Dicas nos botões com a tecla de atalho, e avisos rápidos do que acabou de acontecer
- Barra de título própria, sem moldura nativa (arrastar, Aero Snap)

</details>

## 🚀 Instalação

### Windows

1. Baixe o `furinar-windows-x86_64-setup.exe` na página de [Releases](https://github.com/LokKol17/furinar/releases) e execute. Ele instala só para o seu usuário (sem pedir administrador), coloca o Furinar no menu Iniciar e no **Abrir com** de arquivos de áudio e vídeo, e aparece em **Configurações → Aplicativos** para desinstalar. Marque **Baixar o FFmpeg** (~115 MB) se quiser MKV/WebM/AVI e o vídeo no modo imersivo.
2. Abra o Furinar: na primeira vez ele já mostra a sua pasta **Músicas** (com as subpastas). **Abrir pasta** adiciona outras.
3. O Furinar lembra tudo da próxima vez, e avisa quando sai versão nova (a atualização é um clique).

As configurações ficam em `%APPDATA%\Furinar`. Prefere não instalar? Baixe o `furinar-windows-x86_64.exe` e é só abrir. Para deixar totalmente portátil (configurações ao lado do `.exe`, num pendrive, por exemplo), crie um `furinar_config.json` vazio ao lado dele.

### Linux

**Instalador universal** (instala para o seu usuário em `~/.local`, sem sudo a não ser que faltem bibliotecas do sistema; depois o Furinar se atualiza sozinho pelo app):

```bash
curl -fsSL https://raw.githubusercontent.com/LokKol17/furinar/master/pkg/install.sh | bash
```

<details>
<summary>Pelo código-fonte, pacotes nativos e dependências</summary>

**A partir do código-fonte:**

```bash
git clone https://github.com/LokKol17/furinar.git
cd furinar
make tarball
cd dist/furinar-*/
./install.sh --from-source
```

**Pacotes nativos:**

| Distro | Comando |
|---|---|
| Debian/Ubuntu | `make deb && sudo dpkg -i dist/furinar_*_amd64.deb` |
| Fedora | `make rpm && sudo rpm -i dist/rpm/RPMS/x86_64/*.rpm` |
| Arch/Manjaro | `makepkg -si` (com `pkg/arch/PKGBUILD`) |

**Dependências do sistema:**

| Distro | Obrigatórias | Opcional (vídeos, fundos em vídeo) |
|---|---|---|
| Debian/Ubuntu | `sudo apt install libasound2 libgtk-3-0` | `ffmpeg` |
| Fedora | `sudo dnf install alsa-lib gtk3` | `ffmpeg` |
| Arch/Manjaro | `sudo pacman -S alsa-lib gtk3` | `ffmpeg` |

</details>

## ⌨️ Atalhos

| Tecla | Ação |
|---|---|
| `Espaço` | Tocar / pausar |
| `←` `→` | Voltar / avançar 5 s |
| `↑` `↓` `Enter` | Navegar na lista e tocar a faixa selecionada |
| `F` | Favoritar a faixa atual |
| `I` | Informações da faixa (busca na web) |
| `M` | Mini player |
| `F11` | Modo imersivo |
| `Esc` | Fecha o que estiver aberto; no imersivo, em camadas até sair |
| `L` / `/` | Imersivo: painel da biblioteca / busca |
| `H` | Imersivo: só a letra |
| `V` | Imersivo, faixa de vídeo: só o vídeo (sem texto, controles nem escurecer) |

## 🔒 O que vai para a internet

Tudo pode ser desligado; só a busca de letras já vem ligada em instalações novas:

| Serviço | Para quê | O que é enviado | Quando |
|---|---|---|---|
| LRCLIB | Letras | título, artista, álbum, duração | "Buscar letras na internet" (ligado por padrão em instalações novas; faixa sem artista ou sem duração só vai depois do AcoustID identificá-la), ou botão "Baixar letra" |
| MusicBrainz / Cover Art Archive | Metadados e capas | título, artista, duração | Botão "Buscar na web" ou "Indexar esta aba" |
| AcoustID | Identificar pelo som | impressão digital do áudio | Quando a busca pelo nome não basta (chave embutida na versão oficial, ou a sua) |
| ListenBrainz / Last.fm | Scrobble | faixas ouvidas | Com token/conta configurados |
| Discord | Status no perfil | faixa tocando (local, pela IPC do app) | "Mostrar no Discord" ligado |
| Deezer | Capa no status do Discord | título, artista | Mesma opção, uma vez por faixa sem correção do MusicBrainz |
| Seu servidor de música | Playlists e faixas | usuário e token, e o que você abre ou toca | Com o servidor cadastrado |
| GitHub | Avisar de versão nova | — | Ao abrir (desligado em instalações por pacote) |

Para o **Last.fm**: crie uma "API account" em [last.fm/api/account/create](https://www.last.fm/api/account/create), cole a chave e o segredo nas configurações, clique em **Conectar Last.fm**, autorize no navegador e clique em **Concluir conexão**. Para o **ListenBrainz**, basta o token de [listenbrainz.org/settings](https://listenbrainz.org/settings/).

## ⚙️ Configuração

Quase tudo se ajusta no próprio app (ícone de engrenagem, no modo normal e na tela cheia).

<details>
<summary>Fundos da tela cheia</summary>

- **Por pasta:** coloque `background.*` ou `furinar-bg.*` na pasta da música (ou na raiz da aba). Vários — `background-1.png`, `background-2.gif` — entram em rodízio.
- **Globais:** escolha um ou vários arquivos nas configurações.
- Formatos: png, jpg, bmp, gif, webp; vídeo (mp4, webm, mkv, mov, avi) precisa do `ffmpeg` no PATH. Pixel art pequena é ampliada sem borrar.

</details>

<details>
<summary>Onde o Furinar guarda os arquivos</summary>

Ficam em `~/.config/furinar/` no Linux e em `%APPDATA%\Furinar` no Windows (ou ao lado do `.exe` no modo portátil):

| Arquivo | Conteúdo |
|---|---|
| `furinar_config.json` | Pastas, opções, última faixa e posição, contas de scrobble |
| `furinar_biblioteca.json` | Favoritas e contagem de reproduções |
| `furinar_metadados.json` | Correções aceitas da web ou feitas à mão (por cima das tags) |
| `furinar_scrobbles.json` | Escutas esperando internet para serem enviadas |
| `furinar_remotas.json` | Playlists do servidor abertas e os dados das faixas |
| `playlists/` | Suas playlists, um `.m3u8` cada |

Caches (podem ser apagados à vontade) em `~/.cache/furinar/` ou `%LOCALAPPDATA%\furinar\`: miniaturas de capa (até 64 MB), capas e letras baixadas, e as faixas do servidor de música (até 2 GB, ajustável).

O token do ListenBrainz e o segredo do Last.fm ficam em texto puro no `furinar_config.json` — trate o arquivo como pessoal. A senha do servidor de música não é guardada: só um token, no cofre de senhas do sistema. Num servidor sem HTTPS, o token passa aberto pela rede.

</details>

## 🛠️ Para desenvolvedores

<details>
<summary>Compilar, testar e empacotar</summary>

**Requisitos:** Rust (edition 2024). No Linux: `libasound2-dev libgtk-3-dev pkg-config`.

```bash
cargo run                      # desenvolvimento
cargo run -- --imersivo        # já abre em tela cheia
cargo build --release          # binário otimizado em target/release/
```

**Checagens** (o CI roda as duas variantes, sem nenhum aviso):

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
cargo test --all-features
cargo test --no-default-features
```

O código só para Windows é checado localmente com `--target x86_64-pc-windows-gnu`. O MPRIS é a feature padrão `mpris`.

**Capturas sem janela**, para conferir a interface:

```bash
FURINAR_CAPTURA_FAIXA=/musica/faixa.mp3 cargo test captura_modo_normal -- --ignored
FURINAR_CAPTURA_FAIXA=/musica/faixa.mp3 FURINAR_CAPTURA_PAINEL=1 cargo test captura_modo_imersivo -- --ignored
```

Geram `target/captura-normal.png` e `target/captura-imersivo.png`. As outras variáveis (`_CONFIG`, `_INFO`, `_MINI`, `_ALBUNS`, `_OCIOSO`...) estão descritas no [CLAUDE.md](CLAUDE.md).

**Busca na web de verdade** (precisa de internet): `cargo test web_ao_vivo -- --ignored --nocapture`.

**Pacotes e release:**

```bash
make help       # todos os alvos
make deb        # .deb (Debian/Ubuntu)
make rpm        # .rpm (Fedora)
make tarball    # tarball com instalador
make release    # artefatos para o GitHub Releases
```

A versão vem do `Cargo.toml`; depois de mudar, rode `make sync-version` e `make check-version`. Uma tag `vX.Y.Z` dispara o workflow de release. Os nomes dos assets (`furinar-windows-x86_64.exe`, `furinar-linux-x86_64.tar.gz`) não podem mudar: o atualizador procura por eles. Detalhes em [docs/RELEASE_CONVENTION.md](docs/RELEASE_CONVENTION.md).

</details>

<details>
<summary>Estrutura do código</summary>

- `src/main.rs` — monta o app: carrega a configuração, liga os callbacks e o timer de 250 ms
- `estado.rs`, `listas.rs`, `reproducao.rs` — estado, abas e listas, reprodução (gapless, crossfade, shuffle, letra)
- `ponte_imersivo.rs`, `imersivo.rs`, `painel.rs`, `fundo.rs`, `visualizador.rs` — modo tela cheia
- `web_ui.rs`, `buscador.rs`, `musicbrainz.rs`, `acoustid.rs`, `letras_web.rs`, `metadados.rs` — busca na web
- `scrobble.rs`, `discord.rs`, `plataforma.rs` — integrações
- `ui/*.slint` — interface em [Slint](https://slint.dev)

O [CLAUDE.md](CLAUDE.md) tem a arquitetura em detalhe.

</details>

<details>
<summary>Ícone do app</summary>

O ícone fica em `ui/assets/furinar_icon.png` e não precisa ser quadrado: o `build.rs` recorta as bordas transparentes, centraliza num quadrado de 256 px e gera tanto o ícone da janela quanto o `.ico` (16/32/48/256) embutido no executável do Windows. Para trocar, substitua o arquivo.

</details>

## 📄 Licença

Código sob [BSD 3-Cláusula](LICENSE): use, faça fork e modifique à vontade, mantendo os créditos e o aviso de licença. Interface feita com [Slint](https://slint.dev), sob a licença Royalty-free. Ícones de traço derivados do [Feather Icons](https://feathericons.com) (MIT).

## 💙 Créditos

Inspirado na Furina, de *Genshin Impact* (HoYoverse). Furinar é um projeto de fã, sem afiliação oficial.

<a href="https://slint.dev">
    <img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" width="180" alt="Made with Slint" />
</a>
