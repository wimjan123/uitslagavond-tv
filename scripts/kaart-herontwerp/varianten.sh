#!/bin/bash
# Draait de proefbank van de Kaart voor het ontwerp en elke variant (docs/kaart-herontwerp.md).
# De labelstijlen (gloed, schaduw) en de nevelruis zijn na het experiment uit de code gehaald;
# hun uitkomsten staan in het verslag.
set -o pipefail
cd "$(git rev-parse --show-toplevel)"
W=${KAART_ONTWERP:-/tmp/kaart-herontwerp}
rm -rf $W/na $W/var
run() { # naam variant tests
  echo "== $1 ($2)"
  UITSLAGAVOND_ONTWERP=$W/$1 UITSLAGAVOND_VARIANT="$2" cargo test -q -p renderer -- --ignored --test-threads=1 $3 2>&1 | grep -E "test result|panicked"
}
run na "" proef_kaartontwerp
for v in grenzen=alles grenzen=binnen:0 grenzen=binnen:0.4 sluier=0 sluier=0.35 dim_oud=1 dim_kleur=0.3; do
  run "var/${v//[=:]/-}" "$v" proef_kaartontwerp_beelden
done
for v in overgang_s=0.5 overgang_s=1.4 front=0; do
  run "var/${v//[=:]/-}" "$v" proef_kaartontwerp_animatic
done
echo "== bestaande kaartproeven"
UITSLAGAVOND_BEWIJS=$W/bewijs-na cargo test -q -p renderer -- --ignored --test-threads=1 proef_kaart:: 2>&1 | grep -E "test result|panicked|FAILED"
