#!/usr/bin/env bash
# Grava as fotos e os vídeos do README seguindo roteiros.
# Uso: tools/demo/gravar.sh <pasta de trabalho> <en|pt-br> <roteiro>...
# A pasta precisa ter "furinar-demo" no nome. Saída: <pasta>/saida-<idioma>/
set -euo pipefail
pasta=$(realpath -m "$1"); idioma=$2; shift 2
aqui=$(cd "$(dirname "$0")" && pwd)
lentidao=${LENTIDAO:-8}

[[ $pasta == *furinar-demo* ]] || { echo "a pasta precisa ter furinar-demo no nome"; exit 1; }
mkdir -p "$pasta/saida-$idioma"
cd "$aqui/../.."
# TESTE=<binário já compilado> pula a conferência do cargo
teste=${TESTE:-$(cargo test --no-run --message-format=json 2>/dev/null |
    python3 -c 'import json,sys
for l in sys.stdin:
    d = json.loads(l)
    if d.get("executable") and d["profile"]["test"]: print(d["executable"])')}
# A guia "Álbuns" muda de lugar com o tamanho das palavras
[[ $idioma == en ]] && albuns=1000 || albuns=1030
for roteiro in "$@"; do
    sed "s/@albuns/$albuns/; s/@lentidao/$lentidao/" "$roteiro" >"$pasta/roteiro.txt"
    # A configuração recomeça igual em cada roteiro
    python3 "$aqui/preparar.py" "$pasta" "$idioma" "$lentidao"
    rm -f "$pasta/config/furinar/furinar_remotas.json"
    XDG_CONFIG_HOME="$pasta/config" XDG_CACHE_HOME="$pasta/cache" \
        FURINAR_DEMO_SERVIDOR="$pasta/servidor" FURINAR_DEMO_ROTEIRO="$pasta/roteiro.txt" \
        FURINAR_DEMO_SAIDA="$pasta/saida-$idioma" \
        "$teste" --ignored --exact gravacao::gravar_roteiro --nocapture
done
