#!/usr/bin/env python3
# /// script
# requires-python = "==3.13.*"
# dependencies = []
# ///
"""Zet de uitslag van de Kiesraad (EML_NL) om naar het invoerbestand van uitslagavond-tv.

Gebruik:
    python3 -I scripts/kiesraad-naar-invoer.py Resultaat_TK2025.eml.xml Totaaltelling_TK2025.eml.xml > cijfers/uitslag-tk2025.json

Beide bestanden staan in "Verkiezingsuitslag Tweede Kamer 2025 (Deel 1)" op data.overheid.nl
(https://data.overheid.nl/dataset/verkiezingsuitslag-tweede-kamer-2025, open data, CC0).
Zetels: het aantal gekozen kandidaten per lijst in het Resultaat (de vastgestelde uitslag).
Stemmen: de geldige stemmen per lijst in de Totaaltelling.
Kleuren en logo's staan niet in de open data: die levert de omroep zelf aan.
"""

import argparse
from collections import defaultdict
from dataclasses import dataclass
from datetime import date
import json
from pathlib import Path
import re
import sys
import unicodedata
import xml.etree.ElementTree as ET

NS = {"e": "urn:oasis:names:tc:evs:schema:eml", "kr": "http://www.kiesraad.nl/extensions"}

# Sleutel en korte naam per lijstnummer in 2025. De volledige naam komt uit de EML.
KORT = {
    1: ("pvv", "PVV"),
    2: ("gl-pvda", "GL-PvdA"),
    3: ("vvd", "VVD"),
    4: ("nsc", "NSC"),
    5: ("d66", "D66"),
    6: ("bbb", "BBB"),
    7: ("cda", "CDA"),
    8: ("sp", "SP"),
    9: ("denk", "DENK"),
    10: ("pvdd", "PvdD"),
    11: ("fvd", "FvD"),
    12: ("sgp", "SGP"),
    13: ("cu", "CU"),
    14: ("volt", "Volt"),
    15: ("ja21", "JA21"),
    16: ("vrede-voor-dieren", "VvD"),
    17: ("bvnl", "BVNL"),
    18: ("bij1", "BIJ1"),
    19: ("lp", "LP"),
    20: ("50plus", "50PLUS"),
    21: ("piratenpartij", "Piraten"),
    22: ("fnp", "FNP"),
    23: ("vrij-verbond", "Vrij Verbond"),
    24: ("de-linie", "DE LINIE"),
    25: ("nl-plan", "NL PLAN"),
    26: ("ellect", "ELLECT"),
    27: ("pvdr", "PvdR"),
}


def zetels(resultaat):
    """Gekozen kandidaten per lijstnummer, uit het Resultaat (EML 520)."""
    contest = ET.parse(resultaat).getroot().find("e:Result/e:Election/e:Contest", NS)
    return {int(nummer): aantal for nummer, (_, aantal) in gekozen_lijsten(contest).items()}


def gekozen_lijsten(contest):
    telling, lijst = {}, None
    for selectie in contest.findall("e:Selection", NS):
        a = selectie.find("e:AffiliationIdentifier", NS)
        if a is not None:
            lijst = lijstnummer(a)
            if lijst in telling:
                raise ValueError(f"lijst {lijst} staat meer dan eens in het Resultaat")
            telling[lijst] = (lijstnaam(a), 0)
        elif selectie.find("e:Candidate", NS) is not None and tekst(selectie, "e:Elected") == "yes":
            if lijst is None:
                raise ValueError("gekozen kandidaat zonder lijst in het Resultaat")
            naam, aantal = telling[lijst]
            telling[lijst] = (naam, aantal + 1)
    return telling


def stemmen(totaaltelling):
    """Naam en geldige stemmen per lijstnummer, uit de Totaaltelling (EML 510)."""
    verkiezing = ET.parse(totaaltelling).getroot().find("e:Count/e:Election", NS)
    naam = tekst(verkiezing, "e:ElectionIdentifier/e:ElectionName")
    datum = tekst(verkiezing, "e:ElectionIdentifier/kr:ElectionDate")
    return naam, datum, {int(n): rij for n, rij in geldige_stemmen(verkiezing).items()}


def geldige_stemmen(verkiezing):
    totaal = vereist(verkiezing, "e:Contests/e:Contest/e:TotalVotes")
    lijsten = {}
    for selectie in totaal.findall("e:Selection", NS):
        a = selectie.find("e:AffiliationIdentifier", NS)
        if a is not None:
            nummer = lijstnummer(a)
            aantal = int(tekst(selectie, "e:ValidVotes"))
            if nummer in lijsten or aantal < 0:
                raise ValueError(f"ongeldige telling voor lijst {nummer}")
            lijsten[nummer] = (lijstnaam(a), aantal)
    if not lijsten:
        raise ValueError("geen lijsten in de Totaaltelling")
    return lijsten


# Huiskleuren voor de partijen met Zetels in 2025 (plus NSC), gekozen voor de standaard-Stijl
# (docs/vormgeving.md): herkenbaar en leesbaar op grafiet. De rest krijgt een tijdelijke kleur.
KLEUR = {
    "pvv": "#2B63D9",
    "gl-pvda": "#D0213A",
    "vvd": "#FF7A1A",
    "nsc": "#4A6FA5",
    "d66": "#2DBE4F",
    "bbb": "#A8C81E",
    "cda": "#0A8A74",
    "sp": "#F0412A",
    "denk": "#22B5C2",
    "pvdd": "#5E8F23",
    "fvd": "#A3243A",
    "sgp": "#E6A11B",
    "cu": "#1E9BE6",
    "volt": "#5A2D91",
    "ja21": "#3A4FB8",
    "50plus": "#9B2D8F",
}


def tweede_kamer(resultaat, totaaltelling):
    gekozen = zetels(resultaat)
    naam, datum, lijsten = stemmen(totaaltelling)
    assert sum(gekozen.values()) == 150, sum(gekozen.values())
    assert set(lijsten) == set(KORT), sorted(lijsten)
    partijen = [
        {"sleutel": KORT[n][0], "naam": lijsten[n][0], "kort": KORT[n][1]}
        | ({"kleur": KLEUR[KORT[n][0]]} if KORT[n][0] in KLEUR else {})
        for n in sorted(lijsten)
    ]
    invoer = {
        "verkiezing": {"naam": naam, "datum": datum},
        "partijen": partijen,
        "sets": [
            {
                "id": "tk2025",
                "soort": "uitslag",
                "label": "Uitslag 2025",
                "tijd": datum,
                "bron": "Kiesraad, open data (CC0)",
                "info": {"volledig": True, "vastgesteld": True},
                "zetels": {KORT[n][0]: z for n, z in sorted(gekozen.items()) if z > 0},
                "stemmen": {KORT[n][0]: lijsten[n][1] for n in sorted(lijsten)},
            }
        ],
        "vergelijk_met": "tk2025",
    }
    return invoer


def tekst(element, pad):
    return element.findtext(pad, default="", namespaces=NS).strip()


def vereist(element, pad):
    kind = element.find(pad, NS)
    if kind is None:
        raise ValueError(f"EML-element {pad} ontbreekt")
    return kind


def lijstnummer(identificatie):
    nummer = identificatie.get("Id", "")
    if not nummer.isascii() or not nummer.isdigit() or int(nummer) == 0:
        raise ValueError(f"ongeldig lijstnummer {nummer!r}")
    return nummer


def lijstnaam(identificatie):
    return tekst(identificatie, "e:RegisteredName")


def normaliseer(naam):
    letters = unicodedata.normalize("NFKD", naam.casefold()).encode("ascii", "ignore").decode()
    return re.sub(r"[^a-z0-9]", "", letters)


PROVINCIES = {
    normaliseer(naam): f"PV{nummer}"
    for nummer, naam in enumerate(
        ("Groningen", "Fryslân", "Drenthe", "Overijssel", "Flevoland", "Gelderland",
         "Utrecht", "Noord-Holland", "Zuid-Holland", "Zeeland", "Noord-Brabant", "Limburg"), 20
    )
} | {"friesland": "PV21"}
PROVINCIECODES = set(PROVINCIES.values())
CATALOGUS = Path(__file__).with_name("kiesraad-partijen.json")
BRON = "Kiesraad, open data (CC0)"


@dataclass(frozen=True)
class Verkiezing:
    categorie: str
    onderdeel: str
    datum: date
    id: str
    eml: ET.Element

    @property
    def set_id(self):
        basis = f"{self.categorie.lower()}{self.datum.year}"
        return f"{basis}-{self.onderdeel}" if self.categorie == "PS" else basis


def verkiezing(wortel, onderdeelpad):
    eml = vereist(wortel, f"e:{onderdeelpad}/e:Election")
    kenmerk = vereist(eml, "e:ElectionIdentifier")
    categorie = tekst(kenmerk, "e:ElectionCategory")
    gebied = tekst(kenmerk, "kr:ElectionDomain")
    if categorie == "EK":
        onderdeel = "EersteKamer"
    elif categorie == "PS" and normaliseer(gebied) in PROVINCIES:
        onderdeel = PROVINCIES[normaliseer(gebied)]
    else:
        raise ValueError(f"onbekende verkiezing of Provincie: {categorie!r}, {gebied!r}")
    return Verkiezing(
        categorie, onderdeel, date.fromisoformat(tekst(kenmerk, "kr:ElectionDate")),
        kenmerk.attrib["Id"], eml,
    )


class Partijcatalogus:
    def __init__(self, pad):
        self.partijen = {}
        self.aliassen = {}
        for sleutel, gegevens in lees_json(pad).items():
            partij = {k: v for k, v in gegevens.items() if k != "aliassen"}
            self.partijen[sleutel] = {"sleutel": sleutel, **partij}
            if sleutel in KLEUR:
                self.partijen[sleutel].setdefault("kleur", KLEUR[sleutel])
            for naam in [partij["naam"], partij.get("kort", partij["naam"]), *gegevens.get("aliassen", [])]:
                alias = normaliseer(naam)
                bestaand = self.aliassen.setdefault(alias, sleutel)
                if bestaand != sleutel:
                    raise ValueError(f"partijnaam {naam!r} wijst naar {bestaand} én {sleutel}")

    def partij(self, naam, verkiezing, nummer, kieskring=""):
        if sleutel := self.aliassen.get(normaliseer(naam)):
            return self.partijen[sleutel]
        if naam:
            # EML geeft geen partij-identiteit over verkiezingen of provincies heen.
            sleutel = f"{verkiezing.onderdeel.lower()}-{normaliseer(naam)}"
        else:
            kring = f"-{normaliseer(kieskring)}" if kieskring else ""
            sleutel = f"{verkiezing.set_id.lower()}{kring}-lijst-{nummer}"
            naam = f"Lijst {nummer}"
        return {"sleutel": sleutel, "naam": naam}

    def voeg_doelpartijen_toe(self, partijen):
        nog_te_bekijken = list(partijen.values())
        while nog_te_bekijken:
            partij = nog_te_bekijken.pop()
            doelen = set(partij.get("voorgangers", []))
            for voorgangers in partij.get("voorgangers_per_onderdeel", {}).values():
                doelen.update(voorgangers)
            doelen.update(partij.get("ek_koppeling", {}).values())
            if partij.get("regionaal"):
                doelen.add("opnl")
            for sleutel in sorted(doelen - partijen.keys()):
                if sleutel not in self.partijen:
                    raise ValueError(f"{partij['sleutel']}: onbekende gekoppelde Partij {sleutel!r}")
                doel = self.partijen[sleutel] | {"doet_mee_in": []}
                partijen[sleutel] = doel
                nog_te_bekijken.append(doel)


def lees_json(pad):
    return json.loads(pad.read_text(encoding="utf-8"))


def historisch(bestanden, catalogus):
    documenten = defaultdict(dict)
    for bestand in sorted(bestanden):
        wortel = ET.parse(bestand).getroot()
        soort = wortel.get("Id")
        match soort:
            case "520":
                v = verkiezing(wortel, "Result")
            case "510" | "510d":
                v = verkiezing(wortel, "Count")
                soort = "510"
            case _:
                raise ValueError(f"{bestand}: verwacht EML 520 (Resultaat) of 510d (Totaaltelling)")
        if soort in documenten[v.set_id]:
            raise ValueError(f"{bestand}: dubbele EML {soort} voor {v.set_id}")
        documenten[v.set_id][soort] = v

    partijen, sets = {}, []
    for set_id, stukken in sorted(documenten.items()):
        if stukken.keys() != {"520", "510"}:
            raise ValueError(f"{set_id}: Resultaat en Totaaltelling zijn beide nodig")
        resultaat, telling = stukken["520"], stukken["510"]
        if (resultaat.id, resultaat.datum) != (telling.id, telling.datum):
            raise ValueError(f"{set_id}: Resultaat en Totaaltelling horen niet bij dezelfde verkiezing")
        gekozen = gekozen_lijsten(vereist(resultaat.eml, "e:Contest"))
        stemmen_per_lijst = geldige_stemmen(telling.eml)
        if not gekozen.keys() <= stemmen_per_lijst.keys() or not any(z for _, z in gekozen.values()):
            raise ValueError(f"{set_id}: onvolledig Resultaat of onjuiste Totaaltelling")

        zetels_per_partij, stemmen_per_partij = {}, {}
        for nummer, (naam, aantal) in stemmen_per_lijst.items():
            gekozen_naam, zetels_lijst = gekozen.get(nummer, (naam, 0))
            partij = catalogus.partij(naam, telling, nummer)
            sleutel = partij["sleutel"]
            if catalogus.partij(gekozen_naam, resultaat, nummer)["sleutel"] != sleutel:
                raise ValueError(f"{set_id}: verschillende partijnamen voor lijst {nummer}")
            if sleutel in stemmen_per_partij:
                raise ValueError(f"{set_id}: meerdere lijsten mappen op {sleutel}")
            partijen[sleutel] = partij | {"doet_mee_in": []}
            stemmen_per_partij[sleutel] = aantal
            if zetels_lijst:
                zetels_per_partij[sleutel] = zetels_lijst

        sets.append({
            "id": set_id, "onderdeel": resultaat.onderdeel, "jaar": resultaat.datum.year,
            "historisch": True, "vergrendeld": True, "soort": "uitslag",
            "label": f"Uitslag {resultaat.datum.year}", "tijd": resultaat.datum.isoformat(),
            "bron": BRON, "zetels": dict(sorted(zetels_per_partij.items())),
            "stemmen": dict(sorted(stemmen_per_partij.items())),
        })
    catalogus.voeg_doelpartijen_toe(partijen)
    return {"partijen": [partijen[s] for s in sorted(partijen)], "sets": sets}


def kandidaten(bestanden, catalogus, basis):
    deelname, kandidatenpartijen = defaultdict(set), {}
    provincies, datums, onbekend = set(), set(), set()
    for bestand in sorted(bestanden):
        wortel = ET.parse(bestand).getroot()
        if wortel.get("Id") not in {"230", "230a", "230b"}:
            raise ValueError(f"{bestand}: verwacht EML 230 (Kandidatenlijsten)")
        v = verkiezing(wortel, "CandidateList")
        if v.categorie != "PS":
            raise ValueError(f"{bestand}: verwacht een kandidatenlijst voor Provinciale Staten")
        datums.add(v.datum)
        provincies.add(v.onderdeel)
        contest = vereist(v.eml, "e:Contest")
        kieskring = vereist(contest, "e:ContestIdentifier").get("Id", "")
        lijsten = contest.findall("e:Affiliation/e:AffiliationIdentifier", NS)
        if not lijsten:
            raise ValueError(f"{bestand}: bevat geen kandidatenlijsten")
        sleutels = set()
        for a in lijsten:
            nummer, naam = lijstnummer(a), lijstnaam(a)
            partij = catalogus.partij(naam, v, nummer, kieskring)
            sleutel = partij["sleutel"]
            if sleutel in sleutels:
                raise ValueError(f"{bestand}: meerdere lijsten mappen op {sleutel}")
            sleutels.add(sleutel)
            if naam and sleutel not in catalogus.partijen:
                onbekend.add((v.onderdeel, naam, sleutel))
            kandidatenpartijen[sleutel] = partij
            deelname[sleutel].add(v.onderdeel)

    if len(datums) != 1:
        raise ValueError("de kandidatenlijsten horen niet bij dezelfde verkiezingsdatum")
    partijen = {
        p["sleutel"]: p | {
            "doet_mee_in": p["doet_mee_in"] if p.get("doet_mee_in") is not None else ["TweedeKamer"]
        }
        for p in basis
    }
    for sleutel, partij in kandidatenpartijen.items():
        bestaand = partijen.get(sleutel, {})
        vormgeving = {veld: bestaand[veld] for veld in ("kleur", "logo") if veld in bestaand}
        partijen[sleutel] = bestaand | partij | vormgeving
    for sleutel, partij in partijen.items():
        oud = set(partij.get("doet_mee_in") or [])
        partijen[sleutel] = partij | {"doet_mee_in": sorted((oud - provincies) | deelname[sleutel])}

    catalogus.voeg_doelpartijen_toe(partijen)
    for provincie, naam, sleutel in sorted(onbekend):
        print(f"{provincie}: controleer partijverband voor {naam!r} ({sleutel})", file=sys.stderr)
    return {"partijen": [partijen[s] for s in sorted(partijen)]}


def stemwaarden(config):
    gegevens = lees_json(config)
    waarden = gegevens["stemwaarden"]
    if not isinstance(waarden, dict) or waarden.keys() != PROVINCIECODES:
        raise ValueError("geef een stemwaarde voor elke Provincie op (PV20 t/m PV31)")
    for code, waarde in sorted(waarden.items()):
        if type(waarde) is not int or not 1 <= waarde <= 65535:
            raise ValueError(f"{code}: stemwaarde moet een geheel getal van 1 t/m 65535 zijn")
    return {"stemwaarden": dict(sorted(waarden.items()))}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    acties = parser.add_subparsers(dest="actie", required=True)
    tk = acties.add_parser("tk2025", help="Tweede Kamer 2025")
    tk.add_argument("resultaat", type=Path)
    tk.add_argument("totaaltelling", type=Path)
    archief = acties.add_parser("historisch", help="historische PS- en EK-uitslagen")
    lijsten = acties.add_parser("kandidaten", help="provinciale kandidatenlijsten")
    lijsten.add_argument("--basis", type=Path, help="invoer-JSON met bestaande Partijen")
    for actie in [archief, lijsten]:
        actie.add_argument("--partijen", type=Path, default=CATALOGUS, help="catalogus van Partijen")
        actie.add_argument("bestanden", type=Path, nargs="+")
    waarden = acties.add_parser("stemwaarden", help="controleer en exporteer provinciale Stemwaarden")
    waarden.add_argument("config", type=Path)

    argumenten = sys.argv[1:]
    # Het bestaande commando met twee EML-bestanden blijft werken.
    if len(argumenten) == 2 and not argumenten[0].startswith("-") and argumenten[0] not in acties.choices:
        argumenten = ["tk2025", *argumenten]
    args = parser.parse_args(argumenten)
    try:
        match args.actie:
            case "tk2025":
                invoer = tweede_kamer(args.resultaat, args.totaaltelling)
            case "historisch":
                invoer = historisch(args.bestanden, Partijcatalogus(args.partijen))
            case "kandidaten":
                basis = lees_json(args.basis)["partijen"] if args.basis else []
                invoer = kandidaten(args.bestanden, Partijcatalogus(args.partijen), basis)
            case "stemwaarden":
                invoer = stemwaarden(args.config)
    except (OSError, ET.ParseError, ValueError, KeyError) as fout:
        parser.exit(1, f"{fout}\n")
    json.dump(invoer, sys.stdout, ensure_ascii=False, indent=2)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
