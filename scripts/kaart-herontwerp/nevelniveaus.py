# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy", "colorspacious"]
# ///
"""Experiment 1: hoeveel nevelniveaus zijn op het oog te onderscheiden?

Rekent voor elke partijkleur uit de repetitie de kleur per zekerheidsniveau uit (menging in
Oklab naar een nevelkleur) en meet het kleurverschil (deltaE in Oklab) tussen buurniveaus, en
het verwarringsrisico: hoe dicht een benevelde kleur bij de volle kleur van een andere partij
ligt. Ook na simulatie van kleurenblindheid (colorspacious).
"""
import itertools
import json, os
import sys
from pathlib import Path

import numpy as np
from colorspacious import cspace_convert

repo = Path(sys.argv[1])
pak = repo / "cijfers/repetitie-ps-2027"
partijen = {p["sleutel"]: p["kleur"] for p in json.loads((pak / "10-partijen.json").read_text())["partijen"] if p.get("kleur")}

# de Partijen die in een van de drie momenten de grootste van een Provincie zijn
grootste = set()
bronnen = [pak / m / "20-stand.json" for m in ["21-00-exitpolls", "02-00-tussenstand", "04-00-volledig"]] + [pak / "00-historie.json"]
for bron in bronnen:
    for s in json.loads(bron.read_text())["sets"]:
        if s["onderdeel"].startswith("PV") and s.get("zetels"):
            top = max(s["zetels"].items(), key=lambda kv: kv[1])[0]
            if top in partijen:
                grootste.add(top)


def hex2srgb(h):
    h = h.lstrip("#")
    return np.array([int(h[i : i + 2], 16) / 255 for i in (0, 2, 4)])


def lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def delin(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])


def oklab(srgb):
    lms = M1 @ lin(srgb)
    return M2 @ np.cbrt(lms)


def srgb_van(lab):
    lms = np.linalg.inv(M2) @ lab
    return delin(np.linalg.inv(M1) @ lms**3)


def de(a, b):
    return float(np.linalg.norm(oklab(a) - oklab(b)))


NEUTRAAL = hex2srgb("#3d4654")
ZEE = hex2srgb("#0f2740")
LICHTE_MIST = hex2srgb("#8a94a3")

CVD = {
    "normaal": None,
    "deuteranopie": {"name": "sRGB1+CVD", "cvd_type": "deuteranomaly", "severity": 100},
    "protanopie": {"name": "sRGB1+CVD", "cvd_type": "protanomaly", "severity": 100},
}


def zie(c, cvd):
    return c if cvd is None else np.clip(cspace_convert(c, cvd, "sRGB1"), 0, 1)


def nevel(c, doel, a):
    if isinstance(doel, str) and doel == "sluier":
        # een lichte sluier: lichter met een vaste stap en minder kleur, voor elke tint even sterk
        l, aa, bb = oklab(c)
        return srgb_van(np.array([l + (0.92 - l) * a, aa * (1 - a), bb * (1 - a)]))
    return srgb_van((1 - a) * oklab(c) + a * oklab(doel))


VARIANTEN = {
    # naam: (nevelkleur, menging per niveau van zeker naar onzeker; het laatste niveau is 'geen cijfers' = neutraal)
    "2 niveaus, naar neutraal": (NEUTRAAL, [0.0, 0.5]),
    "3 niveaus, naar neutraal": (NEUTRAAL, [0.0, 0.3, 0.6]),
    "4 niveaus, naar neutraal": (NEUTRAAL, [0.0, 0.22, 0.44, 0.66]),
    "3 niveaus, naar lichte mist": (LICHTE_MIST, [0.0, 0.3, 0.6]),
    "2 niveaus, naar lichte mist": (LICHTE_MIST, [0.0, 0.45]),
    "2 niveaus, sluier 0,35": ("sluier", [0.0, 0.35]),
    "2 niveaus, sluier 0,5": ("sluier", [0.0, 0.5]),
    "3 niveaus, sluier": ("sluier", [0.0, 0.3, 0.6]),
}

DREMPEL = 0.10  # ons criterium voor 'in een oogopslag anders': 5x de JND van 0,02 in deltaEOK

uit = {"grootste_partijen": sorted(grootste), "drempel": DREMPEL, "varianten": {}}
for naam, (doel, mengingen) in VARIANTEN.items():
    rij = {}
    for cvdnaam, cvd in CVD.items():
        buren, verwarring, tegen_neutraal = [], [], []
        for p in sorted(grootste):
            c = hex2srgb(partijen[p])
            niveaus = [zie(nevel(c, doel, a), cvd) for a in mengingen]
            for x, y in itertools.pairwise(niveaus):
                buren.append((de(x, y), p))
            tegen_neutraal.append((de(niveaus[-1], zie(NEUTRAAL, cvd)), p))
            for q in sorted(grootste - {p}):
                vol_q = zie(hex2srgb(partijen[q]), cvd)
                for k, x in enumerate(niveaus[1:], 1):
                    verwarring.append((de(x, vol_q), f"{p} niveau {k} tegen {q} vol"))
        rij[cvdnaam] = {
            "kleinste_stap_tussen_buurniveaus": min(buren),
            "stappen_onder_drempel": sum(1 for d, _ in buren if d < DREMPEL),
            "aantal_stappen": len(buren),
            "onzekerste_niveau_tegen_geen_cijfers": min(tegen_neutraal),
            "kleinste_afstand_benevelde_kleur_tot_andere_partij": min(verwarring),
            "verwarringen_onder_drempel": sum(1 for d, _ in verwarring if d < DREMPEL),
        }
    uit["varianten"][naam] = rij

print(json.dumps(uit, indent=1, default=lambda o: round(o, 3) if isinstance(o, float) else str(o)))
