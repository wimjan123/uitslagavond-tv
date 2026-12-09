"""Schrijf het zaalprofiel naast het geëxporteerde zaalmodel."""

import json
from pathlib import Path


def lees_profiel(pad):
    return json.loads(Path(pad).read_text(encoding="utf-8"))


def controleer_model(profiel, stoelnamen):
    namen = {f"Stoel_{s['vak']}_{s['rij']}_{s['nummer']}" for plek in profiel["stoelen"] for s in [plek["stoel"]]}
    model = set(stoelnamen)
    aantal = profiel["stoelaantal"]
    if len(namen) != aantal or model != namen:
        raise ValueError(f"Stoelen komen niet overeen met het zaalprofiel: "
                         f"ontbreken {sorted(namen - model)}, extra {sorted(model - namen)}")
    if sorted(profiel["stoelvolgorde"]) != list(range(aantal)):
        raise ValueError("stoelvolgorde moet elke stoelindex precies eenmaal bevatten")


def schrijf_profiel(profiel, uitvoermap):
    pad = Path(uitvoermap) / "zaal.json"
    tijdelijk = pad.with_suffix(".json.nieuw")
    tijdelijk.write_text(json.dumps(profiel, ensure_ascii=False, separators=(",", ":"), allow_nan=False) + "\n",
                         encoding="utf-8")
    tijdelijk.replace(pad)
