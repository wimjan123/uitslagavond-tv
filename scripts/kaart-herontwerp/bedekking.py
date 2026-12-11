# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy", "pillow", "scipy"]
# ///
"""Experiment 4 (beeldmeting): hoeveel van het land de labels afdekken, en hoe groot het land in
beeld is. Land: wat niet de zee is (de legenda bovenin telt niet). Afgedekt: pixels van het land
die met labels anders zijn dan zonder labels (nieuw), of de donkere labelplaatjes (variant B)."""
import json, os, sys
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage
W = Path(os.environ.get("KAART_ONTWERP", "/tmp/kaart-herontwerp"))
ZEE = np.array([15, 39, 64])
def laad(p): return np.asarray(Image.open(p).convert("RGB")).astype(int)
def land(b):
    m = np.abs(b - ZEE).max(axis=2) > 10
    m[:115] = False  # de legenda
    return m
uit = {}
# nieuw: met en zonder labels
for naam in ["nl-0200", "utrecht-0400"]:
    for var in sorted([W / "na"] + [p for p in (W / "var").glob("labels-*")]):
        a, z = var / "beelden" / f"{naam}.png", W / "na" / "beelden" / f"{naam}-zonder-labels.png"
        if not a.exists() or not z.exists(): continue
        A, Z = laad(a), laad(z)
        L = land(Z)
        anders = (np.abs(A - Z).max(axis=2) > 12) & L
        uit[f"{var.name}/{naam}"] = {"land_px": int(L.sum()), "afgedekt_deel": round(float(anders.sum() / L.sum()), 4)}
# variant B: dezelfde meting, met en zonder labels uit de oude Renderer
for naam in ["nl-0200", "utrecht-0400"]:
    a, z = W / "voor" / "beelden" / f"{naam}.png", W / "voor" / "beelden" / f"{naam}-zonder-labels.png"
    A, Z = laad(a), laad(z)
    L = land(Z)
    anders = (np.abs(A - Z).max(axis=2) > 12) & L
    uit[f"voor/{naam}"] = {"land_px": int(L.sum()), "afgedekt_deel": round(float(anders.sum() / L.sum()), 4)}
for k, v in uit.items(): print(f"{k:34} land {v['land_px']:>8} px  afgedekt {v['afgedekt_deel']*100:5.1f}%")
json.dump(uit, open(W / "bedekking.json", "w"), indent=1)
