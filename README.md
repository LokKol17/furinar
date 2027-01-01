<div align="center">

<img src="ui/assets/furinar_icon.png" width="112" alt="" />

# Furinar

**A light, fast, and beautiful audio player — inspired by the Hydro Archon.**

[![Release](https://img.shields.io/github/v/release/LokKol17/furinar?style=flat-square&color=3da9d6&label=release)](https://github.com/LokKol17/furinar/releases/latest)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-3da9d6?style=flat-square)
![RAM](https://img.shields.io/badge/RAM-12–20%20MB%20playing-0b1a2b?style=flat-square)
![Rust](https://img.shields.io/badge/Rust%20%2B%20Slint-c9a050?style=flat-square)
![License](https://img.shields.io/badge/license-BSD--3--Clause-lightgrey?style=flat-square)

**[⬇ Windows installer](https://github.com/LokKol17/furinar/releases/latest/download/furinar-windows-x86_64-setup.exe)** &nbsp;·&nbsp; **[⬇ Linux](https://github.com/LokKol17/furinar/releases/latest/download/furinar-linux-x86_64.tar.gz)** &nbsp;·&nbsp; **[⬇ Android](https://github.com/LokKol17/furinar-mobile)** &nbsp;·&nbsp; [Install guide](#-install) &nbsp;·&nbsp; [Website](https://lokkol17.github.io/furinar/)

English | [Português](README.pt-BR.md)

<br>

<img src="docs/demo-immersive.webp" width="100%" alt="Furinar in fullscreen: lyrics filling word by word over an animated sea, the spectrum moving with the music, and the library drawer opening on the right" />

</div>

## Small on purpose

Most desktop players ship a whole browser engine to play an MP3. Furinar is a single native binary, written in Rust: it opens in milliseconds and uses **about 12 MB of RAM while playing on Windows and 20 MB on Linux**, less than an idle browser tab.

It doesn't get there by leaving things out. Gapless and crossfade, synced lyrics, a fullscreen mode with a visualizer, playlists, your own music server, tag lookup and scrobbling are all here, and the heavy parts only take up memory while you use them.

The deep navy, cyan and gold are a tribute to **Furina**, from *Genshin Impact*. Furinar is a fan project, not affiliated with HoYoverse.

## Highlights

<table>
<tr>
<td width="46%"><img src="docs/demo-player.webp" alt="Picking a track, starring it, opening its lyrics and switching to the light theme" /></td>
<td>

### One window, everything at hand

Your folders, favorites, most played and playlists are **tabs**, and switching between them never interrupts the music.

- Search that ignores accents and case
- Sorting per tab, and an audio/video filter
- **Always gapless**, with optional crossfade and volume leveling (ReplayGain and R128)
- Light and dark themes, in English and Portuguese
- MP3, FLAC, Opus, OGG, M4A, WAV, and even videos as tracks

</td>
</tr>
</table>

### Fullscreen, with lyrics that sing along

Press `F11`. The accent color comes from the cover, the background can be an image, a GIF or a video, and lyrics fill **line by line, or word by word** when the file has the timing. No `.lrc`? Furinar finds the lyrics on [LRCLIB](https://lrclib.net).

<table>
<tr>
<td width="50%"><img src="docs/furinar_immersive_library.png" alt="Library drawer open over the fullscreen player" /></td>
<td width="50%"><img src="docs/immersive-albums.png" alt="Album grid in the drawer" /></td>
</tr>
<tr>
<td align="center">Library drawer (<code>L</code>), with search and queue</td>
<td align="center">Album grid: click one to play it</td>
</tr>
<tr>
<td><img src="docs/furinar_immersive_lyrics-focus.png" alt="Lyrics alone over the background" /></td>
<td><img src="docs/immersive-cover.png" alt="A track without a custom background, over its own blurred cover" /></td>
</tr>
<tr>
<td align="center">Lyrics only (<code>H</code>)</td>
<td align="center">No background? The blurred cover takes over</td>
</tr>
</table>

<table>
<tr>
<td>

### Your music server, too

Connect to **Navidrome**, Gonic or any server with the Subsonic API, and its playlists open as tabs next to your folders.

- Tracks come in their original format, and the next one is fetched ahead, so there's no gap
- What you've played stays on disk (up to 2 GB, adjustable) and **plays offline**
- Your password is never stored: only a token, in the system's password vault

</td>
<td width="46%"><img src="docs/server-playlists.png" alt="Choosing a playlist from the music server" /></td>
</tr>
</table>

<table>
<tr>
<td width="46%"><img src="docs/furinar_miniplayer.png" alt="Mini player: cover, title and controls" /></td>
<td>

### And it gets out of the way

`M` shrinks the window into a **mini player**. Media keys, the Windows action center and the Linux media controls work as you'd expect, Discord can show what you're listening to, and plays go to **Last.fm** and **ListenBrainz**, even the ones from when you were offline.

</td>
</tr>
</table>

<table>
<tr>
<td>

### On your phone, too

**[Furinar for Android](https://github.com/LokKol17/furinar-mobile)** plays the songs on your phone and the ones on the same music server. Synced lyrics, music videos and offline downloads, in the colors of the cover. Free, with no ads and no account. It's still a preview.

</td>
<td width="20%"><a href="https://github.com/LokKol17/furinar-mobile"><img src="https://raw.githubusercontent.com/LokKol17/furinar-mobile/master/docs/imagens/en/player.webp" alt="Furinar on Android: the cover reflected in water, and a progress bar shaped by the loudness of the song" /></a></td>
</tr>
</table>

<details>
<summary><b>Every feature, in detail</b></summary>

### Playback
- MP3, WAV, FLAC, OGG/Vorbis, Opus, and M4A (multichannel Opus needs `ffmpeg`)
- Videos as tracks: MP4/MOV/M4V play natively; MKV/WebM/AVI need `ffmpeg` on the PATH. The normal window plays just the audio; in the immersive mode the video itself fills the background, in sync with the music
- Always **gapless**, plus optional **crossfade** of 3, 6 or 10 s — consecutive tracks from the same album join without crossfading, so live albums stay intact
- **ReplayGain**: uses the gain stored in the tags so every track plays at the same loudness. In Opus files it reads `R128_TRACK_GAIN`, the format's own tag
- Loop (off / track / list) and two shuffles: **smart** (every track once before repeating) and **random**; "previous" in shuffle goes back to what actually played
- **"Up next"** queue showing exactly what will play, shuffle included
- **Sleep timer** (15/30/60 min or end of track), fading the volume out
- On reopen, comes back paused on the last track, at the same position, with the same queue

### Library
- **Multiple folders as tabs** — switching tabs never interrupts playback
- ID3/Vorbis/MP4 tags (title, artist, album, number, duration), optional subfolders
- Search by title and artist, accent- and case-insensitive
- **Per-tab sorting**: title, artist, album, duration, recently added or most played — plus an **audio only / video only** filter in tabs that have videos
- **Favorites** (star or `F`) and **Most played**, fixed tabs gathering tracks from every folder
- **Playlists**, each in its own tab: add songs from the right-click menu, the `+` that shows on a hovered row or the button next to the star in fullscreen; reorder, rename and delete them. They're plain `.m3u8` files that other players open, and `.m3u`/`.m3u8` playlists can be imported
- **Music server** (Navidrome, Gonic or another one with the Subsonic API): server playlists as tabs, next to your folders. Tracks are downloaded in their original format and kept (up to 2 GB, adjustable), so what you've played also plays offline. Connect in Settings › "Music server", then open playlists from the tabs' `+` › "From the server…"

### Lyrics
- `.lrc` next to the track, scrolling with the music — click a line to jump there
- Lyrics embedded in the tags (SYLT, USLT, LYRICS) when there's no `.lrc`
- **Karaoke-style** in fullscreen: the current line fills as it's sung (word by word with enhanced LRC, `<mm:ss.xx>`)
- Download from [LRCLIB](https://lrclib.net) for tracks without lyrics (on by default; can be turned off)

### Immersive mode (fullscreen)
Fullscreen button, `F11` or `furinar --imersivo`.
- Cover, artist, album, year and technical details, with the **accent color taken from the cover**
- **Custom backgrounds**: image, animated GIF/WebP or video (mp4/webm/mkv/mov/avi, through the system `ffmpeg`). Several backgrounds rotate per track. No background? The blurred cover takes over
- **Spectrum visualizer** and a background that pulses with the bass (optional — uses more CPU)
- **Library drawer** (`L`): tabs, search (`/`), list with thumbnails, "up next" queue and an **album grid** — clicking an album opens it in a tab and starts playing
- "Up next" notice in the last 10 s, lyrics-only view (`H`), clock, and settings without leaving fullscreen
- Controls hide when the mouse stops; cover and visualizer move down to the bottom of the screen

### Web metadata
Track info screen (`I`):
- Identifies the track on [MusicBrainz](https://musicbrainz.org) by name — or **by sound**, with [AcoustID](https://acoustid.org) (official builds ship with a key; you can use your own)
- Shows the candidates with a confidence score and what would change; you pick the right one
- **Edit by hand**: title, artist, album, album artist, genre, year, track and disc, in the Edit tab
- Downloads cover art from the [Cover Art Archive](https://coverartarchive.org) when the track and folder have none
- **Indexes a whole tab**: matches of 90% or more are applied automatically, the rest waits for your review
- Fixes stay in Furinar. They only go into your files' tags if you tick "Also save it to the file", and "Restore original" undoes them

### Integrations
- **Discord**: "Listening to …" on your profile, with cover art and a progress bar
- **Scrobbling** to [ListenBrainz](https://listenbrainz.org) and [Last.fm](https://www.last.fm), queued while offline
- System media controls: MPRIS on Linux, SMTC on Windows (media keys, action center)
- Windows: previous/play/next on the taskbar thumbnail and rounded corners on Windows 11

### Window
- **Mini player** (`M`): the window shrinks into a bar with cover and controls, always on top on Windows and X11. On Wayland apps can't request it; on GNOME, use `Alt+Space` → "Always on Top"
- Light and dark themes, switched instantly; Portuguese and English
- Tooltips showing each button's keyboard shortcut, and quick notices for what just happened
- Custom title bar, frameless (drag to move, Aero Snap)

</details>

## 🚀 Install

### Windows

1. Download `furinar-windows-x86_64-setup.exe` from the [Releases](https://github.com/LokKol17/furinar/releases) page and run it. It installs for your user only (no admin prompt), adds Furinar to the Start menu and to **Open with** for audio and video files, and shows up in **Settings → Apps** to uninstall. Check **Download FFmpeg** (~115 MB) if you want MKV/WebM/AVI and the video in the immersive mode.
2. Open Furinar: on the first run it already shows your **Music** folder (subfolders included). **Open folder** adds others.
3. Furinar remembers everything next time, and tells you when a new version is out (updating is one click).

Settings live in `%APPDATA%\Furinar`. Prefer no installation? Grab `furinar-windows-x86_64.exe` instead and just run it. To keep it fully portable (settings next to the `.exe`, e.g. on a USB stick), create an empty `furinar_config.json` beside it.

### Linux

**Universal installer** (installs for your user in `~/.local`, no sudo unless system libraries are missing; Furinar then updates itself from inside the app):

```bash
curl -fsSL https://raw.githubusercontent.com/LokKol17/furinar/master/pkg/install.sh | bash
```

<details>
<summary>From source, native packages and dependencies</summary>

**From source:**

```bash
git clone https://github.com/LokKol17/furinar.git
cd furinar
make tarball
cd dist/furinar-*/
./install.sh --from-source
```

**Native packages:**

| Distro | Command |
|---|---|
| Debian/Ubuntu | `make deb && sudo dpkg -i dist/furinar_*_amd64.deb` |
| Fedora | `make rpm && sudo rpm -i dist/rpm/RPMS/x86_64/*.rpm` |
| Arch/Manjaro | `makepkg -si` (using `pkg/arch/PKGBUILD`) |

**System dependencies:**

| Distro | Required | Optional (videos, video backgrounds) |
|---|---|---|
| Debian/Ubuntu | `sudo apt install libasound2 libgtk-3-0` | `ffmpeg` |
| Fedora | `sudo dnf install alsa-lib gtk3` | `ffmpeg` |
| Arch/Manjaro | `sudo pacman -S alsa-lib gtk3` | `ffmpeg` |

</details>

## ⌨️ Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / pause |
| `←` `→` | Seek back / forward 5 s |
| `↑` `↓` `Enter` | Move through the list and play the selected track |
| `F` | Favorite the current track |
| `I` | Track info (web lookup) |
| `M` | Mini player |
| `F11` | Immersive mode |
| `Esc` | Closes whatever is open; in immersive mode, layer by layer until it leaves |
| `L` / `/` | Immersive: library drawer / search |
| `H` | Immersive: lyrics only |
| `V` | Immersive, video track: video only (no text, controls or dimming) |

## 🔒 What goes online

Everything can be turned off; only the lyrics lookup starts on in new installs:

| Service | What for | What is sent | When |
|---|---|---|---|
| LRCLIB | Lyrics | title, artist, album, duration | "Fetch lyrics from the internet" (on by default in new installs; a track with no artist or duration only goes after AcoustID identifies it), or the "Get lyrics" button |
| MusicBrainz / Cover Art Archive | Metadata and covers | title, artist, duration | "Search the web" or "Index this tab" |
| AcoustID | Identify by sound | audio fingerprint | When the name search isn't enough (built-in key in official builds, or yours) |
| ListenBrainz / Last.fm | Scrobbling | tracks you listened to | With a token/account set up |
| Discord | Profile status | current track (local, through the app's IPC) | "Show what's playing on Discord" on |
| Deezer | Cover art for the Discord status | title, artist | Same option, once per track without a MusicBrainz match |
| Your music server | Playlists and tracks | username and token, and what you open or play | With the server set up |
| GitHub | New version notice | — | On startup (off for package installs) |

For **Last.fm**: create an "API account" at [last.fm/api/account/create](https://www.last.fm/api/account/create), paste the key and secret in Settings, click **Connect Last.fm**, authorize in the browser, then click **Finish connecting**. For **ListenBrainz**, the token from [listenbrainz.org/settings](https://listenbrainz.org/settings/) is enough.

## ⚙️ Configuration

Almost everything is set from the app itself (gear icon, in normal mode and in fullscreen).

<details>
<summary>Fullscreen backgrounds</summary>

- **Per folder:** put `background.*` or `furinar-bg.*` in the music folder (or the tab's root). Several — `background-1.png`, `background-2.gif` — rotate.
- **Global:** pick one or more files in Settings.
- Formats: png, jpg, bmp, gif, webp; video (mp4, webm, mkv, mov, avi) needs `ffmpeg` on the PATH. Small pixel art is scaled up without blurring.

</details>

<details>
<summary>Where Furinar keeps its files</summary>

Stored in `~/.config/furinar/` on Linux and in `%APPDATA%\Furinar` on Windows (or next to the `.exe` in portable mode):

| File | Contents |
|---|---|
| `furinar_config.json` | Folders, options, last track and position, scrobbling accounts |
| `furinar_biblioteca.json` | Favorites and play counts |
| `furinar_metadados.json` | Fixes accepted from the web or made by hand (applied over the tags) |
| `furinar_scrobbles.json` | Listens waiting for a connection to be sent |
| `furinar_remotas.json` | Open server playlists and their track info |
| `playlists/` | Your playlists, one `.m3u8` each |

Caches (safe to delete) live in `~/.cache/furinar/` or `%LOCALAPPDATA%\furinar\`: cover thumbnails (up to 64 MB), downloaded covers and lyrics, and tracks from the music server (up to 2 GB, adjustable).

The ListenBrainz token and the Last.fm secret are stored as plain text in `furinar_config.json` — treat the file as personal. The music server password isn't stored: only a token, in the system's password vault. On a server without HTTPS, the token crosses the network in the clear.

</details>

## 🛠️ For developers

<details>
<summary>Build, test and package</summary>

**Requirements:** Rust (edition 2024). On Linux: `libasound2-dev libgtk-3-dev pkg-config`.

```bash
cargo run                      # development
cargo run -- --imersivo        # start in fullscreen
cargo build --release          # optimized binary in target/release/
```

**Checks** (CI runs both variants, with zero warnings):

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
cargo test --all-features
cargo test --no-default-features
```

Windows-only code is checked locally with `--target x86_64-pc-windows-gnu`. MPRIS is the default `mpris` feature.

**Window-less screenshots**, to check the UI:

```bash
FURINAR_CAPTURA_FAIXA=/music/track.mp3 cargo test captura_modo_normal -- --ignored
FURINAR_CAPTURA_FAIXA=/music/track.mp3 FURINAR_CAPTURA_PAINEL=1 cargo test captura_modo_imersivo -- --ignored
```

They write `target/captura-normal.png` and `target/captura-imersivo.png`. The other variables (`_CONFIG`, `_INFO`, `_MINI`, `_ALBUNS`, `_OCIOSO`...) are listed in [CLAUDE.md](CLAUDE.md).

**Real web lookup** (needs internet): `cargo test web_ao_vivo -- --ignored --nocapture`.

**Packages and release:**

```bash
make help       # all targets
make deb        # .deb (Debian/Ubuntu)
make rpm        # .rpm (Fedora)
make tarball    # tarball with installer
make release    # artifacts for GitHub Releases
```

The version comes from `Cargo.toml`; after changing it, run `make sync-version` and `make check-version`. A `vX.Y.Z` tag triggers the release workflow. The asset names (`furinar-windows-x86_64.exe`, `furinar-linux-x86_64.tar.gz`) must not change: the updater looks for them. Details in [docs/RELEASE_CONVENTION.md](docs/RELEASE_CONVENTION.md).

</details>

<details>
<summary>Code layout</summary>

- `src/main.rs` — sets the app up: loads the config, wires the callbacks and the 250 ms timer
- `estado.rs`, `listas.rs`, `reproducao.rs` — state, tabs and lists, playback (gapless, crossfade, shuffle, lyrics)
- `ponte_imersivo.rs`, `imersivo.rs`, `painel.rs`, `fundo.rs`, `visualizador.rs` — fullscreen mode
- `web_ui.rs`, `buscador.rs`, `musicbrainz.rs`, `acoustid.rs`, `letras_web.rs`, `metadados.rs` — web lookup
- `scrobble.rs`, `discord.rs`, `plataforma.rs` — integrations
- `ui/*.slint` — UI in [Slint](https://slint.dev)

Identifiers and comments are in Portuguese. [CLAUDE.md](CLAUDE.md) has the architecture in detail.

</details>

<details>
<summary>App icon</summary>

The icon lives in `ui/assets/furinar_icon.png` and doesn't need to be square: `build.rs` trims the transparent borders, centers it in a 256 px square, and generates both the window icon and the `.ico` (16/32/48/256) embedded in the Windows executable. To change it, replace the file.

</details>

## 📄 License

Source code under [BSD 3-Clause](LICENSE): use, fork and modify freely, keeping the credits and the license notice. UI built with [Slint](https://slint.dev), under the Royalty-free license. Stroke icons derived from [Feather Icons](https://feathericons.com) (MIT).

## 💙 Credits

Inspired by Furina, from *Genshin Impact* (HoYoverse). Furinar is a fan project with no official affiliation.

<a href="https://slint.dev">
    <img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" width="180" alt="Made with Slint" />
</a>
