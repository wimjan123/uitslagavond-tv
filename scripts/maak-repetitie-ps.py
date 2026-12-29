# /// script
# requires-python = "==3.13.*"
# dependencies = []
# ///
"""Bouw de gesimuleerde PS 2027-repetitiedata uit reeds omgezette Kiesraad-JSON."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
FUSIE = {"groenlinks", "pvda", "pvda-gl"}
EXITPROVINCIES = {"PV24", "PV27", "PV28"}
NACHTPROVINCIES = EXITPROVINCIES | {"PV20", "PV21", "PV23", "PV25", "PV26"}
KABINET = ["pro", "vvd", "d66", "cda"]


def lees(pad):
    return json.loads(pad.read_text(encoding="utf-8"))


def schrijf(pad, document):
    pad.parent.mkdir(parents=True, exist_ok=True)
    pad.write_text(json.dumps(document, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def na_fusie(zetels):
    nieuw = Counter()
    for sleutel, aantal in zetels.items():
        nieuw["pro" if sleutel in FUSIE else sleutel] += aantal
    return dict(nieuw)


def repetitiepartijen(kandidaten, ek, tk):
    catalogus = lees(REPO / "scripts/kiesraad-partijen.json")
    partijen = {p["sleutel"]: p for p in kandidaten["partijen"]}
    tk_zetels = tk["sets"][0]["zetels"]
    for partij in tk["partijen"]:
        sleutel = partij["sleutel"]
        if sleutel in tk_zetels:
            partijen.setdefault(sleutel, partij | {"doet_mee_in": []})
    for p in partijen.values():
        onderdelen = set(p["doet_mee_in"])
        if p["sleutel"] in ek and p["sleutel"] not in FUSIE:
            onderdelen.add("EersteKamer")
        if p["sleutel"] in tk_zetels and p["sleutel"] != "gl-pvda":
            onderdelen.add("TweedeKamer")
        p["doet_mee_in"] = [] if p["sleutel"] in FUSIE else sorted(onderdelen)
    pro = {k: v for k, v in catalogus["pro"].items() if k != "aliassen"}
    partijen["pro"] = {
        "sleutel": "pro", **pro, "kleur": "#D0213A",
        "doet_mee_in": ["EersteKamer", *[f"PV{n}" for n in range(20, 32)], "TweedeKamer"],
    }
    return {"partijen": [partijen[s] for s in sorted(partijen)]}


def set_2027(onderdeel, moment, soort, label, tijd, zetels):
    return {
        "id": f"ps2027-{moment}-{onderdeel}", "onderdeel": onderdeel, "jaar": 2027,
        "soort": soort, "label": label, "tijd": tijd, "bron": "Gesimuleerde repetitie",
        "zetels": dict(sorted(zetels.items())),
    }


def verschuif(zetels, van, naar, aantal):
    zetels[van] -= aantal
    zetels[naar] = zetels.get(naar, 0) + aantal


def gemeentecijfers(gemeenten, archief, zetels, index):
    # Gebruik de echte provinciale stemmen als verhouding en varieer de verdeling per gemeente.
    basis = na_fusie(archief["stemmen"])
    return {
        code: {
            sleutel: max(
                1, (basis[sleutel] // len(gemeenten)) * (70 + (index + i * 19 + j * 13) % 61) // 100
            )
            for j, sleutel in enumerate(sorted(zetels))
        }
        for i, code in enumerate(sorted(gemeenten))
    }


def standen(provincies, ek, kaart):
    gemeenten = defaultdict(list)
    for gemeente in kaart["gemeenten"]:
        gemeenten[gemeente["provincie"]].append(gemeente["code"])

    exit_ek = na_fusie(ek)
    verschuif(exit_ek, "bbb", "pro", 2)
    verschuif(exit_ek, "bbb", "cda", 1)
    verschuif(exit_ek, "bbb", "d66", 1)
    exit_ek = set_2027(
        "EersteKamer", "2100", "exitpoll", "Ipsos-exitpoll EK (repetitie)",
        "2027-03-17T21:00:00+01:00", exit_ek,
    )
    exitpolls, nacht, volledig = [exit_ek], [], []
    for index, (code, archief) in enumerate(sorted(provincies.items())):
        zetels = na_fusie(archief["zetels"])
        if code in EXITPROVINCIES:
            proef = zetels.copy()
            verschuif(proef, "bbb", "pro", 3)
            exitpolls.append(set_2027(
                code, "2100", "exitpoll", "Ipsos-exitpoll PS (repetitie)",
                "2027-03-17T21:00:00+01:00", proef,
            ))
        if code in NACHTPROVINCIES:
            proef = zetels.copy()
            verschuif(proef, "bbb", "d66", 2)
            nacht.append(set_2027(
                code, "0200", "tussenstand", "Tussenstand PS (repetitie)",
                "2027-03-18T02:00:00+01:00", proef,
            ))
        verschuif(zetels, "bbb", "pro", 1)
        verschuif(zetels, "bbb", "d66", 1)
        set_volledig = set_2027(
            code, "0400", "voorlopige_uitslag", "Voorlopige uitslag PS (repetitie)",
            "2027-03-18T04:00:00+01:00", zetels,
        )
        set_volledig["gemeenten"] = gemeentecijfers(gemeenten[code], archief, zetels, index)
        totalen = Counter()
        for stemmen in set_volledig["gemeenten"].values():
            totalen.update(stemmen)
        set_volledig["stemmen"] = dict(sorted(totalen.items()))
        set_volledig["info"] = {"volledig": True}
        volledig.append(set_volledig)
    return {
        "21-00-exitpolls": {"sets": exitpolls, "kabinet": KABINET},
        "02-00-tussenstand": {"sets": nacht, "kabinet": KABINET},
        "04-00-volledig": {"sets": volledig, "kabinet": KABINET},
    }


def randgevallen(provincies):
    # De twaalf Provincies leveren samen 277 PRO- en 278 VVD-Zetels.
    # Fryslân en Noord-Brabant leveren ook 8 FNP- en 9 ChristenUnie-SGP-Zetels.
    sets = []
    pro_zetels = [22, 18, 22, 23, 21, 28, 24, 27, 27, 19, 23, 23]
    for (code, archief), pro in zip(sorted(provincies.items()), pro_zetels, strict=True):
        extra = {"PV21": {"fnp": 8}, "PV30": {"cu-sgp": 9}}.get(code, {})
        vvd = sum(archief["zetels"].values()) - pro - sum(extra.values())
        sets.append(set_2027(
            code, "rand", "uitslag", "Randgevallen PS (repetitie)",
            "2027-03-18T05:00:00+01:00", {"pro": pro, "vvd": vvd, **extra},
        ))
    kcni = {"stemwaarde": 100, "zetels": {"pro": 13, "vvd": 12}}
    gelijk = {
        "stemwaarden": dict.fromkeys(sorted(provincies), 100),
        "kcni_uitslag": kcni, "kabinet": KABINET, "sets": sets,
    }
    krap = {"kcni_uitslag": kcni | {"stemwaarde": 101}}
    return gelijk, krap


def tweede_kamer(tk, partijen):
    return {
        "soort": "LeesKamer", "opgehaald": "2027-03-17T20:00:00+01:00",
        "peildatum": "2027-03-17", "kamerleden": [],
        "fracties": [
            {
                "id": sleutel, "naam": partijen[sleutel]["naam"],
                "afkorting": partijen[sleutel]["kort"], "zetels": aantal,
            }
            for sleutel, aantal in tk.items()
        ],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("historie", type=Path)
    parser.add_argument("kandidaten_2023", type=Path)
    parser.add_argument("uitvoermap", type=Path)
    args = parser.parse_args()
    historie = lees(args.historie)
    kandidaten = lees(args.kandidaten_2023)
    tk = lees(REPO / "cijfers/uitslag-tk2025.json")
    tk_zetels = tk["sets"][0]["zetels"]
    ek = next(s["zetels"] for s in historie["sets"] if s["id"] == "ek2023")
    provincies = {
        s["onderdeel"]: s for s in historie["sets"] if s["id"].startswith("ps2023-")
    }
    uitvoer = args.uitvoermap
    schrijf(uitvoer / "00-historie.json", historie)
    schrijf(uitvoer / "10-partijen.json", repetitiepartijen(kandidaten, ek, tk))
    schrijf(uitvoer / "15-stemwaarden.json", lees(REPO / "scripts/stemwaarden-ps-2027.json"))
    for mapnaam, inhoud in standen(provincies, ek, lees(REPO / "assets/kaart-2027.json")).items():
        schrijf(uitvoer / mapnaam / "20-stand.json", inhoud)
    gelijk, krap = randgevallen(provincies)
    schrijf(uitvoer / "randgevallen/20-stand.json", gelijk)
    schrijf(uitvoer / "randgevallen/30-krap.json", krap)
    schrijf(
        uitvoer / "randgevallen/tweede-kamer.opdracht.json",
        tweede_kamer(tk_zetels, {p["sleutel"]: p for p in tk["partijen"]}),
    )


if __name__ == "__main__":
    main()
