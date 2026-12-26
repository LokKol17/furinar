#!/usr/bin/env bash
# Converte o que o gravar.sh fez para as imagens e os vídeos leves do site.
# Uso: tools/demo/site.sh <pasta>/saida-<idioma> docs/site/<en|pt-br>
set -euo pipefail
de=$1; para=$2
mkdir -p "$para"

foto() { # nome largura saída
    magick "$de/$1.png" -strip -resize "$2x" -quality 88 "$para/$3.webp"
}
foto immersive-albums 1280 albuns
foto furinar_immersive_library 1280 biblioteca
foto furinar_immersive_lyrics-focus 1280 letra
foto screenshot-lyrics 900 letra-janela
foto server-playlists 900 servidor
foto furinar_miniplayer 760 mini

# O fim emenda no começo com uma fusão curta, como no montar.sh
video() { # nome largura saída
    local d; d=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$de/$1.mkv")
    ffmpeg -v error -y -i "$de/$1.mkv" -filter_complex "
        [0]format=rgb24,settb=1/30,split[a][b];
        [a]trim=0.5,setpts=PTS-STARTPTS[corpo];
        [b]trim=0:0.5,setpts=PTS-STARTPTS[inicio];
        [corpo][inicio]xfade=duration=0.5:offset=$(python3 -c "print($d - 1.0)"),
        scale=$2:-2:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p" \
        -an -c:v libx264 -preset veryslow -crf 23 -tune animation \
        -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
        -movflags +faststart -map_metadata -1 "$para/$3.mp4"
    ffmpeg -v error -y -i "$para/$3.mp4" -frames:v 1 -c:v libwebp -quality 88 "$para/$3.webp"
}
video demo-immersive 1280 imersivo
video demo-player 900 janela

# Prévia do link nas redes: 1200x630, em JPEG porque nem todas leem WebP
# (só em inglês: o index.html aponta para uma única imagem)
if [[ $para == *en ]]; then
    foto=$(mktemp --suffix=.png)
    chromium --headless --disable-gpu --hide-scrollbars --window-size=1200,630 \
        --user-data-dir="$(mktemp -d)" --screenshot="$foto" \
        "file://$(realpath "$(dirname "$0")")/cartao.html" 2>/dev/null
    magick "$foto" -strip -quality 90 "$para/cartao.jpg"
    rm "$foto"
fi
ls -la "$para"
