"""Meet de mediaan van vaste 5 x 5 vakjes in de 1080p-beelden van de GPU-proeven."""
import argparse
import csv
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageStat

# De vijf invoerkleuren van graphic::proef::avond_kleurproef, daarna de kleuren
# uit kaart::proef en een controlepunt op het glas met een gekleurde achtergrond.
ROOD, GROEN, BLAUW, ORANJE, GRIJS = "#ee0011", "#00ae41", "#0a2cca", "#ff8c17", "#d0d0d0"
LEER = {
    "150-A": [(1596, 752, ROOD), (1100, 608, GROEN), (864, 600, BLAUW), (620, 520, ORANJE), (340, 736, GRIJS)],
    "150-S": [(1836, 556, ROOD), (1408, 616, GROEN), (840, 680, BLAUW), (212, 856, ORANJE)],
    "75-A": [(520, 484, ROOD), (508, 636, GROEN), (400, 776, BLAUW), (1348, 564, ORANJE), (1620, 776, GRIJS)],
    "75-S": [(988, 556, ROOD), (504, 956, GROEN)],
}
PUNTEN = {
    **{f"leer-{stand}-{kracht}": punten for stand, punten in LEER.items() for kracht in (0, 50, 100)},
    "kaart-provincie-utrecht": [(788, 380, "#c4122f")],
    "videowand-kaart-utrecht": [(736, 320, "#1f4e9c"), (832, 400, "#d0302b"),
                                 (880, 848, "#94c11f"), (1604, 852, "#d0302b")],
    "glas-aan": [(788, 604, ""), (952, 492, ""), (1032, 648, "")],
}


def gecomprimeerd(pad):
    """Eén stilstaand beeld via een H.264-intraframe en 4:2:0, geen meting van de HDMI-keten."""
    basis = ["ffmpeg", "-v", "error", "-threads", "1"]
    pakket = subprocess.check_output(basis + ["-i", str(pad), "-frames:v", "1", "-pix_fmt", "yuv420p",
                                            "-c:v", "libx264", "-threads", "1", "-crf", "20", "-f", "h264", "-"])
    rgb = subprocess.check_output(basis + ["-i", "-", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"], input=pakket)
    return Image.frombytes("RGB", (1920, 1080), rgb)


def staal(beeld, x, y):
    rgb = ImageStat.Stat(beeld.crop((x - 2, y - 2, x + 3, y + 3))).median
    return "#%02x%02x%02x" % tuple(rgb[:3])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("map", type=Path)
    parser.add_argument("--h264", action="store_true", help="meet ook na een H.264-compressieproef met ffmpeg")
    args = parser.parse_args()
    uit = csv.writer(sys.stdout)
    uit.writerow(["beeld", "x", "y", "invoer", "renderer", "h264"])
    for naam, punten in PUNTEN.items():
        pad = args.map / (naam + ".png")
        with Image.open(pad) as beeld:
            if beeld.size != (1920, 1080):
                parser.error(f"{pad} is geen 1080p-beeld")
            proef = gecomprimeerd(pad) if args.h264 else None
            for x, y, kleur in punten:
                uit.writerow([naam, x, y, kleur, staal(beeld, x, y), staal(proef, x, y) if proef else ""])


if __name__ == "__main__":
    main()
