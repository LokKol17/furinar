#!/usr/bin/env bash
# Converte o que o gravar.sh fez para os arquivos do README.
# Uso: tools/demo/montar.sh <pasta>/saida-<idioma> <destino>
set -euo pipefail
de=$1; para=$2
mkdir -p "$para"

# Janela com os cantos redondos do Windows 11 (raio em pixels da foto)
janela() { # nome raio
    local t; t=$(identify -format '%wx%h' "$de/$1.png")
    magick "$de/$1.png" \( -size "$t" xc:none -fill white \
        -draw "roundrectangle 0,0 $((${t%x*} - 1)),$((${t#*x} - 1)) $2,$2" \) \
        -alpha set -compose DstIn -composite -strip -colors 256 \
        -define png:compression-level=9 "PNG8:$para/$1.png"
}
for f in screenshot-player screenshot-player-dark screenshot-lyrics server-playlists; do janela $f 20; done
janela furinar_miniplayer 16
for f in furinar_immersive_library immersive-albums furinar_immersive_lyrics-focus immersive-cover; do
    magick "$de/$f.png" -strip -alpha off -resize 1600x \
        -define png:compression-level=9 "PNG24:$para/$f.png"
done

# O fim emenda no começo com uma fusão curta, para o loop não dar um tranco
video() { # nome filtro quadros qualidade
    local d; d=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$de/$1.mkv")
    ffmpeg -v error -y -i "$de/$1.mkv" -filter_complex "
        [0]format=rgb24,settb=1/30,split[a][b];
        [a]trim=0.5,setpts=PTS-STARTPTS[corpo];
        [b]trim=0:0.5,setpts=PTS-STARTPTS[inicio];
        [corpo][inicio]xfade=duration=0.5:offset=$(python3 -c "print($d - 1.0)"),fps=$3,$2" \
        -c:v libwebp_anim -quality "$4" -compression_level 4 -loop 0 "$para/$1.webp"
}
# Qualidade abaixo de 90 deixa restos do quadro anterior nas transições
video demo-immersive "scale=1040:-2:flags=lanczos" 15 92
video demo-player "scale=726:-2:flags=lanczos,format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='255*clip(13.5-hypot(max(13-X,max(X-W+14,0)),max(13-Y,max(Y-H+14,0))),0,1)'" 20 92
ls -la "$para"
