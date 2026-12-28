#!/usr/bin/env bash
# Bouwt één pakket voor alle studiomachines: server, Renderer en dashboard uit dezelfde commit,
# want de server weigert een Renderer met een andere versie. Zie INSTALLEREN.md.
#
#   uitrol/maak-pakket.sh /pad/naar/uit     # maakt uitslagavond-tv-<versie>-linux-x86_64.tar.gz
#
# De Renderer leest de shaders en kleurtabellen van de engine bij het starten van schijf en vertaalt de shaders met Slang.
# Daarom gaan ze mee in het pakket:
#
#   shaders/app      de eigen shaders uit crates/renderer/shaders
#   shaders/engine   de shaders van heaven-engine, uit dezelfde commit als in Cargo.lock
#   assets           agx.heav en film.heav van heaven-engine
#   sdk              de Slang-compiler; de opstartbestanden wijzen HEAVEN_SDK hierheen
#
# Vóór het inpakken draaien de beeldproeven. Die hebben een videokaart nodig (zie INSTALLEREN.md). ZONDER_BEELDPROEF=1
# slaat ze over: gebruik zo'n pakket niet voor een uitzending.
set -euo pipefail

uit=${1:?gebruik: $0 <uitmap>}
repo=$(cd "$(dirname "$0")/.." && pwd)
doel=${CARGO_TARGET_DIR:-$repo/target}
versie=$(git -C "$repo" describe --always --dirty --tags)
naam=uitslagavond-tv-$versie-linux-$(uname -m)

# De bron van een crate van heaven-engine, zoals Cargo.lock die vastlegt.
crate() {
  cargo metadata --format-version 1 --locked --manifest-path "$repo/Cargo.toml" | python3 -I -c '
import json, pathlib, sys
paden = [p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == sys.argv[1]]
if len(paden) != 1:
    sys.exit(f"{sys.argv[1]}: {len(paden)} keer gevonden in cargo metadata")
print(pathlib.Path(paden[0]).parent)' "$1"
}
render=$(crate heaven-render)
shaders=$(realpath "$render/../../shaders")
kleurtabellen=$(realpath "$render/../../assets")

# De Slang-compiler van de engine. Zelfde volgorde als crates/heaven-gpu/build.rs.
if [[ -n "${HEAVEN_SDK:-}" ]]; then
  sdk=$HEAVEN_SDK
elif [[ -n "${HEAVEN_HOME:-}" ]]; then
  sdk=$HEAVEN_HOME/sdk
else
  sdk=${XDG_CACHE_HOME:-$HOME/.cache}/heaven-engine/sdk
fi
slang=slang-$(sed -n 's/^const VERSION: &str = "\(.*\)";$/\1/p' "$(crate heaven-gpu)/src/shader.rs")
for nodig in "$sdk/$slang/bin/slangc" "$sdk/$slang/lib/libslang-compiler.so" "$shaders/shade.slang" \
  "$kleurtabellen/agx.heav" "$kleurtabellen/film.heav" "$repo/crates/renderer/shaders/looks/zaal.slang"; do
  [[ -f "$nodig" ]] || { echo "$nodig ontbreekt: zet de Slang-SDK van heaven-engine klaar, zie INSTALLEREN.md" >&2; exit 1; }
done

# Bouw server en renderer apart zodat de feature-set van `renderer` gelijk blijft aan
# `cargo test --release -p renderer` in `beeldproeven.py` (voorkomt dubbel bouwen).
cargo build --release --locked -j "${JOBS:-8}" -p server --manifest-path "$repo/Cargo.toml"
cargo build --release --locked -j "${JOBS:-8}" -p renderer --manifest-path "$repo/Cargo.toml"
(cd "$repo/dashboard" && npm ci --no-audit --no-fund && npm run build)

mkdir -p "$uit"
werk=$(mktemp -d "$uit/.$naam.XXXX")
trap 'rm -rf "$werk"' EXIT
# Test de zojuist gebouwde programma's voordat er een pakket kan ontstaan.
if [[ "${ZONDER_BEELDPROEF:-}" == 1 ]]; then
  echo "LET OP: beeldproeven overgeslagen (ZONDER_BEELDPROEF=1)" >&2
else
  (
    CARGO_TARGET_DIR=$(realpath "$doel")
    UITSLAGAVOND_BEWIJS=$(realpath "$werk")/bewijs
    export CARGO_TARGET_DIR UITSLAGAVOND_BEWIJS BIN="$CARGO_TARGET_DIR/release"
    cd "$repo"
    python3 scripts/beeldproeven.py --release volledig
  )
fi
p=$werk/$naam
mkdir -p "$p/bin" "$p/linux"
cp "$doel/release/uitslagavond-server" "$doel/release/uitslagavond-renderer" "$p/bin/"
cp -r "$repo/dashboard/dist" "$p/dashboard"
# `app::instelling` in de Renderer zoekt deze mappen naast bin/.
mkdir -p "$p/shaders" "$p/assets" "$p/sdk/$slang/bin"
cp -r "$repo/crates/renderer/shaders" "$p/shaders/app"
cp -r "$shaders" "$p/shaders/engine"
cp "$shaders/../LICENSE" "$shaders/../NOTICE" "$p/shaders/"
cp "$kleurtabellen/agx.heav" "$kleurtabellen/film.heav" "$p/assets/"
cp "$sdk/$slang/bin/slangc" "$p/sdk/$slang/bin/"
cp -a "$sdk/$slang/lib" "$p/sdk/$slang/lib"
for licentie in "$sdk/$slang"/LICENSE*; do
  [[ ! -e "$licentie" ]] || cp -r "$licentie" "$p/sdk/$slang/"
done
"$p/sdk/$slang/bin/slangc" -version
# Startbestanden voor de server: de uitslag van 2025 en het Stoelenplan (kopieer ze naar ~/uitslagavond).
mkdir -p "$p/start"
cp "$repo"/cijfers/*.json "$repo"/stoelenplan/*.json "$p/start/"
cp "$repo"/uitrol/linux/* "$p/linux/"
cp "$repo/uitrol/installeer.sh" "$repo/uitrol/controleer-zaal.sh" "$repo/uitrol/INSTALLEREN.md" "$p/"
echo "$versie" > "$p/VERSIE"
# Het pakket zelf, zoals op een nieuwe machine: met een lege cache en alleen de meegeleverde shaders en compiler.
if [[ "${ZONDER_BEELDPROEF:-}" != 1 ]]; then
  XDG_CACHE_HOME=$(realpath "$werk")/cache HEAVEN_HOME='' HEAVEN_SDK=$(realpath "$p")/sdk BIN=$(realpath "$p")/bin \
    "$repo/scripts/renderer-beeld.sh" "$werk/bewijs-pakket"
fi
tar -C "$werk" -czf "$uit/$naam.tar.gz" "$naam"
echo "$uit/$naam.tar.gz"
