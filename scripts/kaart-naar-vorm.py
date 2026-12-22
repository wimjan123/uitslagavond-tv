#!/usr/bin/env python3
# /// script
# requires-python = "==3.13.*"
# dependencies = ["mapbox-earcut==2.0.0", "numpy==2.3.5", "pyproj==3.7.2", "shapely==2.1.2"]
# ///
"""Maak de 3D-vormen van de Kaart: rustige Provincies met een naad, een schuine rand en zijwanden.

    uv run --script scripts/kaart-naar-vorm.py [uitvoer]

Leest assets/kaart-2027.json en de buurlanden van Natural Earth (publiek domein), en schrijft
assets/kaartvorm-2027.bin. Zie scripts/kaartbestand.md voor het formaat.
"""

import hashlib
import json
import math
import os
from pathlib import Path
import struct
import sys
import urllib.request

import mapbox_earcut as earcut
import numpy as np
from pyproj import Transformer
from shapely import (
    STRtree,
    distance,
    get_coordinates,
    line_interpolate_point,
    line_locate_point,
    make_valid,
    points,
    transform,
)
from shapely.geometry import MultiPolygon, Polygon, box, shape
from shapely.geometry.polygon import orient
from shapely.ops import unary_union

WORTEL = Path(__file__).resolve().parents[1]
CACHE = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "uitslagavond-tv/kaart"
LANDEN = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_admin_0_countries.geojson"
LANDEN_SHA256 = "239eec57ac17f100a11e2536cffc56752c318b50ae765b0918ff7aab4ce8f255"

NAAD = 260  # halve naad tussen twee Provincies, in meter
ROND = 420  # kleinste straal van een hoek
RAND = 800  # breedte en hoogte van de schuine rand
STAPPEN = 4  # treden waarin de rand rond loopt
KLEIN = 2.5e6  # kleinere eilanden en gaten (m²) vallen weg
GROEF = 110  # halve breedte van een gemeentegrens
OORSPRONG = (155_000, 463_000)  # gelijk aan gedeeld::kaart::OORSPRONG
EENHEID = 12.5  # meter per stap van een coördinaat

BOVEN, RANDVLAK, ZIJ, GROEVEN = range(4)


def vlakken(g):
    return [p for p in getattr(g, "geoms", [g]) if isinstance(p, Polygon) and p.area > 1]


def poly(polygonen):
    return make_valid(unary_union([make_valid(Polygon(p["ringen"][0], p["ringen"][1:])) for p in polygonen]))


def rustig(g, naad, rond, klein):
    """Trek de naad eraf en maak eerst uitstekels en dan inhammen rond."""
    g = g.buffer(-naad).buffer(-rond).buffer(2 * rond).buffer(-rond).simplify(35)
    return MultiPolygon([Polygon(p.exterior, [r for r in p.interiors if Polygon(r).area > klein]) for p in vlakken(g) if p.area > klein])


def driehoeken(p):
    ringen = [np.array(r.coords[:-1]) for r in (p.exterior, *p.interiors)]
    punten = np.concatenate(ringen)
    return punten, earcut.triangulate_float64(punten, np.cumsum([len(r) for r in ringen]).astype(np.uint32)).reshape(-1, 3)


class Vorm:
    """Driehoeken met gedeelde punten. De hoogte telt vanaf de bovenkant (0) naar beneden, in meter."""

    def __init__(self):
        self.index, self.punten, self.normalen, self.hoeken = {}, [], [], []

    def punt(self, x, y, z, normaal):
        sleutel = (round((x - OORSPRONG[0]) / EENHEID), round((y - OORSPRONG[1]) / EENHEID), round(z))
        if sleutel not in self.index:
            self.index[sleutel] = len(self.punten)
            self.punten.append(sleutel)
            self.normalen.append(normaal)
        return self.index[sleutel]

    def erbij(self, punten, normalen):
        i = [self.punt(*p, n) for p, n in zip(punten, normalen)]
        if len(set(i)) == 3:
            self.hoeken.append(i)

    def vlak(self, g, bol=None):
        """Een plat bovenvlak, of met `bol` een rand die de hoogte en de normaal van elk punt geeft."""
        for p in vlakken(g):
            punten, hoeken = driehoeken(p)
            hoogte, normaal = bol(punten) if bol else (np.zeros(len(punten)), np.tile((0.0, 0.0, 1.0), (len(punten), 1)))
            for h in hoeken:
                self.erbij([(*punten[i], hoogte[i]) for i in h], normaal[h])

    def bytes(self):
        p = np.array(self.punten, np.float64).reshape(-1, 3) * [EENHEID, EENHEID, 1]
        h = np.array(self.hoeken, np.int64).reshape(-1, 3)
        # tegen de klok in van buiten: bovenvlak en rand kijken omhoog
        om = np.cross(p[h[:, 1]] - p[h[:, 0]], p[h[:, 2]] - p[h[:, 0]])[:, 2] < -1e-6
        h[om] = h[om][:, ::-1]
        assert len(p) < 65536 and np.abs(np.array(self.punten)[:, :2]).max(initial=0) < 32768
        punten = np.zeros(len(p), dtype=[("p", "<i2", 3), ("n", "i1", 3), ("_", "i1")])
        punten["p"] = self.punten
        punten["n"] = np.round(np.array(self.normalen).reshape(-1, 3) * 127)
        return struct.pack("<II", len(p), h.size) + punten.tobytes() + h.astype("<u2").tobytes()


def randnormalen(g):
    """De richting naar buiten in elk punt van de omtrek: het gemiddelde van de twee randstukken."""
    uit = {}
    for p in map(orient, vlakken(g)):
        for k in (p.exterior, *p.interiors):
            c = np.array(k.coords[:-1])
            stuk = np.roll(c, -1, axis=0) - c
            stuk /= np.maximum(np.linalg.norm(stuk, axis=1, keepdims=True), 1e-9)
            n = np.column_stack((stuk[:, 1], -stuk[:, 0]))
            n += np.roll(n, 1, axis=0)
            n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
            uit.update(zip(map(tuple, c), n))
    return uit


def rand_en_zij(g, rand):
    r, z = Vorm(), Vorm()
    omtrek, normalen = g.boundary, randnormalen(g)

    def bol(punten):
        """Een kwartcirkel: hoogte en normaal volgen uit de afstand tot de omtrek."""
        p = points(punten)
        d = distance(p, omtrek)
        hoek = np.arccos(np.clip(1 - d / rand, 0, 1))
        naar = get_coordinates(line_interpolate_point(omtrek, line_locate_point(omtrek, p))) - punten
        buiten = np.array([n / max(np.linalg.norm(n), 1e-9) if a > 1 else normalen.get(tuple(q), (0, 0)) for n, a, q in zip(naar, d, punten)])
        return -rand * (1 - np.sin(hoek)), np.column_stack((buiten * np.cos(hoek)[:, None], np.sin(hoek)))

    treden = [g.buffer(-rand * (1 - math.cos(math.pi / 2 * k / STAPPEN)), quad_segs=4) if k else g for k in range(STAPPEN + 1)]
    for buiten, binnen in zip(treden, treden[1:]):
        r.vlak(buiten.difference(binnen), bol)
    voet = -rand - 1000  # een merkteken: de Renderer zet de voet op de vloer
    for p in map(orient, vlakken(g)):
        for k in (p.exterior, *p.interiors):
            c = list(k.coords)
            for a, b in zip(c, c[1:]):
                na, nb = ((*normalen[q], 0) for q in (a, b))
                z.erbij([(*a, voet), (*b, voet), (*b, -rand)], (na, nb, nb))
                z.erbij([(*a, voet), (*b, -rand), (*a, -rand)], (na, nb, na))
    return r, z, treden[-1]


def haal_landen():
    pad = CACHE / "ne_10m_admin_0_countries-5.1.2.geojson"
    if not pad.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(LANDEN, timeout=60) as r:
            pad.write_bytes(r.read())
    if (som := hashlib.sha256(pad.read_bytes()).hexdigest()) != LANDEN_SHA256:
        raise ValueError(f"{pad} wijkt af van de vastgelegde versie (SHA-256 {som})")
    return json.loads(pad.read_text())["features"]


def main(uitvoer):
    kaart = json.loads((WORTEL / "assets/kaart-2027.json").read_text())
    provincies = {p["code"]: poly(p["polygonen"]) for p in kaart["provincies"]}
    gemeenten = {}
    for g in kaart["gemeenten"]:
        gemeenten.setdefault(g["provincie"], []).append((g["code"], poly(g["polygonen"])))
    stukken = []
    for code, land in provincies.items():
        omtrek = rustig(land, NAAD, ROND, KLEIN)
        rand, zij, top = rand_en_zij(omtrek, RAND)
        delen = [[g, d.intersection(top)] for g, d in gemeenten[code]]
        # waar de ronde omtrek net buiten het land valt, hoort het randje bij de dichtstbijzijnde gemeente
        boom = STRtree([d for _, d in gemeenten[code]])
        for rest in vlakken(make_valid(top.difference(unary_union([d for _, d in delen])))):
            i = boom.nearest(rest)
            delen[i][1] = unary_union([delen[i][1], rest])
        for g, d in delen:
            v = Vorm()
            v.vlak(d)
            stukken.append((g, BOVEN, v))
        grenzen = unary_union([d.boundary for _, d in gemeenten[code]]).simplify(90).buffer(GROEF, cap_style=2, quad_segs=1)
        groef = Vorm()
        groef.vlak(MultiPolygon([p for p in vlakken(grenzen.intersection(land.buffer(-NAAD - RAND - 300)).simplify(25)) if p.area > 2e5]))
        stukken += [(code, RANDVLAK, rand), (code, ZIJ, zij), (code, GROEVEN, groef)]
        print(code, "oppervlak", round(omtrek.area / land.area, 3), "driehoeken", [len(v.hoeken) for v in (rand, zij, groef)])

    naar_rd = Transformer.from_crs(4326, 28992, always_xy=True).transform
    x0, y0, x1, y1 = kaart["bbox"]
    kader = box(x0 - 190e3, y0 - 120e3, x1 + 240e3, y1 + 90e3)
    landen = [make_valid(shape(f["geometry"]).intersection(box(-3, 47, 13, 56))) for f in haal_landen() if f["properties"]["ADM0_A3"] in ("BEL", "DEU", "FRA", "LUX")]
    buren = unary_union([transform(land, lambda p: np.column_stack(naar_rd(p[:, 0], p[:, 1]))) for land in landen]).intersection(kader)
    buren = rustig(make_valid(buren.difference(unary_union(list(provincies.values())).buffer(900))), 0, 700, 2e7)
    rand, _, top = rand_en_zij(buren, 700)
    boven = Vorm()
    boven.vlak(top)
    stukken += [("BUREN", BOVEN, boven), ("BUREN", RANDVLAK, rand)]

    uit = b"KV01" + struct.pack("<I", len(stukken))
    for naam, soort, v in stukken:
        uit += naam.encode().ljust(7, b"\0") + bytes([soort]) + v.bytes()
    uitvoer.write_bytes(uit)
    print(uitvoer, len(uit), "bytes", hashlib.sha256(uit).hexdigest()[:16])


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else WORTEL / "assets/kaartvorm-2027.bin")
