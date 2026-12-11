# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy"]
# ///
"""Experiment 2: hoe ver dimmen? Een gedimde Provincie moet donkerder zijn dan elke gekozen
Provincie (ook een zonder cijfers, neutraal) en lichter dan de zee, zodat het land blijft."""
import json, os, sys
from pathlib import Path
import numpy as np
repo = Path(sys.argv[1])
partijen = [p["kleur"] for p in json.loads((repo / "cijfers/repetitie-ps-2027/10-partijen.json").read_text())["partijen"] if p.get("kleur")]
stijl = {"neutraal": "#3d4654", "binnen": "#d9dce3", "winst": "#2fa84f", "verlies": "#d8343a", "zee": "#0f2740"}
def srgb(h): h=h.lstrip("#"); return np.array([int(h[i:i+2],16)/255 for i in (0,2,4)])
def lin(c): return np.where(c<=0.04045,c/12.92,((c+0.055)/1.055)**2.4)
M1=np.array([[0.4122214708,0.5363325363,0.0514459929],[0.2119034982,0.6806995451,0.1073969566],[0.0883024619,0.2817188376,0.6299787005]])
M2=np.array([[0.2104542553,0.7936177850,-0.0040720468],[1.9779984951,-2.4285922050,0.4505937099],[0.0259040371,0.7827717662,-0.8086757660]])
def L(c): return (M2@np.cbrt(M1@lin(c)))[0]
zee = L(srgb(stijl["zee"]))
# zonder cijfers: neutraal een kwart naar de zee (lineair), zoals de Kaart rekent
neutraal_lin = lin(srgb(stijl["neutraal"]))*0.75 + lin(srgb(stijl["zee"]))*0.25
leeg = (M2@np.cbrt(M1@neutraal_lin))[0]
kleuren = partijen + [stijl[k] for k in ("binnen","winst","verlies")]
Ls = [L(srgb(k)) for k in kleuren]
focus_min = min([leeg] + Ls)
print(f"zee L={zee:.3f}  gekozen zonder cijfers L={leeg:.3f}  donkerste partijkleur L={min(Ls):.3f}  lichtste L={max(Ls):.3f}")
uit = {}
for naam, f in {
    "vermenigvuldig 0.45 (eerste poging)": lambda l: l*0.45,
    "vermenigvuldig 0.35": lambda l: l*0.35,
    "naar de zee, k=0.25": lambda l: zee+(l-zee)*0.25,
    "naar de zee, k=0.15": lambda l: zee+(l-zee)*0.15,
    "naar de zee, k=0.10": lambda l: zee+(l-zee)*0.10,
}.items():
    d = [f(l) for l in Ls]
    marge = focus_min - max(d)
    boven_zee = min(d) - zee
    uit[naam] = {"lichtste_gedimd": max(d), "donkerste_gedimd": min(d), "marge_tot_gekozen": marge, "boven_de_zee": boven_zee}
    print(f"{naam:38} gedimd L {min(d):.3f}..{max(d):.3f} | marge tot donkerste gekozen {marge:+.3f} | boven zee {boven_zee:+.3f}")
json.dump({"zee": zee, "gekozen_zonder_cijfers": leeg, "focus_min": focus_min, "varianten": uit}, open(os.path.join(os.environ.get("KAART_ONTWERP", "/tmp/kaart-herontwerp"), "dimmen.json"),"w"), indent=1)
