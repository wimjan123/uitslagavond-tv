# /// script
# requires-python = "==3.13.*"
# dependencies = ["shapely==2.1.2", "numpy==2.3.5", "openpyxl==3.1.5", "et-xmlfile==2.0.0"]
# ///
"""Bouw het gedeelde RD-kaartbestand voor 2027. Zie kaartbestand.md."""

import argparse
from contextlib import suppress
from hashlib import sha256
import json
import os
from pathlib import Path
from shutil import copyfileobj
from tempfile import NamedTemporaryFile
from urllib.parse import urlencode
from urllib.request import urlopen

from openpyxl import load_workbook
import shapely
from shapely.geometry import shape


REPO = Path(__file__).resolve().parents[1]
BRONJAAR = 2025
DOELJAAR = 2027
GEOMETRIE_URL = (
    "https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections/"
    "gemeente_niet_gegeneraliseerd/items?"
    + urlencode({"f": "json", "limit": 1000, "jaarcode": BRONJAAR,
                 "crs": "http://www.opengis.net/def/crs/EPSG/0/28992"})
)
INDELING_URL = (
    "https://www.cbs.nl/-/media/cbs/onze-diensten/methoden/classificaties/"
    "overig/gemeenten-alfabetisch-2027.xlsx"
)
GEOMETRIE_SHA256 = "751b40bbc91c9e06e736dca4c5954a23f478163dc37825e1cbbaaec572aa6b9b"
INDELING_SHA256 = "0689767414046cdc3743af991e28ccf6b1e60bc6a837b8725f7ddbea381e57d0"


def haal(url, pad):
    if not pad.exists():
        pad.parent.mkdir(parents=True, exist_ok=True)
        with urlopen(url, timeout=180) as bron, NamedTemporaryFile(dir=pad.parent) as tijdelijk:
            copyfileobj(bron, tijdelijk)
            tijdelijk.flush()
            # Publiceer alleen een volledige download, ook bij gelijktijdige builds.
            with suppress(FileExistsError):
                os.link(tijdelijk.name, pad)
    return pad


def controleer_bron(data, verwacht, pad):
    inhoud = json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
    if (werkelijk := sha256(inhoud).hexdigest()) != verwacht:
        raise ValueError(f"CBS-bron {pad} wijkt af van de vastgelegde versie (SHA-256 {werkelijk})")


def lees_geometrie(pad):
    antwoord = json.loads(pad.read_bytes())
    features = antwoord["features"]
    if len(features) != 342 or any(link["rel"] == "next" for link in antwoord["links"]):
        raise ValueError("De CBS-respons moet alle 342 gemeenten van 2025 bevatten")

    gegevens = sorted((f["properties"]["statcode"], f["geometry"]) for f in features)
    controleer_bron(gegevens, GEOMETRIE_SHA256, pad)
    gemeenten = {code: shape(geometrie) for code, geometrie in gegevens}
    gemeenten["GM0402"] = gemeenten["GM0402"].union(gemeenten.pop("GM1696"))
    return gemeenten


def lees_indeling(pad):
    boek = load_workbook(pad, read_only=True, data_only=True)
    try:
        blad = boek["gemeenten-alfabetisch-jjjj"]
        regels = blad.iter_rows(min_row=2, values_only=True)
        gegevens = sorted((gm, naam, pv, provincie) for _, gm, naam, _, pv, provincie in regels)
    finally:
        boek.close()

    controleer_bron(gegevens, INDELING_SHA256, pad)
    gemeenten = {gm: (naam, pv) for gm, naam, pv, _ in gegevens}
    provincies = {pv: naam for _, _, pv, naam in gegevens}
    if len(gemeenten) != 341 or set(provincies) != {f"PV{i}" for i in range(20, 32)}:
        raise ValueError("CBS-indeling moet 341 gemeenten en 12 provincies bevatten")
    return gemeenten, provincies


def vereenvoudig(gemeenten, indeling, tolerantie):
    # Eén coverage per detailniveau, zodat gedeelde grenzen samen vereenvoudigen.
    vormen = shapely.coverage_simplify(list(gemeenten.values()), tolerantie)
    if not shapely.coverage_is_valid(vormen) or not shapely.is_valid(vormen).all():
        raise ValueError(f"Ongeldige dekking na vereenvoudiging met tolerantie {tolerantie}")
    gemeenten = dict(zip(gemeenten, vormen, strict=True))
    per_provincie = {}
    for code, vorm in gemeenten.items():
        _, provincie = indeling[code]
        per_provincie.setdefault(provincie, []).append(vorm)
    provincies = {code: shapely.coverage_union_all(delen) for code, delen in per_provincie.items()}
    return gemeenten | provincies


def delen(geometrie):
    return shapely.get_parts(shapely.orient_polygons(shapely.normalize(geometrie)))


def ringen(polygoon):
    return [list(ring.coords)[:-1] for ring in [polygoon.exterior, *polygoon.interiors]]


def indexeer_driehoeken(polygoon, polygoonringen):
    indices = {punt: i for i, punt in enumerate(punt for ring in polygoonringen for punt in ring)}
    driehoeken = shapely.orient_polygons(shapely.constrained_delaunay_triangles(polygoon))
    canoniek = []
    for driehoek in driehoeken.geoms:
        hoekpunten = [indices[punt] for punt in list(driehoek.exterior.coords)[:-1]]
        start = hoekpunten.index(min(hoekpunten))
        canoniek.append(hoekpunten[start:] + hoekpunten[:start])
    return [i for driehoek in sorted(canoniek) for i in driehoek]


def svg_pad(geometrie):
    return "".join(
        "M" + " ".join(f"{x},{-y}" for x, y in ring) + "Z"
        for polygoon in delen(geometrie) for ring in ringen(polygoon)
    )


def kaartgebied(code, naam, detail, licht, provincie=None):
    detaildelen = delen(detail)
    label = max(detaildelen, key=lambda deel: deel.area).representative_point()
    gebied = {"code": code, "naam": naam, "bbox": detail.bounds, "labelpunt": (label.x, label.y)}
    if provincie is not None:
        gebied["provincie"] = provincie
    polygonen = []
    for deel in detaildelen:
        polygoonringen = ringen(deel)
        polygoon = {"ringen": polygoonringen}
        if provincie is not None:
            polygoon["driehoeken"] = indexeer_driehoeken(deel, polygoonringen)
        polygonen.append(polygoon)
    gebied["polygonen"] = polygonen
    gebied["svg_pad"] = svg_pad(licht)
    return gebied


def bouw_kaart(gemeenten, gemeentelijke_indeling, provincienamen):
    if gemeenten.keys() != gemeentelijke_indeling.keys():
        afwijking = ", ".join(sorted(gemeenten.keys() ^ gemeentelijke_indeling.keys()))
        raise ValueError(f"Gemeentecodes wijken na de herindeling af van CBS 2027: {afwijking}")
    if not shapely.coverage_is_valid(list(gemeenten.values())):
        raise ValueError("De CBS-gemeentegrenzen vormen geen geldige dekking")

    detail = vereenvoudig(gemeenten, gemeentelijke_indeling, tolerantie=25)
    licht = vereenvoudig(gemeenten, gemeentelijke_indeling, tolerantie=250)
    links, onder, rechts, boven = shapely.total_bounds(list(licht.values()))
    return {
        "versie": 1,
        "jaar": DOELJAAR,
        "crs": "EPSG:28992",
        "bron": {
            "naam": "© Kadaster / CBS, CBS Gebiedsindelingen",
            "geometrie_jaar": BRONJAAR,
            "geometrie_url": GEOMETRIE_URL,
            "indeling_url": INDELING_URL,
            "licentie": "CC BY 4.0",
            "licentie_url": "https://creativecommons.org/licenses/by/4.0/",
            "bewerking": "Wijdemeren samengevoegd met Hilversum. Grenzen vereenvoudigd en getrianguleerd.",
        },
        "bbox": shapely.total_bounds(list(detail.values())).tolist(),
        "svg_view_box": [links, -boven, rechts - links, boven - onder],
        "gemeenten": [kaartgebied(code, naam, detail[code], licht[code], provincie)
                      for code, (naam, provincie) in gemeentelijke_indeling.items()],
        "provincies": [kaartgebied(code, naam, detail[code], licht[code])
                       for code, naam in sorted(provincienamen.items())],
    }


def schrijf_kaart(pad, kaart):
    pad.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile("w", encoding="utf-8", newline="\n", dir=pad.parent,
                            delete_on_close=False) as tijdelijk:
        json.dump(kaart, tijdelijk, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        tijdelijk.write("\n")
        tijdelijk.close()
        Path(tijdelijk.name).replace(pad)


def main():
    cache_basis = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=cache_basis / "uitslagavond-tv" / "kaart",
                        help="map voor bronbestanden buiten de repository")
    parser.add_argument("--uitvoer", type=Path, default=REPO / "assets" / "kaart-2027.json",
                        help="pad voor het gedeelde JSON-kaartbestand")
    args = parser.parse_args()
    if args.cache.resolve().is_relative_to(REPO):
        parser.error("--cache moet buiten de repository liggen")

    try:
        geometrie = lees_geometrie(haal(GEOMETRIE_URL, args.cache / "gemeente-niet-gegeneraliseerd-2025.geojson"))
        indeling, provincies = lees_indeling(haal(INDELING_URL, args.cache / "gemeenten-alfabetisch-2027.xlsx"))
        schrijf_kaart(args.uitvoer, bouw_kaart(geometrie, indeling, provincies))
    except (OSError, ValueError, shapely.GEOSException) as fout:
        parser.exit(1, f"Kaart bouwen mislukt: {fout}\n")
    print(f"{args.uitvoer}: {len(geometrie)} gemeenten, {len(provincies)} provincies, "
          f"{args.uitvoer.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
