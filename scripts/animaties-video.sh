#!/usr/bin/env bash
# Beeldenreeksen van de animaties: van elk vast Sjabloon het in beeld komen als MP4 (50 beelden per seconde)
# en als overzichtsblad met twaalf beelden, uit een Renderer zonder venster.
#
#   scripts/animaties-video.sh <nieuwe map>        UITSLAGAVOND_ALLEEN=titelkaart,... kiest er een paar
#
# De proef `bewijsbeelden` schrijft van elk Sjabloon een draaiboek naar <map>. `renderer-heaven graphic reeks`
# tekent dat, en ffmpeg maakt <map>/animaties/<sjabloon>.mp4 en <map>/animaties/<sjabloon>-overzicht.png.
# Nodig: de videokaart van de beeldproeven (zie scripts/beeldproeven.py) en ffmpeg. Alle cijfers en namen zijn
# voorbeeldgegevens.
set -euo pipefail

mkdir -p "${1:?geef een map}"
map=$(realpath "$1")
cargo build --release --locked -p renderer
UITSLAGAVOND_BEWIJS="$map" cargo test --locked -p renderer --release --lib -- --ignored graphic::proef::bewijsbeelden
mkdir -p "$map/animaties" "$map/bestanden"
for boek in "$map"/*.json; do
  "${CARGO_TARGET_DIR:-target}/release/renderer-heaven" graphic reeks \
    "$boek" "$map/bestanden" "$map/animaties/$(basename "$boek" .json)"
done

for reeks in "$map"/animaties/*/; do
  naam=$(basename "$reeks")
  aantal=$(ls "$reeks" | wc -l)
  ffmpeg -loglevel error -y -framerate 50 -i "$reeks/%04d.png" \
    -c:v libx264 -pix_fmt yuv420p -crf 18 "$map/animaties/$naam.mp4"
  # twaalf beelden, gelijk verdeeld over de reeks, in een raster van 4 bij 3
  stap=$(( (aantal + 11) / 12 ))
  ffmpeg -loglevel error -y -i "$reeks/%04d.png" \
    -vf "select='not(mod(n\,$stap))',scale=640:-1,tile=4x3:padding=4" -frames:v 1 \
    "$map/animaties/$naam-overzicht.png"
  echo "$naam: $aantal beelden"
done
