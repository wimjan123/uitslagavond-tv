#!/usr/bin/env bash
# PROTOTYPE (wegwerp, #40): bundelt kaart.js + three.js + kaartdata.js in één los index.html.
set -euo pipefail
hier="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
npm init -y >/dev/null
npm install --silent three@0.187.0 esbuild@0.25 >/dev/null
cp "$hier/kaart.js" .
npx esbuild kaart.js --bundle --format=iife --minify --target=safari15,chrome100,firefox100 --outfile=bundel.js --log-level=warning
python3 - "$hier" <<'PY'
import sys, os
hier = sys.argv[1]
sjabloon = open(os.path.join(hier, 'sjabloon.html')).read()
data = open(os.path.join(hier, 'kaartdata.js')).read()
bundel = open('bundel.js').read().replace('</script', '<\\/script')
uit = sjabloon.replace('<!--SCRIPT-->', '<script>\n' + data + '</script>\n<script>\n' + bundel + '</script>')
open(os.path.join(hier, 'index.html'), 'w').write(uit)
print('index.html', len(uit) // 1024, 'kB')
PY
