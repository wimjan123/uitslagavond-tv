# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy"]
# ///
"""Experiment 4 (rekendeel): contrast van labeltekst tegen wat eronder ligt, per labelstijl, in
het slechtste geval over alle vlakkleuren (partijkleuren, met en zonder sluier, en de schalen).
De Renderer mengt lineair: een plaatje of gloed in Vlak met dekking a over een vlakkleur."""
import json, os, sys
from pathlib import Path
import numpy as np
repo = Path(sys.argv[1])
partijen = [p["kleur"] for p in json.loads((repo / "cijfers/repetitie-ps-2027/10-partijen.json").read_text())["partijen"] if p.get("kleur")]
def srgb(h): h=h.lstrip("#"); return np.array([int(h[i:i+2],16)/255 for i in (0,2,4)])
def lin(c): return np.where(c<=0.04045,c/12.92,((c+0.055)/1.055)**2.4)
M1=np.array([[0.4122214708,0.5363325363,0.0514459929],[0.2119034982,0.6806995451,0.1073969566],[0.0883024619,0.2817188376,0.6299787005]])
M2=np.array([[0.2104542553,0.7936177850,-0.0040720468],[1.9779984951,-2.4285922050,0.4505937099],[0.0259040371,0.7827717662,-0.8086757660]])
def ok(l): return M2@np.cbrt(np.maximum(M1@l,0))
def ok_inv(o): return np.linalg.inv(M1)@((np.linalg.inv(M2)@o)**3)
def sluier(l, m=0.5):
    o = ok(l); return np.maximum(ok_inv(np.array([o[0]+(0.92-o[0])*m, o[1]*(1-m), o[2]*(1-m)])), 0)
def Y(l): return float(0.2126*l[0]+0.7152*l[1]+0.0722*l[2])
def wcag(a, b): ya, yb = Y(a), Y(b); return (max(ya,yb)+0.05)/(min(ya,yb)+0.05)
vlak = lin(srgb("#070b14"))
teksten = {"naam (Hoofd #ffffff)": "#ffffff", "waarde (Accent #ffc94d)": "#ffc94d", "voorbehoud (Tekst #c9d2e0)": "#c9d2e0"}
vlakken = [lin(srgb(k)) for k in partijen + ["#d9dce3", "#2fa84f", "#d8343a"]]
vlakken += [sluier(v) for v in vlakken]
stijlen = {"blok (Vlak 92%)": 0.92, "gloed (Vlak 72% onder de tekst)": 0.72, "schaduw (geen vlak)": 0.0}
uit = {}
for s, a in stijlen.items():
    rij = {}
    for t, k in teksten.items():
        tl = lin(srgb(k))
        rij[t] = round(min(wcag(tl, a*vlak + (1-a)*v) for v in vlakken), 2)
    uit[s] = rij
    print(s, rij)
json.dump(uit, open(os.path.join(os.environ.get("KAART_ONTWERP", "/tmp/kaart-herontwerp"), "labelcontrast.json"),"w"), indent=1)

# welke dekking haalt 4,5:1 voor alle drie de teksten?
for a in np.arange(0.70, 0.99, 0.02):
    m = min(min(wcag(lin(srgb(k)), a*vlak + (1-a)*v) for v in vlakken) for k in teksten.values())
    if m >= 4.5:
        print(f"kleinste dekking voor 4,5:1 bij alle teksten: {a:.2f} (slechtste {m:.2f}:1)")
        uit["kleinste_dekking_voor_4_5"] = round(float(a), 2)
        break
json.dump(uit, open(os.path.join(os.environ.get("KAART_ONTWERP", "/tmp/kaart-herontwerp"), "labelcontrast.json"),"w"), indent=1)
