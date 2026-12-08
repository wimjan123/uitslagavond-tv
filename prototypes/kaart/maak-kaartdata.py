# PROTOTYPE (wegwerp, ticket #40): maakt kaartdata.js voor prototypes/kaart/index.html.
# Bron: CBS Gebiedsindelingen via PDOK, (c) Kadaster / CBS, CC BY 4.0, vereenvoudigd.
# Draaien: uv run --with shapely --with requests python prototypes/kaart/maak-kaartdata.py [cachemap]
import json
import os
import sys

import requests
import shapely
from shapely.geometry import shape, mapping

API = "https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections/{}/items"
CRS = "http://www.opengis.net/def/crs/EPSG/0/28992"
CACHE = sys.argv[1] if len(sys.argv) > 1 else "/tmp/kaartdata-40"
UIT = os.path.join(os.path.dirname(__file__), "kaartdata.js")
TOL_GEMEENTE = 25  # Renderer-niveau uit onderzoek #32


def haal(collectie, jaar):
    pad = os.path.join(CACHE, f"{collectie}-{jaar}.json")
    if os.path.exists(pad):
        return json.load(open(pad))
    os.makedirs(CACHE, exist_ok=True)
    url = API.format(collectie)
    params = {"f": "json", "limit": 1000, "jaarcode": jaar, "crs": CRS}
    feats = []
    while url:
        r = requests.get(url, params=params, timeout=300)
        r.raise_for_status()
        d = r.json()
        feats += d["features"]
        url = next((l["href"] for l in d["links"] if l["rel"] == "next"), None)
        params = None
    json.dump(feats, open(pad, "w"))
    return feats


gem = haal("gemeente_niet_gegeneraliseerd", 2025)
prov = haal("provincie_gegeneraliseerd", 2025)
print(len(gem), "gemeenten,", len(prov), "provincies")

# 2027: Wijdemeren (GM1696) gaat op in Hilversum (GM0402)
geoms = {f["properties"]["statcode"]: shape(f["geometry"]) for f in gem}
namen = {f["properties"]["statcode"]: f["properties"]["statnaam"] for f in gem}
geoms["GM0402"] = shapely.union(geoms["GM0402"], geoms.pop("GM1696"))
namen.pop("GM1696")
codes = sorted(geoms)
print(len(codes), "gemeenten in 2027")

simpel = shapely.coverage_simplify([geoms[c] for c in codes], TOL_GEMEENTE)

provgeoms = [(f["properties"]["statcode"], f["properties"]["statnaam"], shape(f["geometry"])) for f in prov]


def provincie_van(g):
    p = g.representative_point()
    best = min(provgeoms, key=lambda pv: pv[2].distance(p))
    return best[0]


def ringen(g):
    # MultiPolygon -> [[buitenring, gat, ...], ...] met hele meters
    polys = list(g.geoms) if g.geom_type == "MultiPolygon" else [g]
    uit = []
    for p in polys:
        if p.area < 20000:  # zandplaatjes kleiner dan 2 ha weg
            continue
        rs = [p.exterior] + list(p.interiors)
        uit.append([[[round(x), round(y)] for x, y in list(r.coords)[:-1]] for r in rs])
    return uit


gemeenten = []
for c, g in zip(codes, simpel):
    lp = g.representative_point()
    gemeenten.append({
        "code": c, "naam": namen[c], "pv": provincie_van(geoms[c]),
        "lp": [round(lp.x), round(lp.y)], "r": ringen(g),
    })

# Provincies samengevoegd uit de vereenvoudigde gemeenten, zodat grenzen exact samenvallen
provincies = []
for pc, pn, _ in sorted(provgeoms):
    delen = [g for c, g in zip(codes, simpel) if next(x for x in gemeenten if x["code"] == c)["pv"] == pc]
    u = shapely.union_all(delen)
    lp = u.representative_point()
    minx, miny, maxx, maxy = u.bounds
    provincies.append({
        "code": pc, "naam": pn, "lp": [round(lp.x), round(lp.y)],
        "bbox": [round(minx), round(miny), round(maxx), round(maxy)], "r": ringen(u),
    })
    print(pc, pn, len(delen), "gemeenten")

n = sum(len(r) for g in gemeenten for d in g["r"] for r in d)
print("vertices gemeenten:", n)
with open(UIT, "w") as f:
    f.write("// PROTOTYPE kaartdata (ticket #40). (c) Kadaster / CBS, CC BY 4.0, vereenvoudigd (coverage_simplify 25).\n")
    f.write("// 2027-indeling: Wijdemeren samengevoegd met Hilversum. Gemaakt door maak-kaartdata.py.\n")
    f.write("window.KAARTDATA = ")
    json.dump({"gemeenten": gemeenten, "provincies": provincies}, f, separators=(",", ":"))
    f.write(";\n")
print("geschreven:", UIT, os.path.getsize(UIT) // 1024, "kB")
