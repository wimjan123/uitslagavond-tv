#!/usr/bin/env bash
# Maakt het zaalpakket voor de server en de Renderer: het model bouwen, exporteren uit Blender en inpakken.
#
#   ZAAL_MODEL=<modelmap> zaal/maak.sh <uitmap> [extra opties voor export.py]
#
# <uitmap> wordt het zaalpakket en mag nog niet bestaan. De export zelf (`zaal.glb`, `zaal.json`, `licht.json`) blijft
# ernaast staan in <uitmap>-export, voor `zaalkaart.py` en `ruimte.py`.
#
# Nodig: blender (5.2 of nieuwer), python3 (3.11 of nieuwer) met numpy en Pillow, het lettertype DejaVu Sans Bold en
# Rust. Een videokaart is niet nodig: er wordt geen licht gebakken. Is `renderer-heaven` al gebouwd, zet dan INPAKKER op
# dat programma. Met PYTHON kies je een andere python3, zoals die uit een virtualenv.
#
# Het model van de Tweede Kamerzaal is niet openbaar. De modelmap bevat `build.py` (bouwt `blend/zaal.blend`),
# `webexport.py` en `tools/fetch_polyhaven.py`, of al een gebouwde `blend/zaal.blend`. Zie zaal/README.md.
set -euo pipefail

uit=${1:?gebruik: ZAAL_MODEL=<modelmap> zaal/maak.sh <uitmap> [opties]}
shift
zaal=${ZAAL_MODEL:?zet ZAAL_MODEL op de map met het model van de Zaal, zie zaal/README.md}
hier=$(cd "$(dirname "$0")" && pwd)
python=${PYTHON:-python3}
uit=${uit%/}
export_map=$uit-export
if [ -e "$uit" ]; then
  echo "$uit bestaat al: kies een nieuwe map voor het zaalpakket" >&2
  exit 1
fi
"$python" -c 'import numpy, PIL'

if [ -z "${INPAKKER:-}" ]; then
  cargo build --release --locked -p renderer --bin renderer-heaven --manifest-path "$hier/../Cargo.toml"
  INPAKKER=${CARGO_TARGET_DIR:-$hier/../target}/release/renderer-heaven
fi

# gescande materialen (CC0, 44 MB, niet in het model zelf)
if [ -f "$zaal/tools/fetch_polyhaven.py" ] && [ ! -d "$zaal/tex/polyhaven" ]; then
  python3 "$zaal/tools/fetch_polyhaven.py"
fi
# de Zaal bouwen
[ -f "$zaal/blend/zaal.blend" ] || (cd "$zaal" && blender -b --python build.py)

profiel="$zaal/zaal.json"
[ -f "$profiel" ] || profiel="$hier/tweede-kamer.json"

mkdir -p "$export_map"
blender -b --factory-startup "$zaal/blend/zaal.blend" --python-exit-code 1 \
  --python "$hier/export.py" -- --uit "$(cd "$export_map" && pwd)" "$@" --profiel "$profiel"
"$python" "$hier/pak-heaven.py" "$export_map" "$uit" --renderer "$INPAKKER"
echo "Zaal klaar in $uit"
