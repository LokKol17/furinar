#!/usr/bin/env python3
"""Biblioteca fictícia das imagens do README: capas, músicas, letra e fundo.

Tudo é inventado aqui (nomes, letra, desenhos, som), para nenhuma imagem
publicada depender de obra de outra pessoa. Precisa de numpy, ffmpeg e
rsvg-convert. Uso: preparar.py <pasta> <idioma> <lentidao>
"""
import json
import math
import random
import subprocess
import sys
from pathlib import Path

import numpy as np

RAIZ = Path(sys.argv[1]).resolve()
IDIOMA = sys.argv[2]
LENTIDAO = float(sys.argv[3])
MUSICAS = RAIZ / "Music"
TAXA = 48_000

# álbum: (artista, ano, gênero, capa, [(título, segundos)])
ALBUNS = {
    "Tidal Theatre": ("Marina Vale", 2025, "mar", [
        ("Overture for Rain", 142), ("Moonlit Tide", 204), ("Paper Boats", 187), ("Curtain of Foam", 231)]),
    "Neon Harbor": ("Night Ferry", 2024, "neon", [
        ("Last Boat Home", 218), ("Vending Machine Glow", 176), ("Pier 9", 199)]),
    "Glasshouse": ("Linden Grove", 2023, "folhas", [
        ("Fern & Feather", 164), ("Slow Photosynthesis", 252), ("Morning Condensation", 193)]),
    "Postcards from Nowhere": ("Luísa Prado", 2025, "cartao", [
        ("Rua Sem Nome", 178), ("Saudade in Stereo", 215), ("Domingo Azul", 201)]),
    "Arctic Signals": ("Polar Static", 2022, "aurora", [
        ("Aurora Protocol", 284), ("Magnetic North", 246)]),
    "Golden Hour Sessions": ("Oak & Ember", 2024, "sol", [
        ("Porch Light", 172), ("Wheat and Wire", 209), ("Long Way Around", 236)]),
    "Small Hours": ("The Quiet Elevator", 2021, "jazz", [
        ("Floor 13", 267), ("Room Service Blues", 224)]),
}
ORDEM = ["Moonlit Tide", "Last Boat Home", "Saudade in Stereo", "Aurora Protocol", "Fern & Feather",
         "Porch Light", "Floor 13", "Paper Boats", "Vending Machine Glow", "Rua Sem Nome",
         "Overture for Rain", "Slow Photosynthesis", "Magnetic North", "Wheat and Wire", "Pier 9",
         "Domingo Azul", "Curtain of Foam", "Room Service Blues", "Morning Condensation", "Long Way Around"]
FAVORITAS = ["Moonlit Tide", "Saudade in Stereo", "Aurora Protocol", "Pier 9", "Floor 13", "Paper Boats"]
PLAYLIST = ["Floor 13", "Slow Photosynthesis", "Moonlit Tide", "Magnetic North", "Domingo Azul"]

LETRAS = {"Moonlit Tide": (12.0, """The harbor lights are folding into blue
I count the waves and every one is you
A silver ribbon pulled across the bay
And all the words I saved have slipped away

Moonlit tide, carry me slow
Over the places I used to know
Moonlit tide, don't let me go
Until the water turns to gold

The theatre sleeps beneath the sea
With empty seats still kept for me
I hear the curtain in the foam
And every current sings of home

Moonlit tide, carry me slow
Over the places I used to know
Moonlit tide, don't let me go
Until the water turns to gold"""), "Last Boat Home": (1.2, """Neon on the water, ticket in my hand
The city hums a song I understand
One more light, and then the dark, the foam
I'll meet you there, on the last boat home

Count the bridges, count them slow
Every window has somewhere to go
One more light, and then the dark, the foam
I'll meet you there, on the last boat home""")}


# --------------------------------------------------------------- capas

def onda(y, amplitude, periodo, fase, largura=600):
    pontos = [(x, y + amplitude * math.sin(2 * math.pi * x / periodo + fase)) for x in range(0, largura + 10, 10)]
    return "M0,600 L" + " ".join(f"{x},{v:.1f}" for x, v in pontos) + f" L{largura},600 Z"


def capa(nome):
    sorte = random.Random(nome)
    grad = lambda i, *cores: f'<linearGradient id="{i}" x1="0" y1="0" x2="0" y2="1">' + "".join(
        f'<stop offset="{k / (len(cores) - 1)}" stop-color="{c}"/>' for k, c in enumerate(cores)) + "</linearGradient>"
    fundo = '<rect width="600" height="600" fill="url(#f)"/>'
    if nome == "mar":
        d = grad("f", "#071630", "#0e3a63", "#2a8fbd")
        c = "".join(f'<circle cx="{sorte.randint(10, 590)}" cy="{sorte.randint(10, 260)}" r="{sorte.uniform(.8, 2.4):.1f}" fill="#fff" opacity="{sorte.uniform(.3, .9):.2f}"/>' for _ in range(60))
        c += '<circle cx="300" cy="235" r="128" fill="#f4d58d" opacity=".12"/><circle cx="300" cy="235" r="98" fill="#f7e3b0"/><circle cx="338" cy="212" r="90" fill="#0c2f55"/>'
        for i, cor in enumerate(["#2f9dc9", "#1c78a8", "#135a86", "#0c3f64", "#082a47"]):
            c += f'<path d="{onda(330 + i * 52, 16 - i, 300 - i * 24, i * 1.3)}" fill="{cor}"/>'
        c += f'<path d="{onda(330, 16, 300, 0)}" fill="none" stroke="#f4d58d" stroke-width="3" opacity=".7"/>'
    elif nome == "neon":
        d = grad("f", "#1a0b3b", "#5a1a7a", "#ff4f8b") + grad("s", "#ffe27a", "#ff5fa2")
        c = '<circle cx="300" cy="300" r="150" fill="url(#s)"/>' + "".join(f'<rect x="140" y="{318 + i * 24}" width="320" height="{5 + i * 2.4}" fill="#7a2583"/>' for i in range(5))
        x = 0
        while x < 600:
            w, h = sorte.randint(34, 70), sorte.randint(70, 210)
            c += f'<rect x="{x}" y="{470 - h}" width="{w}" height="{h}" fill="#150a30"/>'
            for jy in range(480 - h, 455, 18):
                for jx in range(x + 7, x + w - 8, 13):
                    if sorte.random() < .4:
                        c += f'<rect x="{jx}" y="{jy}" width="6" height="8" fill="{sorte.choice(["#ffe27a", "#5ff0ff", "#ff8ac2"])}"/>'
            x += w
        c += '<rect y="470" width="600" height="130" fill="#0d0722"/>' + "".join(f'<rect x="{sorte.randint(20, 520)}" y="{sorte.randint(482, 590)}" width="{sorte.randint(20, 90)}" height="3" rx="1.5" fill="{sorte.choice(["#ff4f8b", "#5ff0ff", "#ffe27a"])}" opacity=".7"/>' for _ in range(34))
    elif nome == "folhas":
        d = grad("f", "#e9f3dd", "#b7d9b0")
        c = '<circle cx="300" cy="280" r="190" fill="#f7fbf0"/>'
        for i in range(17):
            a, cor = -160 + i * 20, ["#2f6b46", "#4d9160", "#1f4d38", "#7fb77e"][i % 4]
            c += f'<g transform="translate(300 560) rotate({a / 1.75:.1f})"><path d="M0,0 C-46,-130 -34,-300 0,-{390 + (i * 53) % 90} C34,-300 46,-130 0,0" fill="{cor}" opacity=".9"/><path d="M0,0 L0,-370" stroke="#e9f3dd" stroke-width="2" opacity=".5"/></g>'
    elif nome == "cartao":
        d = grad("f", "#ffd9c7", "#ff9f8e")
        c = '<rect x="0" y="380" width="600" height="220" fill="#2b5f9e"/><circle cx="420" cy="210" r="92" fill="#fff3dc"/>'
        for i, cor in enumerate(["#e4576b", "#f7b267", "#3d9a9b", "#fff3dc", "#7a4fa3", "#e4576b"]):
            c += f'<rect x="{30 + i * 90}" y="{260 - (i * 37) % 70}" width="90" height="{180 + (i * 37) % 70}" fill="{cor}"/><path d="M{30 + i * 90},{260 - (i * 37) % 70} l45,-46 l45,46 Z" fill="#7d2e46"/>'
            c += "".join(f'<rect x="{48 + i * 90 + k * 32}" y="{300 + j * 56}" width="20" height="30" rx="10" fill="#26324f" opacity=".85"/>' for k in range(2) for j in range(2))
        c += "".join(f'<rect x="{sorte.randint(0, 520)}" y="{sorte.randint(455, 590)}" width="{sorte.randint(30, 110)}" height="4" rx="2" fill="#fff3dc" opacity=".55"/>' for _ in range(24))
    elif nome == "aurora":
        d = grad("f", "#04121f", "#0a2b3c", "#11495a") + '<filter id="b"><feGaussianBlur stdDeviation="20"/></filter>'
        c = "".join(f'<circle cx="{sorte.randint(5, 595)}" cy="{sorte.randint(5, 380)}" r="{sorte.uniform(.7, 2):.1f}" fill="#fff" opacity=".7"/>' for _ in range(80))
        for i, cor in enumerate(["#38f2b1", "#4cc9f0", "#9d6bff"]):
            topo = [(x, 130 + i * 55 + 60 * math.sin(x / 95 + i * 1.7)) for x in range(-20, 640, 20)]
            c += '<path filter="url(#b)" opacity=".62" d="M' + " L".join(f"{x},{y:.0f}" for x, y in topo) + " L" + " L".join(f"{x},{y + 95:.0f}" for x, y in reversed(topo)) + f' Z" fill="{cor}"/>'
        c += '<path d="M0,480 L110,360 L180,430 L300,300 L420,440 L500,370 L600,470 L600,600 L0,600Z" fill="#061722"/><path d="M300,300 L262,342 L292,352 L312,338 L340,350Z M110,360 L82,390 L116,396 L142,392Z M500,370 L474,392 L506,402 L530,394Z" fill="#d8f3ff"/>'
    elif nome == "sol":
        d = grad("f", "#ffcf70", "#ff9a56", "#f26b4e")
        c = "".join(f'<path d="M300,300 L{300 + 700 * math.cos(a):.0f},{300 + 700 * math.sin(a):.0f} L{300 + 700 * math.cos(a + .13):.0f},{300 + 700 * math.sin(a + .13):.0f}Z" fill="#fff1c9" opacity=".22"/>' for a in np.arange(0, 6.28, .2618))
        c += '<circle cx="300" cy="300" r="105" fill="#fff1c9"/>'
        for i, cor in enumerate(["#b5503b", "#84382f", "#542522"]):
            c += f'<path d="{onda(400 + i * 60, 34 - i * 6, 520 - i * 90, 1 + i * 1.9)}" fill="{cor}"/>'
    else:
        d = grad("f", "#2a0f1a", "#5b1a2a")
        c = "".join(f'<circle cx="300" cy="300" r="{250 - i * 34}" fill="none" stroke="{["#e8b04a", "#c8553d"][i % 2]}" stroke-width="{14 - i}" stroke-dasharray="{300 + i * 60} {90 + i * 14}" transform="rotate({i * 47} 300 300)"/>' for i in range(7))
        c += '<circle cx="300" cy="300" r="26" fill="#f6e7c8"/>'
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 600"><defs>{d}</defs>{fundo}{c}</svg>'


# --------------------------------------------------------------- música

def nota(midi):
    return 440 * 2 ** ((midi - 69) / 12)


def musica(segundos, semente):
    """Acordes, baixo, arpejo e bateria: som de verdade para o visualizador."""
    n = int(segundos * TAXA)
    t = np.arange(n) / TAXA
    batida = 60 / 96
    sorte = np.random.default_rng(semente)
    tom = [0, 3, -2, 5, 2][semente % 5]
    acordes = [[57, 60, 64, 67], [53, 57, 60, 64], [48, 55, 60, 64], [55, 59, 62, 67]]
    som = np.zeros(n)
    compasso = 4 * batida
    for k in range(int(segundos / compasso) + 1):
        a, b = int(k * compasso * TAXA), min(n, int((k + 1) * compasso * TAXA))
        if a >= n:
            break
        tt = t[a:b] - t[a]
        env = np.minimum(1, tt / .15) * np.minimum(1, (compasso - tt).clip(0) / .15)
        for m in acordes[k % 4]:
            f = nota(m + tom)
            som[a:b] += .055 * env * sum(np.sin(2 * np.pi * f * h * tt + h) / h for h in range(1, 7))
        baixo = nota(acordes[k % 4][0] - 24 + tom)
        passo = tt % batida
        som[a:b] += .3 * np.sin(2 * np.pi * baixo * tt) * np.exp(-2.2 * passo)
    def golpe(inicio, dur, onda_):
        a = int(inicio * TAXA)
        b = min(n, a + int(dur * TAXA))
        if a < n:
            som[a:b] += onda_(np.arange(b - a) / TAXA)
    for k in range(int(segundos / (batida / 2))):
        ini = k * batida / 2
        acorde = acordes[int(ini / compasso) % 4]
        f = nota(acorde[(k * 3) % 4] + 12 + 12 * (k % 3 == 0) + tom)
        golpe(ini, .5, lambda x, f=f: .11 * np.exp(-7 * x) * (np.sin(2 * np.pi * f * x) + .5 * np.sin(4 * np.pi * f * x) + .3 * np.sin(10 * np.pi * f * x)))
        golpe(ini, .06, lambda x: .1 * np.exp(-60 * x) * sorte.standard_normal(len(x)))
        if k % 4 == 0:
            golpe(ini, .3, lambda x: .7 * np.exp(-11 * x) * np.sin(2 * np.pi * (46 * x + 7 * (1 - np.exp(-28 * x)))))
        if k % 4 == 2:
            golpe(ini, .2, lambda x: .22 * np.exp(-20 * x) * sorte.standard_normal(len(x)))
    return som / max(1e-9, np.abs(som).max()) * .85


def carimbo(s):
    return f"{int(s // 60):02d}:{s % 60:05.2f}"


def letra(agora, texto):
    """LRC com o tempo de cada palavra, para o karaokê."""
    saida = []
    for linha in texto.splitlines():
        if not linha:
            agora += 2.5
            continue
        dura = 3.6
        palavras = linha.split()
        pesos = [len(p) + 2 for p in palavras]
        t, partes = agora, []
        for p, peso in zip(palavras, pesos):
            partes.append(f"<{carimbo(t)}>{p}")
            t += dura * .9 * peso / sum(pesos)
        saida.append(f"[{carimbo(agora)}]" + " ".join(partes) + f" <{carimbo(t)}>")
        agora += dura
    return "\n".join(saida) + "\n"


# --------------------------------------------------------------- fundo

def fundo(saida):
    """Mar ao luar em loop perfeito, na lentidão da gravação."""
    L, A, SEG, FPS = 1920, 1080, 10, 24
    y, x = np.mgrid[0:A, 0:L].astype(np.float32)
    u, v = x / L, y / A
    cor = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32)
    def degrade(paradas):
        img = np.zeros((A, L, 3), np.float32)
        for c in range(3):
            img[..., c] = np.interp(v, [p for p, _ in paradas], [cor(h)[c] for _, h in paradas])
        return img
    ceu = degrade([(0, "#040b1c"), (.3, "#0a2148"), (.52, "#17527f"), (.62, "#3f9fc4"), (1, "#3f9fc4")])
    mx, my, r = L * .83, A * .27, A * .12
    d = np.hypot(x - mx, y - my)
    ceu += (np.exp(-np.maximum(d - r, 0) / 170)[..., None] * cor("#f4d58d") * .34)
    borda = np.clip(r - d + .5, 0, 1)[..., None]
    crateras = sum(.07 * np.exp(-((x - mx - a) ** 2 + (y - my - b) ** 2) / (2 * s * s)) for a, b, s in [(-45, -28, 24), (32, 24, 32), (12, -62, 15), (-22, 52, 19)])
    ceu = ceu * (1 - borda) + (cor("#fbeecb") * (1 - crateras)[..., None]) * borda
    sorte = np.random.default_rng(4)
    estrelas = [(int(sorte.uniform(0, L)), int(sorte.uniform(0, A * .5)), sorte.uniform(.25, 1), sorte.uniform(0, 6.28), sorte.integers(1, 4)) for _ in range(240)]
    # y, amplitude, ondas inteiras na largura, voltas no loop, cor de cima e de baixo
    camadas = [(.60, .008, 5, 1, "#3c9cc4", "#1d6d9c"), (.655, .012, 4, -1, "#2583b1", "#135685"),
               (.72, .017, 3, 1, "#17679a", "#0d4370"), (.80, .022, 2, -1, "#0f4a79", "#082f55"),
               (.89, .027, 2, 1, "#0a3158", "#051a35")]
    ff = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{L}x{A}",
                           "-r", str(FPS / LENTIDAO), "-i", "-", "-vf", "scale=1280:-1:flags=lanczos", "-c:v", "libwebp_anim",
                           "-quality", "93", "-loop", "0", str(saida)], stdin=subprocess.PIPE)
    for q in range(SEG * FPS):
        f = 2 * np.pi * q / (SEG * FPS)
        img = ceu.copy()
        for ex, ey, brilho, fase, giro in estrelas:
            if math.hypot(ex - mx, ey - my) > r * 1.4:
                img[ey:ey + 2, ex:ex + 2] += 200 * brilho * (.6 + .4 * math.sin(giro * f + fase))
        for i, (base, amp, k, volta, topo, fim) in enumerate(camadas):
            linha = base + amp * (np.sin(2 * np.pi * k * u[0] + volta * f + i * 1.9) + .45 * np.sin(2 * np.pi * (2 * k + 1) * u[0] - volta * 2 * f + i))
            prof = (v - linha[None, :]) * A
            m = np.clip(prof + .5, 0, 1)[..., None]
            p = np.clip(prof / (A * .16), 0, 1)[..., None]
            agua = cor(topo) * (1 - p) + cor(fim) * p
            # crista clara e o rastro da lua, dourado
            agua += (np.exp(-np.maximum(prof, 0) / 3.2) * 60)[..., None] * np.array([.75, .95, 1], np.float32)
            largura = 70 + (v - .58) * 620
            rastro = np.exp(-((x - mx) / largura) ** 2)
            risca = np.sin(y / (3.2 + i * 1.5) + 5 * np.sin(x / 90 + volta * f + i) + 2 * f * volta) + .6 * np.sin(x / 37 + y / 11 - volta * 2 * f)
            agua += (rastro * np.clip(risca - .55, 0, 1) * .85)[..., None] * cor("#f6d68c")
            img = img * (1 - m) + agua * m
        ff.stdin.write(np.clip(img, 0, 255).astype(np.uint8).tobytes())
    ff.stdin.close()
    assert ff.wait() == 0


# --------------------------------------------------------------- montagem

def main():
    MUSICAS.mkdir(parents=True, exist_ok=True)
    (RAIZ / "capas").mkdir(exist_ok=True)
    caminhos = {}
    for i, (album, (artista, ano, desenho, faixas)) in enumerate(ALBUNS.items()):
        png = RAIZ / "capas" / f"{desenho}.png"
        subprocess.run(["rsvg-convert", "-w", "900", "-o", png], input=capa(desenho).encode(), check=True)
        for numero, (titulo, segundos) in enumerate(faixas, 1):
            destino = MUSICAS / album / f"{numero:02d} {titulo}.flac"
            destino.parent.mkdir(exist_ok=True)
            caminhos[titulo] = destino
            if destino.exists():
                continue
            som = musica(segundos, i * 7 + numero)
            pcm = (np.stack([som, np.roll(som, 240)], 1) * 32767).astype("<i2").tobytes()
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(TAXA), "-ac", "2", "-i", "-",
                            "-i", png, "-map", "0:a", "-map", "1:v", "-c:a", "flac", "-c:v", "copy",
                            "-disposition:v", "attached_pic", "-metadata", f"title={titulo}", "-metadata", f"artist={artista}",
                            "-metadata", f"album={album}", "-metadata", f"date={ano}", "-metadata", f"track={numero}",
                            destino], input=pcm, check=True)
    for titulo, (inicio, texto) in LETRAS.items():
        caminhos[titulo].with_suffix(".lrc").write_text(letra(inicio, texto))
    # Só este álbum tem fundo próprio; nos outros aparece a capa desfocada.
    # WebP porque um vídeo na pasta também entraria na lista de faixas
    video = MUSICAS / "Tidal Theatre" / "background.webp"
    if not video.exists():
        fundo(video)

    conf = RAIZ / "config" / "furinar"
    (conf / "playlists").mkdir(parents=True, exist_ok=True)
    chaves = {t: str(c) for t, c in caminhos.items()}
    (conf / "playlists" / "Late night.m3u8").write_text("#EXTM3U\n" + "".join(chaves[t] + "\n" for t in PLAYLIST))
    (conf / "furinar_config.json").write_text(json.dumps({
        "pastas": [str(MUSICAS)], "volume": .8, "idioma": IDIOMA, "tema_claro": False, "fundo_reativo": True,
        "escanear_subpastas": True, "ordens": {str(MUSICAS): 6}}))
    (conf / "furinar_biblioteca.json").write_text(json.dumps({
        "favoritas": [chaves[t] for t in FAVORITAS],
        "reproducoes": {chaves[t]: 100 - 4 * i for i, t in enumerate(ORDEM)}}))

    # O servidor de música falso
    srv = RAIZ / "servidor"
    srv.mkdir(exist_ok=True)
    listas = [("road", "Road trip", 48, 10980), ("focus", "Deep focus", 126, 28440), ("rain", "Rainy sunday", 5, 1050),
              ("vinyl", "Vinyl rips", 212, 51200), ("gym", "Leg day", 37, 7920)]
    (srv / "playlists.json").write_text('"playlists":' + json.dumps({"playlist": [
        {"id": i, "name": n, "songCount": q, "duration": d} for i, n, q, d in listas]}))
    dados = {t: (a, al, s) for al, (a, _, _, fs) in ALBUNS.items() for t, s in fs}
    entradas = []
    for titulo in ["Overture for Rain", "Domingo Azul", "Room Service Blues", "Morning Condensation", "Curtain of Foam"]:
        ident = titulo.lower().replace(" ", "-")
        (srv / ident).write_bytes(caminhos[titulo].read_bytes())
        artista, album, segundos = dados[titulo]
        entradas.append({"id": ident, "title": titulo, "artist": artista, "album": album, "duration": segundos,
                         "suffix": "flac", "size": caminhos[titulo].stat().st_size})
    (srv / "rain.json").write_text('"playlist":' + json.dumps({"id": "rain", "name": "Rainy sunday", "entry": entradas}))


main()
