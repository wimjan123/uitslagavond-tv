#!/usr/bin/env python3
"""Verbetert de referenties van een Studiopakket met beelden van de camera zelf.

De afstanden komen uit een model van de studio, en dat klopt nooit precies. Rijdt de camera, dan
past het beeld daardoor steeds minder goed. Dit script zoekt de afstanden waarbij alle beelden samen
het best passen. Punten die in andere beelden nooit kloppen, zoals een gast in het referentiebeeld,
gaan eruit.

    ls beelden/*.jpg | cargo run --release -p tracking --example waarneem -- <pakket> <a,b> w.json
    python3 scripts/ijk-referentie.py w.json <pakket> <a,b> <nieuwe map>

Gebruik beelden van verschillende momenten, waarin de camera zo veel mogelijk verschillend staat. De
stand van de referenties blijft zoals hij is, dus die moet al kloppen.

Doe dit één keer, vanuit het model. De fout in pixels die dit script meldt bewijst niet dat het beter
is: controleer met `teken` iets op de voorgrond dat niet meetelt, zoals de rand van een tafel.

Nodig: NumPy, SciPy en Pillow.
"""

import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.spatial.transform import Rotation

w = json.loads(Path(sys.argv[1]).read_text())
pakket, namen, uit = Path(sys.argv[2]), sys.argv[3].split(","), Path(sys.argv[4])
studio = json.loads((pakket / "studio.json").read_text())
refs = [next(r for r in studio["referenties"] if r["naam"] == n) for n in namen]
MAX_BEELDEN = 220
beelden = w["beelden"][:: math.ceil(len(w["beelden"]) / MAX_BEELDEN)]

assen = lambda k: np.array(k["assen"]).T  # kolommen zijn de assen van de camera
# de camera's van de beelden, en daarachter die van de referenties
alle = [b["kijk"] for b in beelden] + [r["kijk"] for r in w["referenties"]]
F, S = len(beelden), len(alle)
R = np.array([assen(k) for k in alle])
P = np.array([k["positie"] for k in alle])
half = np.array([k["half"] for k in alle])
punten = np.array(w["punten"])
N = len(punten)
van = punten[:, 0].astype(int)
maten = np.array([r["maat"] for r in w["referenties"]])[van]
f = np.concatenate([[i] * len(b["punten"]) for i, b in enumerate(beelden)]).astype(int)
alles = np.array([p for b in beelden for p in b["punten"]])
n, px = alles[:, 0].astype(int), alles[:, 1:]
VB, VH = 1920, 1080
diep0 = -np.einsum("nji,nj->ni", R[F + van], punten[:, 3:6] - P[F + van])[:, 2]
SIG = 0.3  # pixels
GRENS = 0.8
K = 7 * S + N


def fouten(x):
    c = x[: 7 * S].reshape(S, 7)
    r = R @ Rotation.from_rotvec(c[:, :3]).as_matrix()
    p, h = P + c[:, 3:6], half * np.exp(c[:, 6])
    s = F + van
    hoog = maten[:, 1] / 2
    straal = np.c_[(punten[:, 1] - maten[:, 0] / 2) / hoog * h[s], -(punten[:, 2] - hoog) / hoog * h[s], -np.ones(N)]
    wereld = p[s] + np.einsum("nij,nj->ni", r[s], straal * (diep0 * np.exp(x[7 * S :]))[:, None])
    q = np.einsum("nji,nj->ni", r[f], wereld[n] - p[f])
    schaal = VH / 2 / h[f]
    return np.c_[VB / 2 - schaal * q[:, 0] / q[:, 2] - px[:, 0], VH / 2 + schaal * q[:, 1] / q[:, 2] - px[:, 1]], wereld


# Zonder bewijs blijft een punt op de afstand uit het model. De referenties staan vast: bijna alle
# punten liggen op de achterwand, dus een fout in plek, zoom en afstand heft elkaar daar op. Het beeld
# lijkt dan beter te passen, terwijl alles op de voorgrond van zijn plek schuift.
vast = np.zeros(K)
vast[7 * S :] = 1 / 0.08**2
vast[7 * F : 7 * S] = 1e10


def stelsel(x):
    """Afgeleiden met kleine stapjes: een waarneming hangt af van haar beeld, haar punt en de
    referentie van dat punt."""
    e, _ = fouten(x)
    maat = np.linalg.norm(e, axis=1)
    g = 1 / (1 + (maat / GRENS) ** 2) ** 2 / SIG**2
    plek, kolom = [], []

    def neem(waar, h):
        plek.append(waar), kolom.append((fouten(x + h * 1e-6)[0] - e) / 1e-6)

    for k in range(7):
        h = np.zeros(K)
        h[np.arange(F) * 7 + k] = 1
        neem(7 * f + k, h)
        h = np.zeros(K)
        h[(F + np.arange(S - F)) * 7 + k] = 1
        neem(7 * (F + van[n]) + k, h)
    h = np.zeros(K)
    h[7 * S :] = 1
    neem(7 * S + n, h)
    a, r = np.zeros((K, K)), np.zeros(K)
    for i in range(15):
        np.add.at(r, plek[i], -g * (kolom[i] * e).sum(1))
        for j in range(15):
            np.add.at(a, (plek[i], plek[j]), g * (kolom[i] * kolom[j]).sum(1))
    kosten = (GRENS**2 / SIG**2 * (1 - 1 / (1 + (maat / GRENS) ** 2))).sum() + (vast * x * x).sum()
    return a + np.diag(vast), r - vast * x, kosten


x, demp = np.zeros(K), 1e-3
voor = np.linalg.norm(fouten(x)[0], axis=1)
a, r, kosten = stelsel(x)
for _ in range(60):
    stap = np.linalg.solve(a + demp * np.diag(np.diag(a)) + 1e-9 * np.eye(K), r)
    nieuw = stelsel(x + stap)
    if nieuw[2] < kosten:
        klaar = kosten - nieuw[2] < 1e-4 * kosten
        x, (a, r, kosten), demp = x + stap, nieuw, demp * 0.3
        if klaar:
            break
    else:
        demp *= 5
        if demp > 1e6:
            break
e, _ = fouten(x)
na = np.linalg.norm(e, axis=1)
goed = np.bincount(n[na < 1.2], minlength=N)
gevonden = np.bincount(n, minlength=N)
d = np.exp(x[7 * S :])
houden = (goed >= 4) & (goed > 0.5 * gevonden)
print(f"{F} beelden, {len(f)} waarnemingen, {N} punten waarvan {houden.sum()} betrouwbaar")
print(f"fout midden {np.median(voor):.2f} -> {np.median(na):.2f} px, 75% {np.quantile(voor, .75):.2f} -> {np.quantile(na, .75):.2f} px")
print(f"afstand gecorrigeerd: spreiding {np.std(np.log(d[houden])) * 100:.1f}%")

uit.mkdir(parents=True, exist_ok=True)
stap_m = studio["diepte_stap_m"]
for i, ref in enumerate(refs):
    kaart = np.array(Image.open(pakket / ref["diepte"]))
    H, B = kaart.shape
    yy, xx = np.mgrid[0:H, 0:B]
    som, gewicht, weg = np.zeros((H, B)), np.full((H, B), 1e-3), np.zeros((H, B), bool)
    for k in np.flatnonzero(van == i):
        x0, y0 = punten[k, 1:3]
        vak = np.s_[int(max(0, y0 - 60)) : int(min(H, y0 + 60)), int(max(0, x0 - 60)) : int(min(B, x0 + 60))]
        afstand2 = (xx[vak] - x0) ** 2 + (yy[vak] - y0) ** 2
        if not houden[k]:
            weg[vak] |= afstand2 < 4.0**2
            continue
        # het hele stukje rond een punt krijgt zijn afstand; verder weg telt hij minder
        g = np.exp(-afstand2 / (2 * 9.0**2)) * (np.abs(kaart[vak] * stap_m - diep0[k]) < 0.06 * diep0[k])
        som[vak] += g * np.log(d[k])
        gewicht[vak] += g
    nieuw = np.where((kaart > 0) & ~weg, np.clip(np.rint(kaart * np.exp(som / gewicht)), 1, 65535), 0).astype(np.uint16)
    Image.fromarray(nieuw).save(uit / ref["diepte"])
(uit / "studio.json").write_text(json.dumps(studio, ensure_ascii=False, indent=1) + "\n")
