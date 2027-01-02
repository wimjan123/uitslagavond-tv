# De Zaal voor de Renderer

Geef `ZAAL_MODEL` de map met het Blender-model. Lever `blend/zaal.blend` aan of bouw het met `build.py` in die map. Als de modelmap `webexport.py` of `tools/fetch_polyhaven.py` bevat, gebruikt de export die voor gescande materialen. Het model van de Tweede Kamer staat in de privé-repository `wimjan123/blender-kit`.

Zet het bronprofiel in `$ZAAL_MODEL/zaal.json`. Voor een bestaande modelmap van de Tweede Kamer volstaat het meegeleverde [standaardprofiel](tweede-kamer.json). `maak.sh` exporteert het model uit Blender, controleert de Stoelnamen en pakt de Zaal in voor de Renderer. Er wordt geen licht gebakken: de Renderer rekent licht, schaduw en spiegelingen zelf uit.

```sh
ZAAL_MODEL=/pad/naar/model zaal/maak.sh /pad/naar/zaal
uitslagavond-server --zaal /pad/naar/zaal
uitslagavond-renderer --rol ether --zaal /pad/naar/zaal
```

`/pad/naar/zaal` is het zaalpakket en mag nog niet bestaan. De export waaruit het gemaakt is, blijft ernaast staan in `/pad/naar/zaal-export`.

Geef de server en alle Renderers hetzelfde zaalpakket. `UITSLAGAVOND_ZAAL` is de omgevingsvariabele voor dezelfde map. Zonder profiel gebruikt de software de Tweede Kamer. Zonder `--zaal` of `UITSLAGAVOND_ZAAL` tekent de Renderer de Graphics op een effen achtergrond.

## De Eerste Kamer gebruiken

Start de server met `--eerste-kamer-zaal /pad/naar/eerste-kamer` of stel
`UITSLAGAVOND_EERSTE_KAMER_ZAAL` in. De map bevat `zaal.json` uit de export.
Open **Systeem** in het dashboard en kies **Provinciale Staten** terwijl de Ether leeg is.
Start de Renderers met `--zaal /pad/naar/eerste-kamer`. Na een moduswissel start je Renderers met
een 3D-model opnieuw met de map bij de gekozen Zaal.

Voor een repetitie zonder 3D-model kun je de server en Renderers zonder zaalmappen starten.
De server gebruikt dan in **Provinciale Staten** het [synthetische profiel](eerste-kamer-proef.json).
Het profiel vult elke positie van middenpad naar wand, links naar de regering, rechts terug
naar de Voorzitter en als laatste de voorzittersstoel. De meerderheidslijn ligt in het middenpad.

Nodig: `blender` (5.2 of nieuwer, zonder scherm met `-b`), Rust, `python3` (3.11 of nieuwer) met NumPy en Pillow, en het lettertype DejaVu Sans Bold voor het getal op de vloer. Een videokaart is niet nodig. Staan NumPy en Pillow in een virtualenv, geef die Python dan mee met `PYTHON=/pad/naar/venv/bin/python`.

## Formaat van zaal.json

`zaal.json` is UTF-8 JSON. Gebruik meters en de assen van glTF. Y wijst omhoog. Voor Blender-coördinaten `(x, y, z)` wordt dat `(x, z, -y)`. Het [proefprofiel met 75 Stoelen](tests/afwijkend.json) laat de vereiste velden zien.

| Veld | Betekenis |
|---|---|
| `versie`, `naam` | Formaatversie `1` en een stabiele sleutel voor de Zaal. De server bewaart bewerkte vaste camera's per geladen Zaal zolang de sleutel gelijk blijft. |
| `stoelaantal`, `meerderheid` | Aantal Stoelen en het aantal Zetels voor een Meerderheid. |
| `stoelen` | Lijst met per Stoel `stoel: {vak, rij, nummer}` en `positie: [x,y,z]` bovenaan de rugleuning. Gebruik positieve nummers van 1 tot 255. De bijbehorende mesh heet `Stoel_<vak>_<rij>_<nummer>`. De lijstvolgorde is de index van de stoelkleuren in de Stand. |
| `stoelvolgorde` | Uitslagindeling als een permutatie van de indices in `stoelen`, beginnend bij index 0. De lijst bepaalt de vulvolgorde en de volgorde van de Kleurgolf. |
| `materialen` | `basiskleur` als sRGB-hex, exacte materiaalnamen in `bekleding`, en `ruwheid` en `glans` van de bekleding. Alleen de genoemde bekleding op een Stoel krijgt partijkleuren. Met `bies` en `naad` kun je optioneel delen van de bekleding dezelfde kleurovergang geven in een donkere tint. `stoel_gebakken` uit oudere profielen mag blijven staan; de Renderer gebruikt het niet. |
| `kleurkracht_dimfactor` | Omgevingslicht bij maximale Kleurkracht, tussen 0 en 1, met 0 exclusief. Bij gekleurde Stoelen is het licht `factor ^ (Kleurkracht / 100)`. Bij Kleur uit is het licht 1. |
| `schil` | Vanaf `plafond_y` of `voor_z` hoort een punt bij de schil. Een camera op of voorbij die grens ziet de schil niet. `naamvoorvoegsels` markeert losse schilobjecten. `studioverloop: [vanaf_y, helemaal_y]` is optioneel. |
| `vliegruimte` | `achterwand` is `rond` of `recht`. Bij `rond` is `straal` de radius om de oorsprong. Bij `recht` is het de diepte vanaf z=0. `voor_halve_breedte` geldt bij een rechte zaal ook achter z=0. `voor_diepte` is de voorwand op +z. |
| `vliegruimte.vloer_rond`, `vloer_voor`, `vloer_overgang`, `plafond` | De vloer achter is een lijst van paren `[afstand, hoogte]`, oplopend op afstand. Bij een rechte zaal meet de afstand langs -z. Rond z=0 mengt de server over `vloer_overgang` meter naar `vloer_voor`. `plafond` is de maximale hoogte vóór de helling naar de studio. |
| `vliegruimte.studio`, `route_midden` | `studio` geeft `helling_van` op de z-as en de uiterste `hoogte`, `diepte` en `vloer` achter de voorwand. `route_midden` is het punt waar camera-overgangen naartoe buigen. |
| `standpunten` | A, S, D, F, G, H en `boven-het-paneel` als [Standpunt](../dashboard/src/typen/Standpunt.ts), met `vast: true`. `draai`, `helling` en `beeldhoek` zijn radialen. De lens gebruikt de verticale beeldhoek. |
| `cameraritten` | Q, W, E, T, Y, U als [Camerarit](../dashboard/src/typen/Camerarit.ts), met `vast: true`. Vul `opname` met minstens twee punten `[x,y,z,draai,helling,beeldhoek]` op 100 Hz. De hoeken zijn radialen. |
| `meerderheidslijn`, `meerderheidsgetal`, `vloertreden` | Optionele lijn als minstens twee punten op de vloer, plek van het getal en maatvoering van de treden voor de vloerbelichting. `vloertreden` bevat `vanaf`, `diepte`, `hoogte` en `aantal`. |

`materialen.afwerking` wijst namen of voorvoegsels met `*` toe aan `verzadiging`, lineaire RGB-factoren `kleur`, optionele `ruwheid`, `glans` en `metaal`, en factoren voor `contrast`, `fijner` en `relief`. De optionele lagen `lak` en `vezels` lopen van 0 tot 1. Lak geeft een tweede, scherpe reflectie boven het materiaal. Vezels vangen strijklicht op textiel. `nerfvariatie` verschuift de houtnerf per draaipunt en bepaalt de maximale relatieve helderheidsafwijking van 0 tot 1. Met `opaalglas: true` laat de rand van een lichtgevende buis minder licht door. Een exacte naam gaat voor een voorvoegsel. Bij meerdere passende voorvoegsels geldt de langste. `tinten` stelt per materiaal een hexkleur en optionele helderheidsfactor in. `desaturatie` stelt in hoeveel verzadiging een materiaal bij partijkleuren verliest. `verborgen` noemt delen van `Zaal_Vast` die de Renderer weglaat. `emissie` en `emissiefactor` regelen stralende materialen. `stoelwapen` benoemt het embleem dat bij een close-up wordt gedempt. Past de afbeelding op de rugleuning, dan bewaart de inpakker de afdruk in een tweede set textuurcoördinaten op het leer. Het midden blijft het scherpstelpunt. Bij een afwijkende indeling blijft het eigen vlak behouden. Een textuur op `naad` levert het contrast van de draad bij elke partijkleur. `neutrale_bekleding` stelt de helderheid in waarmee bekleding buiten de Stoelen vergrijst.

Optionele `camerabewegingen` beschrijven gerichte overzichtsritten bij Graphics, zoals `zaal-opbouw` en `paneel-indalen`. Elk segment bevat `tot` als oplopende voortgang tot 1, `zacht: [start, stop]` en twee opstellingen `begin` en `einde`. `standpunt` verwijst via `letter` naar een vast Standpunt. `stand` bevat een positie en hoeken in graden. `richting` bevat een positie, doel en beeldhoek in graden, met optionele offsets `variatie: [positie, doel, beeldhoek]` voor de omvang van de coalitie. Zonder baan gebruikt de server A of Totaal boven het paneel. `aanschuif_vanaf: [x,z]` en `aanschuif_voor_z` zijn optionele grenzen voor gerichte partijshots.

`stoelhoogte` en `stoelvoet_voor` geven in meters de voetpositie ten opzichte van de gemeten rugleuning. `materialen.opbouwkleur` geeft de optionele wachtkleur bij Opbouw. `titellicht` bevat `spot`, `doel` en `vloerplek`. Met `sleutellicht` kun je de grenzen voor close-uplicht opgeven via `voor_z`, `straal`, `plafond_y`, optioneel `laag_voor: [z, hoogte]` en `laag_achter: [afstand, hoogte]`. Zonder die grenzen gebruikt het close-uplicht de vliegruimte. `schil.studio_stil_y` geeft optioneel de hoogte waarop de Renderer een langzame camerabeweging in de studio als rustig genoeg voor de Meerderheidslijn beschouwt.

`export` bevat optionele Blender-instellingen voor normalen en lampen. `lichtschalen` en `lichtinstellingen` passen lampen uit het model aan, `baklampen` hangt een spot onder elk armatuur waarvan de naam past, en `emissie` laat het daglicht stralen. Het Tweede Kamer-profiel laat alle sleutels zien. Zonder `export` blijven de lampen op de waarden uit het Blender-model.

## Waarom niet in Git

Het model is niet openbaar en het zaalpakket is te groot voor de gewone Git-geschiedenis. Daarom staan alleen de export en het inpakken in Git. `manifest.json` in het pakket noemt de sha256 van elk bestand, zodat je met `uitrol/controleer-zaal.sh` kunt nagaan of een kopie klopt.

CI heeft geen videokaart en geen Zaal. De proeven met de echte Zaal draai je zelf: `UITSLAGAVOND_ZAAL=/pad/naar/zaal python3 scripts/beeldproeven.py zaal`.

## Wat `maak.sh` doet

1. De Zaal bouwen in Blender (`build.py` uit de modelmap) met de gescande materialen van Poly Haven.
2. **Normalen draaien per los onderdeel** (`export.py`). Een gesloten vorm die binnenstebuiten staat draait om. Voor een open vlak kijkt een ray cast een paar centimeter voor en achter het vlak: raakt de voorkant ander materiaal en is de achterkant vrij, dan draait het vlak om. Zo wijst het front van de interruptiebalk niet de holte van 14 mm in. Beslist de ray cast niets, dan geldt: van het midden van de zaal af is verkeerd om.
3. Alle vaste delen samenvoegen tot `Zaal_Vast`. Stoelen, lampen en andere kopieën blijven los.
4. De lampen op de sterkte uit het zaalprofiel zetten en ze met `zaal.glb` en `zaal.json` wegschrijven.
5. **Inpakken** (`pak-heaven.py`): materialen uit het profiel toepassen, de schil langs `plafond_y` en `voor_z` lossnijden, en vormen, texturen en lampen omzetten naar het formaat van heaven-engine. `renderer-heaven pak` comprimeert ze.

Heb je al een export, dan hoef je Blender niet opnieuw te draaien:

```sh
cargo build --release --locked -p renderer
python3 zaal/pak-heaven.py /pad/naar/zaal-export /pad/naar/zaal --renderer target/release/renderer-heaven
```

De tests staan in `zaal/tests`: `python3 -m unittest discover -s zaal/tests`.

## Uitvoer

De export, in `/pad/naar/zaal-export`:

| Bestand | Inhoud |
|---|---|
| `zaal.glb` | Het model. Elke Stoel heet `Stoel_<vak>_<rij>_<nummer>`. |
| `zaal.json` | Het zaalprofiel. |
| `licht.json` | Plek, richting, kleur, bundel en sterkte per lamp. Voor spots en puntlichten geeft `straal` de straal in meters. Voor vlaklicht bevat `vlak` de twee halve zijden in glTF-wereldassen. Bij oudere pakketten leidt de Renderer de afmetingen af uit de naam. De lampnamen uit `export.indirect` krijgen `indirect: true`, zodat invullicht geen extra lichtbron in de spiegeling tekent. |
| `standpunten.json` | De camera's uit het model in de assen van glTF. De hoofdcamera achter de Voorzitter is `zaal-3`. |
| `manifest.json` | Driehoeken, Stoelen, omgedraaide onderdelen en de sha256 van elk bestand. |

Het zaalpakket, in `/pad/naar/zaal`:

| Bestand | Inhoud |
|---|---|
| `zaal.json` | Het zaalprofiel voor de server en de Renderer. |
| `zaal.heav` | De onderdelen, materialen, texturen en lampen van de Zaal. |
| `raw/` | De vormen en texturen. De Renderer heeft ze nodig, ook naast `baked/`. |
| `baked/` | Dezelfde vormen en texturen, gecomprimeerd. Na het kopiëren naar een andere machine maakt de Renderer ze daar bij de eerste start opnieuw. |
| `manifest.json` | De sha256 van elk bestand in het pakket, behalve die in `baked/`. |

Hoe de Renderer de Zaal belicht en wat daaraan gemeten is, staat in [crates/renderer/ZAAL.md](../crates/renderer/ZAAL.md).

## Plattegrond voor server en dashboard

`zaalkaart.py` haalt uit `zaal.glb` waar de 150 Stoelen en de 18 hanglampen staan en schrijft dat als Rust-code naar `crates/gedeeld/src/zaalkaart.rs`. Het dashboard gebruikt die gegevens voor de plattegrond van de Tweede Kamer (`cargo test -p gedeeld` zet het in `dashboard/src/typen/zaalkaart.ts`). Werk bij een modelwijziging ook `stoelen` en `stoelvolgorde` in het zaalprofiel bij.

```sh
blender -b --factory-startup --python-exit-code 1 --python zaal/zaalkaart.py -- /pad/naar/zaal-export/zaal.glb crates/gedeeld/src/zaalkaart.rs
rustfmt --edition 2024 crates/gedeeld/src/zaalkaart.rs
```

Een beeldenreeks van een camera-overgang met de echte Zaal maakt `scripts/camera-reeks.sh <zaalmap> <uitmap> A G`.

Een beeldenreeks van de kleurgolf tussen twee sets (voorbeeldgegevens) maakt `scripts/kleurgolf-reeks.sh <zaalmap> <uitmap>`. Een overzicht van alle Stoelen binnen de onzichtbare ruimte: `STAND='{"positie":[0,4.5,2.0],"draai":0,"helling":-0.55,"beeldhoek":1.75}'`.

## De onzichtbare ruimte van de camera

`ruimte.py` tekent de ruimte waarin de camera mag vliegen in Blender naast het model: vloer net boven de banken (30 cm boven het hoogste van banken en tafels, ook 60 cm opzij), wanden 10 cm binnen de muren, plafond 50 cm onder de laagste hanglamp. Losse voorwerpen tellen niet mee (microfoons, schermen, de katheder). Het meet de Zaal met stralen, schrijft de gemeten maten naar JSON en bewaart `ruimte.blend` met het model en de ruimte, plus twee beelden van boven en opzij. Werk bij een modelwijziging ook `stoelen` en `stoelvolgorde` in het zaalprofiel bij.

```sh
blender -b --factory-startup --python-exit-code 1 --python zaal/ruimte.py -- \
    /pad/naar/zaal-export/zaal.glb crates/gedeeld/src/ruimte.json /pad/naar/uitmap
```

De tests van de server controleren dat de ruimte onder alle hanglampen ligt, dat de vloer boven elke Stoel ligt en dat de vaste Standpunten erin staan.

### De studio en de schil

Totaal vanaf voorzitter (Standpunt A) staat niet in de Zaal maar erboven en erachter, op 13 m hoogte en 11 m achter het midden, 31,5 graden omlaag, met een lens van 48 graden. Van daar oogt het halfrond minder plat dan vanaf de wand achter de Voorzitter, zodat de Stoelen groter in beeld staan, het plafond uit beeld is en de lege kabinetsbanken vooraan grotendeels onder de rand vallen. De verhouding met de Graphics: de achterste rij staat op y 433, ruim onder de kaartjes van de Zetelverdeling (tot y 360), en in het midden, waar het Opbouwlabel staat (vanaf y 760), reiken de Stoelen tot y 686; opzij lopen de voorste Stoelen door tot y 860. Sjablonen met een paneel onderin (Uitslag van een Stemming, Zetelbalk, Coalitiebalk) kiezen Totaal boven het paneel (`camera::BOVEN_HET_PANEEL`): steiler, met alle Stoelen van y 130 tot 493. Zolang de camera in de studio staat, legt de Renderer (`crates/renderer/src/camera.rs`) boven en onder in beeld een donker verloop, tot net boven de achterste rij en vanaf net onder de voorste Stoelen; de tribune en het balkon zijn donkerder afgewerkt (`materialen.afwerking` in het zaalprofiel), zodat de boog van de Kamerbanken het lichtst is.

Dat werkt als in een virtuele studio. De server laat de camera daar vliegen: boven de Voorzitter loopt het plafond van de ruimte zacht op naar de studio, en achter de voorwand mag de camera boven 4 m (`Ruimte` in `crates/server/src/camera.rs`). `pak-heaven.py` snijdt bij het inpakken de schil los: alles boven 5 m (plafond, daklicht, hanglampen en spots) en alles achter z 4,55 (de nis achter de Voorzitter met de zuil, het lage plafond en de voorwand). Staat de camera erbuiten, dan is de schil niet te zien, maar hij blijft het licht weerkaatsen. Een camera die van A de Zaal in vliegt, ziet het plafond dus pas als hij eronder is.
