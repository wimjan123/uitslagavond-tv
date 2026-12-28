"""Controleer alle PNG's, maak een contactblad en 50Hz-video, meet de laatste halve seconde en de Golf."""

import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


def golffout(map, stoelen, pixels):
    doel = np.array([list(bytes.fromhex(i["kleur"][1:])) for i in stoelen])
    voor = np.median(pixels[10:25], axis=0)
    eind = np.median(pixels[-20:], axis=0)
    verschil = voor - eind
    # Deel van de sprong in de richting van de oude kleur, ten opzichte van de rustige eindsituatie.
    rest = ((pixels - eind) * verschil).sum(axis=2) / np.maximum((verschil**2).sum(axis=1), 1)
    n = len(stoelen)
    klaar = np.ceil(25 + 50 * (0.75 * np.arange(n) / (n - 1) + 0.25) - 1e-6).astype(int)
    duur = [int(np.cumprod(rest[t:, i] > 0.05).sum()) for i, t in enumerate(klaar)]
    afwijking = eind - doel
    meting = [
        dict(
            **s,
            gemeten=eind[i].tolist(),
            afwijking=afwijking[i].tolist(),
            klaar=int(klaar[i]),
            oude_kleur_beelden=duur[i],
            rest=rest[klaar[i] :, i].tolist(),
        )
        for i, s in enumerate(stoelen)
    ]
    (map / "kleuren.json").write_text(json.dumps(meting))
    return {
        "mae_rgb": float(np.mean(abs(afwijking))),
        "max_rgb": float(abs(afwijking).max()),
        "p95_rgb": float(np.percentile(abs(afwijking), 95)),
        "rest_verdeling": np.bincount(duur).tolist(),
        "rest_max": max(duur),
        "mediaan_per_kleur": {
            k: np.median([s["gemeten"] for s in meting if s["kleur"] == k], axis=0).tolist()
            for k in sorted({s["kleur"] for s in meting})
        },
    }


def controleer(map):
    rapport = json.loads((map / "rapport.json").read_text())
    n = rapport["beelden"]
    golf = rapport["proef"] == "kleurgolf"
    if golf:
        stoelen = json.loads((map / "stoelen.json").read_text())
        x, y = np.rint([i["xy"] for i in stoelen]).astype(int).T
        # Twee vlakken naast het wapen, onder de bovenrand van de rugleuning.
        xx = x[:, None] + np.tile([-7, -6, -5, -4, 4, 5, 6, 7], 5)
        yy = y[:, None] + np.repeat(np.arange(-5, 0), 8)
    blad = Image.new("RGB", (4 * 384, 3 * 240))
    pen = ImageDraw.Draw(blad)
    keus = [0, 24, 25, 26, *np.linspace(27, n - 51, 6, dtype=int), n - 25, n - 1]
    if rapport["proef"] == "knip":
        keus = [0, 24, 25, 26, 27, 28, 29, 30, 35, 40, 50, n - 1]
    pixels, rust = [], []
    tribune = []
    vorig = None
    cmd = [
        "ffmpeg",
        "-v",
        "error",
        "-nostdin",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        "1920x1080",
        "-r",
        "50",
        "-i",
        "-",
        "-c:v",
        "libx264",
        "-threads",
        "4",
        "-preset",
        "veryfast",
        "-crf",
        "15",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        "-y",
        str(map / "reeks.mp4"),
    ]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as video:
        for i in range(n):
            im = Image.open(map / f"{i:04}.png").convert("RGB")
            if im.size != (1920, 1080):
                raise ValueError(f"{i}: {im.size}")
            video.stdin.write(im.tobytes())
            if i in keus:
                for j, index in enumerate(keus):
                    if i == index:
                        plek = (j % 4 * 384, j // 4 * 240)
                        blad.paste(im.resize((384, 216), Image.Resampling.LANCZOS), plek)
                        pen.text((plek[0] + 4, plek[1] + 218), str(i))
            a = np.asarray(im)
            if golf:
                pixels.append(np.median(a[yy, xx], axis=1))
                if 25 <= i <= 75:
                    tribune.append(a[150:295, 560:1360].astype(np.int16))
            if i >= n - 26:
                if vorig is not None:
                    d = np.abs(a.astype(np.int16) - vorig)
                    rust.append([float(d.mean()), float(100 * np.mean(d.max(2) > 8)), int(d.max())])
                vorig = a
        video.stdin.close()
        if video.wait():
            raise SystemExit("ffmpeg mislukt")
    blad.save(map / "contact.png")
    resultaat = {
        "rust_mae": float(np.mean(np.array(rust)[:, 0])),
        "rust_boven_8_pct": float(np.mean(np.array(rust)[:, 1])),
        "rust_max": int(np.max(np.array(rust)[:, 2])),
    }
    if golf:
        resultaat.update(golffout(map, stoelen, np.asarray(pixels)))
        resultaat["tribune_mae"] = float(np.mean(abs(np.diff(tribune, axis=0))))
    print(map.name, resultaat, flush=True)
    (map / "beeld.json").write_text(json.dumps(resultaat, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mappen", nargs="+", type=Path)
    for map in parser.parse_args().mappen:
        controleer(map)
