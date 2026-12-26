"""Speel een korte uitzending: een echte server op een eigen poort, de Ether en het Voorbeeld zonder venster.

    python3 proef/uitzending.py SERVER RENDERER UITMAP tk|ps|rust [--zaal MAP] [--studio MAP]

Van elk moment komen er beelden van beide Monitors in UITMAP, met de tijd per beeld van de Ether en wat de programma's
in rust gebruiken in rapport.json. De gegevens zijn verzonnen (cijfers/repetitie-ps-2027).
"""

import argparse
import contextlib
import json
import os
import shutil
import signal
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

WORTEL = Path(__file__).resolve().parents[3]
KAMER = {"d66": 26, "vvd": 22, "pro": 20, "pvv": 26, "cda": 18, "ja21": 9, "fvd": 7, "bbb": 4, "sp": 3, "denk": 3,
         "pvdd": 3, "sgp": 3, "cu": 3, "50plus": 2, "volt": 1}
TITEL = {"sjabloon": "Titelkaart", "kop": "Voorbeeldgegevens", "regel": "Een proef"}
VERDELING = {"sjabloon": "Zetelverdeling", "set": "proef", "namen": True, "zetels": True}


def klaar(graphic):
    return {"soort": "ZetKlaar", "graphic": graphic}


def overgang(soort):
    return {"soort": "ZetOvergang", "overgang": soort, "overvloei_ms": 800}


TOON = {"soort": "Toon"}
# naam, Opdrachten, hoe lang het moment duurt en op welke seconden er een beeld komt
TK = [
    ("take-titel", [klaar(TITEL), overgang("Knippen"), TOON], 2.0, [0.1, 1.5]),
    ("fade-opbouw", [klaar(VERDELING), overgang("Overvloeien"), TOON], 9.0, [0.2, 0.5, 2, 4, 8]),
    ("bewegen", [{"soort": "KiesStandpunt", "letter": "D"}], 3.0, [0.5, 1.5]),
    ("knip", [{"soort": "KiesStandpunt", "letter": "A", "knip": True}], 1.5, [0.1, 1.0]),
    ("golf", [{"soort": "ZetStoelkleuren", "kleuren": ["#d4202c"] * 75 + ["#0a2cca"] * 75}], 2.5, [0.3, 0.7, 2]),
    ("uit-beeld", [{"soort": "UitBeeld"}], 1.5, [0.2, 1.0]),
]
# Vanuit stilstand: dan staat de videokaart op een lage klok
RUST = [(f"knip-na-rust-{i}", [{"soort": "KiesStandpunt", "letter": "AD"[i % 2], "knip": True}], 6.0, [0.1, 1])
        for i in range(1, 7)]
PS = [
    ("kaart", [{"soort": "ZetKaartKlaar", "standpunt": "kaart-NL", "kaartbeeld": {"modus": "GrootstePartij"}},
               overgang("Overvloeien"), TOON], 3.0, [0.2, 0.5, 2.5]),
    ("provincie", [{"soort": "ZetProvincieKlaar", "provincie": "PV26"}, overgang("Bewegen"), TOON], 4.0, [0.8, 2, 3.8]),
    ("nederland", [{"soort": "ZetProvincieKlaar"}, TOON], 3.0, [1, 2.8]),
    ("zaal", [klaar(TITEL), {"soort": "ZetCameraKlaar", "letter": "A"}, overgang("Overvloeien"), TOON], 2.5, [0.3, 2]),
]
AR = [
    ("ar-kaart", [{"soort": "ZetArKlaar", "ar": {"soort": "Nederland"}}, overgang("Overvloeien"), TOON], 4.0, [0.4, 3.5]),
    ("ar-volledig", [{"soort": "ZetArVolledig", "aan": True}], 3.0, [0.5, 1.1, 2.8]),
]


def processortijd(pid):
    velden = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(velden[11]) + int(velden[12])) / os.sysconf("SC_CLK_TCK")


def videokaart(wat):
    vraag = ["nvidia-smi", f"--query-gpu={wat}", "--format=csv,noheader,nounits"]
    return subprocess.run(vraag, capture_output=True, text=True).stdout.strip()


def draden(pid):
    uit = {}
    for draad in Path(f"/proc/{pid}/task").iterdir():
        naam, velden = draad.joinpath("stat").read_text().split("(", 1)[1].rsplit(")", 1)
        velden = velden.split()
        uit[f"{naam}-{draad.name}"] = (int(velden[11]) + int(velden[12])) / os.sysconf("SC_CLK_TCK")
    return uit


def verdeel(ms):
    ms = sorted(ms)
    rang = lambda q: ms[min(len(ms) - 1, int(len(ms) * q))]
    return {"beelden": len(ms), "p50": rang(0.5), "p99": rang(0.99), "max": ms[-1]} if ms else {}


def tijden(pad, van, tot):
    regels = [r.split() for r in pad.read_text().splitlines()]
    regels = [r for r in regels if len(r) == 4 and van <= float(r[0]) / 1000 < tot]
    klok = [float(r[0]) for r in regels]
    return {
        "tussen_beelden_ms": verdeel([b - a for a, b in zip(klok, klok[1:])]),
        "processor_ms": verdeel([float(r[1]) for r in regels]),
        "videokaart_ms": verdeel([float(r[2]) for r in regels]),
        "werk": {w: sum(r[3] == w for r in regels) for w in {r[3] for r in regels}},
    }


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("server", type=Path)
    p.add_argument("renderer", type=Path)
    p.add_argument("uitmap", type=Path)
    p.add_argument("modus", choices=["tk", "ps", "rust"])
    p.add_argument("--zaal", type=Path)
    p.add_argument("--studio", type=Path)
    o = p.parse_args()
    o.uitmap.mkdir(parents=True)
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        adres = f"127.0.0.1:{s.getsockname()[1]}"
    sleutel = "proef"
    kop = {"Authorization": f"Bearer {sleutel}", "X-Afzender": "uitzending.py", "Content-Type": "application/json"}

    def vraag(pad, data=None):
        verzoek = urllib.request.Request(f"http://{adres}{pad}", json.dumps(data).encode() if data else None, kop)
        with urllib.request.urlopen(verzoek, timeout=5) as antwoord:
            return antwoord.read()

    def opdracht(o):
        try:
            vraag("/api/opdracht", o)
        except urllib.error.HTTPError as fout:
            raise SystemExit(f"{o}: {fout.read().decode()}")

    omgeving = os.environ | {"UITSLAGAVOND_SLEUTEL": sleutel}
    for naam in ["UITSLAGAVOND_ZAAL", "UITSLAGAVOND_STUDIO", "UITSLAGAVOND_SERVER"]:
        omgeving.pop(naam, None)
    zaal = ["--zaal", o.zaal] if o.zaal else []
    studio = ["--studio", o.studio] if o.studio else []
    processen = []
    werk = Path(tempfile.mkdtemp(prefix="uitzending-"))

    def start(naam, opties, extra=None):
        uit = open(o.uitmap / f"{naam}.log", "w")
        proces = subprocess.Popen(list(map(str, opties)), stdout=uit, stderr=uit, env=omgeving | (extra or {}))
        processen.append(proces)
        return proces

    try:
        invoer = werk / "invoer"
        invoer.mkdir()
        pakket = WORTEL / "cijfers/repetitie-ps-2027"
        for bron in [*pakket.glob("*.json"), pakket / "04-00-volledig/20-stand.json"]:
            shutil.copy(bron, invoer)
        partijen = json.loads((pakket / "10-partijen.json").read_text())["partijen"]
        bekend = {p["sleutel"] for p in partijen}
        zetels = {k: v for k, v in KAMER.items() if k in bekend}
        (invoer / "90-proef.json").write_text(json.dumps({"sets": [
            {"id": "proef", "soort": "uitslag", "label": "Voorbeeldgegevens", "zetels": zetels}]}))
        serveropties = [o.server, "--adres", adres, "--map", werk / "data", "--dashboard", werk, "--invoer", invoer,
                         "--zonder-open-data", *zaal, *studio]
        server = start("server", serveropties)

        def wacht_op_server():
            for _ in range(100):
                with contextlib.suppress(OSError):
                    if json.loads(vraag("/api/stand"))["stand"]["cijfers"]["sets"]:
                        return
                time.sleep(0.1)
            raise SystemExit("de server start niet; zie server.log")

        wacht_op_server()
        if o.modus == "ps":
            opdracht({"soort": "ZetUitzendmodus", "modus": "ProvincialeStaten"})
            zaal = []  # het zaalpakket is van de Tweede Kamer
        tijdenlog = o.uitmap / "tijden.txt"
        gedeeld = ["--server", adres, "--kopie", werk / "kopie", *zaal, *studio]
        ether = start("ether", [o.renderer, "--rol", "ether", "--zonder-venster", *gedeeld],
                      {"UITSLAGAVOND_TIJDEN": str(tijdenlog)})
        voorbeeld = start("voorbeeld", [o.renderer, "--rol", "voorbeeld", *gedeeld])
        gestart = time.monotonic()
        while not (tijdenlog.exists() and tijdenlog.stat().st_size) or not vraag("/api/zaalbeeld?monitor=ether"):
            if ether.poll() is not None or voorbeeld.poll() is not None or time.monotonic() - gestart > 90:
                raise SystemExit("een Renderer start niet; zie de logboeken")
            time.sleep(0.2)
        rapport = {"start_s": round(time.monotonic() - gestart, 1), "momenten": {}}
        time.sleep(1)
        # het tijdenlog telt vanaf het openen van de uitgang; ijk op de laatste regel
        regel = tijdenlog.read_text().splitlines()[-2]
        nul = time.monotonic() - float(regel.split()[0]) / 1000

        momenten = {"tk": TK, "rust": RUST, "ps": PS + (AR if o.studio else [])}[o.modus]
        vakken = {}
        rapport["klok_vooraf_mhz"] = []
        for naam, opdrachten, duur, beelden in momenten:
            rapport["klok_vooraf_mhz"].append(videokaart("clocks.sm"))
            begin = time.monotonic()
            for x in opdrachten:
                opdracht(x)
            for t in beelden:
                time.sleep(max(0, begin + t - time.monotonic()))
                for monitor in ["ether", "voorbeeld"]:
                    (o.uitmap / f"{naam}-{t}-{monitor}.jpg").write_bytes(vraag(f"/api/zaalbeeld?monitor={monitor}"))
            time.sleep(max(0, begin + duur - time.monotonic()))
            vakken[naam] = (begin - nul, time.monotonic() - nul)
        time.sleep(6)
        eerst = draden(voorbeeld.pid)
        voor, begin = [processortijd(r.pid) for r in (ether, voorbeeld)], time.monotonic()
        kaart = []
        for _ in range(10):
            time.sleep(0.5)
            kaart.append(videokaart("utilization.gpu"))
        duur = time.monotonic() - begin
        na = [processortijd(r.pid) for r in (ether, voorbeeld)]
        vakken["rust"] = (begin - nul, begin + duur - nul)
        rapport["processor_in_rust_procent"] = {
            n: round(100 * (b - a) / duur, 1) for n, a, b in zip(["ether", "voorbeeld"], voor, na)}
        rapport["videokaart_hele_pc_procent"] = kaart
        dan = {n.rsplit("-", 1)[0]: round(100 * (t - eerst.get(n, 0)) / duur, 1) for n, t in draden(voorbeeld.pid).items()}
        rapport["voorbeeld_per_draad_procent"] = {n: p for n, p in dan.items() if p >= 0.5}
        apps = subprocess.run(["nvidia-smi", "--query-compute-apps=pid,used_memory", "--format=csv,noheader,nounits"],
                              capture_output=True, text=True).stdout.splitlines()
        rapport["videogeheugen_mb"] = {
            n: next((int(a.split(",")[1]) for a in apps if a.split(",")[0] == str(r.pid)), None)
            for n, r in (("ether", ether), ("voorbeeld", voorbeeld))}
        # de server valt om en start opnieuw: de Renderers houden hun beeld vast en verbinden vanzelf
        begin = time.monotonic()
        server.kill()
        server.wait()
        time.sleep(1.5)
        start("server-herstart", serveropties)
        wacht_op_server()
        time.sleep(2.5)
        opdracht(klaar(TITEL | {"regel": "Na de herstart"}))
        opdracht(TOON)
        time.sleep(2)
        for monitor in ["ether", "voorbeeld"]:
            (o.uitmap / f"herstart-{monitor}.jpg").write_bytes(vraag(f"/api/zaalbeeld?monitor={monitor}"))
        vakken["herstart"] = (begin - nul, time.monotonic() - nul)
        ether.send_signal(signal.SIGTERM)
        ether.wait()
        for naam, (van, tot) in vakken.items():
            rapport["momenten"][naam] = tijden(tijdenlog, van, tot)
        (o.uitmap / "rapport.json").write_text(json.dumps(rapport, indent=1))
        print(json.dumps(rapport, indent=1))
    finally:
        for proces in processen:
            if proces.poll() is None:
                proces.terminate()
                proces.wait()
        shutil.rmtree(werk)


if __name__ == "__main__":
    main()
