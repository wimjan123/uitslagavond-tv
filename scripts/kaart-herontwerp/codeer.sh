#!/bin/bash
# Codeert de animatics als uitzend-achtige H.264 (4:2:0, 8 Mbit/s, 25 beelden/s) en meet de
# PSNR tegen het ongecodeerde beeld (experiment 8: nevelruis en codering).
set -e
W=${KAART_ONTWERP:-/tmp/kaart-herontwerp}
mkdir -p $W/clips
codeer() { # map naam
  [ -d "$1/animatic" ] || return 0
  ffmpeg -y -loglevel error -framerate 25 -i "$1/animatic/%05d.png" -c:v libx264 -pix_fmt yuv420p -b:v 8M -maxrate 8M -bufsize 8M -preset medium -tune film "$W/clips/$2.mp4"
  psnr=$(ffmpeg -loglevel info -framerate 25 -i "$1/animatic/%05d.png" -i "$W/clips/$2.mp4" -lavfi "[0:v]format=yuv420p[a];[a][1:v]psnr" -f null - 2>&1 | grep -o "average:[0-9.inf]*" | tail -1)
  echo "$2 $psnr"
}
codeer $W/voor voor
codeer $W/na na
for d in $W/var/*; do codeer "$d" "$(basename $d)"; done
# naast elkaar: voor | na
ffmpeg -y -loglevel error -i $W/clips/voor.mp4 -i $W/clips/na.mp4 -filter_complex "[0:v]scale=960:540[a];[1:v]scale=960:540[b];[a][b]hstack" -c:v libx264 -pix_fmt yuv420p -crf 20 $W/clips/voor-na-naast-elkaar.mp4
