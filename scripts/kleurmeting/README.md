# Kleurmeting van de Stoelen

Meet of een gekleurde Stoel in beeld de kleur van zijn Partij heeft. Licht, belichting en toonweergave kunnen een kleur donkerder en grijzer maken.

Nodig: een release-build (`cargo build --release -p server -p renderer`), een Zaal, een Stand met de partijlijst en Python met numpy en Pillow, bijvoorbeeld `uv venv /tmp/km && uv pip install --python /tmp/km/bin/python numpy pillow`.

```sh
# de eindstand van de Zetelverdeling renderen en per Partij meten (ΔE2000, lager is beter)
W=$PWD ZAAL=/pad/naar/zaal scripts/kleurmeting/render.sh /tmp/km-uit
/tmp/km/bin/python scripts/kleurmeting/meet.py crates/gedeeld/src/zaalkaart.rs /tmp/km-uit/stand.json "$(ls /tmp/km-uit/reeks/*.png | tail -1)"
```

`render.sh` start een eigen server op `POORT` (standaard 7432) met een kopie van de Stand.

De Renderer heeft geen instelbare kalibratie van het leer. Metingen van de Kleurgolf staan in [crates/renderer/ZAAL.md](../../crates/renderer/ZAAL.md).
