#!/usr/bin/env bash
# Lokaal alleen de exports. CI geeft zijn bestaande testopdracht mee en bouwt zo niets dubbel.
set -euo pipefail

cd "$(dirname "$0")/.."
if [[ $# -eq 0 ]]; then
  set -- scripts/cargo-werk.sh test --quiet --locked -p gedeeld --lib --test integratie -- export_bindings_ _voor_het_dashboard
fi

# Een lege map maakt ook bestanden zichtbaar die Rust niet meer schrijft.
TS_RS_EXPORT_DIR=$(mktemp -d)
export TS_RS_EXPORT_DIR
trap 'rm -rf -- "$TS_RS_EXPORT_DIR"' EXIT
"$@"
diff -ru dashboard/src/typen "$TS_RS_EXPORT_DIR" || {
  echo "Werk dashboard/src/typen bij met cargo test --locked -p gedeeld en controleer welke bestanden zijn vervallen." >&2
  exit 1
}
