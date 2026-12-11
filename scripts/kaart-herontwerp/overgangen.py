# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy"]
# ///
"""Experiment 5: kleurovergangen lineair (RGB) tegenover Oklab. Voor elk paar partijkleuren dat
op de avond van grootste partij kan wisselen: hoe diep zakken kleurkracht (chroma) en lichtheid
halverwege onder de rechte lijn tussen begin en eind. Een diepe zak is een modderige of grauwe
tussenkleur."""
import itertools, json, os, sys
from pathlib import Path
import numpy as np
repo = Path(sys.argv[1])
pak = repo / "cijfers/repetitie-ps-2027"
partijen = {p["sleutel"]: p["kleur"] for p in json.loads((pak / "10-partijen.json").read_text())["partijen"] if p.get("kleur")}
grootste = set()
for bron in [pak / m / "20-stand.json" for m in ["21-00-exitpolls", "02-00-tussenstand", "04-00-volledig"]] + [pak / "00-historie.json"]:
    for s in json.loads(bron.read_text())["sets"]:
        if s["onderdeel"].startswith("PV") and s.get("zetels"):
            t = max(s["zetels"].items(), key=lambda kv: kv[1])[0]
            if t in partijen: grootste.add(t)
def srgb(h): h=h.lstrip("#"); return np.array([int(h[i:i+2],16)/255 for i in (0,2,4)])
def lin(c): return np.where(c<=0.04045,c/12.92,((c+0.055)/1.055)**2.4)
M1=np.array([[0.4122214708,0.5363325363,0.0514459929],[0.2119034982,0.6806995451,0.1073969566],[0.0883024619,0.2817188376,0.6299787005]])
M2=np.array([[0.2104542553,0.7936177850,-0.0040720468],[1.9779984951,-2.4285922050,0.4505937099],[0.0259040371,0.7827717662,-0.8086757660]])
def ok(l): return M2@np.cbrt(np.maximum(M1@l,0))
def ok_inv(o): return np.linalg.inv(M1)@((np.linalg.inv(M2)@o)**3)
def zak(a, b, in_oklab):
    la, lb = lin(srgb(a)), lin(srgb(b))
    oa, ob = ok(la), ok(lb)
    slechtst = (0.0, 0.0)
    for t in np.linspace(0, 1, 41):
        o = (1-t)*oa + t*ob if in_oklab else ok((1-t)*la + t*lb)
        rechte = (1-t)*oa + t*ob
        c, cr = np.hypot(o[1], o[2]), np.hypot(rechte[1], rechte[2])
        # chroma onder de lijn tussen de chroma van begin en eind
        cl = (1-t)*np.hypot(oa[1],oa[2]) + t*np.hypot(ob[1],ob[2])
        ll = (1-t)*oa[0] + t*ob[0]
        slechtst = (max(slechtst[0], cl - c), max(slechtst[1], ll - o[0]))
    return slechtst
uit = {}
for a, b in itertools.combinations(sorted(grootste), 2):
    rij = {}
    for naam, k in (("lineair", False), ("oklab", True)):
        c, l = zak(partijen[a], partijen[b], k)
        rij[naam] = {"chroma_zak": round(float(c), 3), "lichtheid_zak": round(float(l), 3)}
    uit[f"{a}-{b}"] = rij
for naam in ("lineair", "oklab"):
    cz = [v[naam]["chroma_zak"] for v in uit.values()]
    lz = [v[naam]["lichtheid_zak"] for v in uit.values()]
    print(f"{naam:8} chroma-zak gemiddeld {np.mean(cz):.3f} grootst {max(cz):.3f} | lichtheid-zak gemiddeld {np.mean(lz):.3f} grootst {max(lz):.3f}")
erg = sorted(uit.items(), key=lambda kv: -kv[1]["lineair"]["chroma_zak"])[:5]
for k, v in erg: print("  ", k, v)
json.dump(uit, open(os.path.join(os.environ.get("KAART_ONTWERP", "/tmp/kaart-herontwerp"), "overgangen.json"), "w"), indent=1)
