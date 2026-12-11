"""Bouwt de kijktest-kit: een HTML-pagina die per vraag 3 seconden een beeld of clip toont en
dan de vraag stelt. Elke tester ziet per vraag de oude of de nieuwe kaart, om en om naar
testernummer, zodat elke vraag even vaak met beide wordt beantwoord."""
import json, os, shutil, subprocess, sys
from pathlib import Path
W = Path(os.environ.get("KAART_ONTWERP", "/tmp/kaart-herontwerp"))
uit = Path(sys.argv[1])
(uit / "media").mkdir(parents=True, exist_ok=True)
def still(versie, naam):
    bron = W / versie / "beelden" / f"{naam}.png"
    if not bron.exists(): return None
    doel = uit / "media" / f"{versie}-{naam}.jpg"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(bron), "-q:v", "3", str(doel)], check=True)
    return f"media/{doel.name}"
def clip(versie, van, tot, naam):
    bron = W / versie / "animatic"
    if not bron.exists(): return None
    doel = uit / "media" / f"{versie}-{naam}.mp4"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "25", "-start_number", str(van), "-i", str(bron / "%05d.png"),
                    "-frames:v", str(tot - van), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-b:v", "8M", str(doel)], check=True)
    return f"media/{doel.name}"
vragen = [
    ("nl-0400", "Welke partij is de grootste in Gelderland?", "BBB"),
    ("nl-0400", "Welke partij is de grootste in Noord-Brabant?", "PRO"),
    ("nl-2100", "In hoeveel Provincies is al een partij de grootste?", "3 (Noord-Holland, Zuid-Holland, Flevoland)"),
    ("nl-0200", "Welke Provincies hebben nog geen cijfers?", "Drenthe, Zeeland, Noord-Brabant, Limburg"),
    ("nl-0200", "Zijn de kleuren op deze kaart de uitslag, of kan het nog veranderen?", "Kan nog veranderen: overal een tussenstand"),
    ("nl-gemengd", "Welke Provincies hebben al een (voorlopige) uitslag?", "Groningen, Utrecht, Zeeland"),
    ("utrecht-0400", "Welke partij is de grootste in de stad Utrecht?", "PRO"),
    ("nl-0400-winst-pro", "Won of verloor PRO in Fryslân?", "Won (+1 zetel tegen 2023)"),
]
proeven = []
for naam, vraag, antwoord in vragen:
    v = {"voor": still("voor", naam), "na": still("na", naam)}
    if v["voor"] and v["na"]:
        proeven.append({"id": naam, "vraag": vraag, "antwoord": antwoord, "media": v, "soort": "beeld"})
c = {"voor": clip("voor", 100, 175, "0200-naar-0400"), "na": clip("na", 100, 175, "0200-naar-0400")}
if c["voor"] and c["na"]:
    proeven.append({"id": "clip-0200-0400", "vraag": "Wat veranderde er op de kaart?", "antwoord": "Alle Provincies kregen hun voorlopige uitslag; Groningen en Noord-Brabant werden PRO, Drenthe, Zeeland en Limburg BBB", "media": c, "soort": "clip"})
html = (Path(__file__).parent / "kijktest.html").read_text().replace("__PROEVEN__", json.dumps(proeven, ensure_ascii=False))
(uit / "index.html").write_text(html)
(uit / "LEESMIJ.txt").write_text("""Kijktest kaart uitslagavond

Doel: meten of mensen die de kaart niet kennen in 3 seconden kunnen aflezen wat de kaart zegt,
met de oude kaart (variant B) en de nieuwe.

Opzet
1. Zet index.html op een tv (volledig scherm, F11) en laat de tester op een paar meter zitten.
2. Vul een testernummer in (1, 2, 3, ...). Oneven en even nummers zien per vraag de andere kaart,
   zodat elke vraag met beide kaarten wordt beantwoord.
3. Per vraag: het beeld staat 3 seconden in beeld, dan verschijnt de vraag. De tester antwoordt
   hardop, jij typt het antwoord in.
4. Na de laatste vraag staat er een tabel (CSV) die je kunt kopiëren. Daarin staat ook het juiste
   antwoord, zodat je goed of fout kunt scoren.

Minstens 4 testers (twee oneven, twee even) geven per vraag twee antwoorden per kaart.
Alle cijfers zijn fictief (repetitie Provinciale Staten 2027).
""")
print(f"{len(proeven)} vragen in {uit}")
