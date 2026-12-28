"""Eén headless meting onder het GPU-slot. Lees het piekgeheugen van het kind via wait4."""

import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path


def kaart():
    cmd = ["nvidia-smi", "--query-gpu=name,memory.free,utilization.gpu", "--format=csv,noheader,nounits"]
    naam, vrij, druk = subprocess.check_output(cmd, text=True).splitlines()[0].split(",")
    return {"kaart": naam, "vrij_mib": int(vrij), "belasting": int(druk)}


def meet(renderer, pakket, proef, doel):
    subprocess.run(["nvidia-smi", "dmon", "-s", "u", "-c", "2"], check=True, capture_output=True)
    voor = kaart()
    if voor["vrij_mib"] < 3072 or voor["belasting"] >= 10:
        raise SystemExit(f"Geen rustige kaart voor {proef}: {voor}")
    with (
        tempfile.TemporaryFile(mode="w+") as uitvoer,
        subprocess.Popen(["nvidia-smi", "pmon", "-s", "m"], stdout=uitvoer) as monitor,
    ):
        try:
            proc = subprocess.Popen([renderer, "meet", pakket, proef, doel])
            _, status, gebruik = os.wait4(proc.pid, 0)
        finally:
            monitor.terminate()
            monitor.wait()
        uitvoer.seek(0)
        log = uitvoer.read()
    proc.returncode = os.waitstatus_to_exitcode(status)
    if proc.returncode:
        raise SystemExit(proc.returncode)
    # Het laatste meetvenster bevat de Renderer zelf. Neem de volgende volledige seconde.
    na = subprocess.run(
        ["nvidia-smi", "dmon", "-s", "u", "-c", "2"], check=True, capture_output=True, text=True
    )
    (doel / "belasting.txt").write_text(na.stdout)
    na = kaart()
    verslag = json.loads((doel / "rapport.json").read_text())
    regels = [r.split() for r in log.splitlines() if not r.startswith("#")]
    vram = [int(r[3]) for r in regels if len(r) >= 4 and r[1] == str(proc.pid) and r[3].isdigit()]
    verslag.update(voor=voor, na=na, ram_bytes=gebruik.ru_maxrss * 1024, proces_mib=vram)
    (doel / "meting.json").write_text(json.dumps(verslag, indent=2))
    print(verslag, flush=True)
    if na["belasting"] >= 10:
        raise SystemExit("Kaart na afloop te druk, herhaal de meting in een nieuwe map")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("renderer")
    parser.add_argument("pakket")
    parser.add_argument("proef", choices=["kleurgolf", "rit", "persoon"])
    parser.add_argument("doel", type=Path)
    meet(**vars(parser.parse_args()))
