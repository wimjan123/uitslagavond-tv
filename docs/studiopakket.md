# Studiopakket

Een Studiopakket is een map met een virtuele studio waarin de Renderer AR-beelden zet. De server leest er de camerastanden uit, de Renderer ook de beelden. Geef beide dezelfde map: `--studio <map>` of `UITSLAGAVOND_STUDIO`.

De map bevat `studio.json` en per camerastand twee bestanden:

- **Beeld**: JPEG of PNG in 16:9, zoals de camera het ziet.
- **Diepte**: PNG met 16 bits grijs en dezelfde verhouding. Elke waarde maal `diepte_stap_m` is de afstand in meter langs de kijkrichting (dus niet langs de straal). 0 is achtergrond.

```json
{
  "naam": "Virtuele studio",
  "diepte_stap_m": 0.00025,
  "plek": { "positie": [-0.44, 1.25, 0.1], "breedte": 0.8 },
  "standen": [
    {
      "nummer": 6,
      "naam": "Tafel rechts",
      "beeld": "06.jpg",
      "diepte": "06-diepte.png",
      "overscan": 1.15,
      "kanteling": 0.0,
      "plek": [0.22, 1.25, 0.1],
      "stand": { "positie": [2.1, 1.7, 6.5], "draai": 0.31, "helling": -0.007, "beeldhoek": 0.257 }
    }
  ]
}
```

- Maten zijn in meter, hoeken in radialen. X wijst naar rechts, Y omhoog en Z naar de zaal. Bij `draai` 0 kijkt de camera langs -Z; positief draait naar links. `beeldhoek` is verticaal.
- `plek` is het midden van de voet van het AR-paneel, en hoe breed het is. Een camerastand kan een eigen `plek` hebben, bijvoorbeeld omdat het paneel anders voor de presentator staat.
- `plek_breedte` en `plek_voor` (mogen ontbreken) geven een camerastand een eigen breedte van het paneel en een eigen `voor`. Zo staat het paneel op de ene camera klein op tafel en op de andere groot op een podium. Zonder die velden gelden `plek.breedte` en `plek.voor`.
- `podium` (mag ontbreken) toont op die camera niet het paneel op de tafel maar het Podiumbeeld. Zie hieronder.
- `overscan` zegt hoeveel groter het beeld is dan wat de camera toont. Met 1,15 is het beeld 2208 bij 1242 pixels voor 1080p. Binnen die rand kan de camera draaien en zoomen; van zijn plek kan hij niet, want dan klopt het beeld niet meer.
- De eerste camerastand is de camera waarmee AR begint.

## Podiumbeeld

Een paneel op de tafel dekt de presentator en de gasten af. Met `"podium": true` doet in plaats daarvan de hele studio mee:

| Plek | Wat er staat |
| --- | --- |
| Ledwand | De boodschap in een paar woorden, zoals "Kabinet mist 17 zetels", met eronder hoe zeker de cijfers zijn. Bij één Provincie ook de kaart |
| Glas vóór de tafel | Het beeld dat die boodschap laat zien |
| Zijpanelen, of het grote scherm vooraan | De Partij waar het om gaat, in haar kleur |
| Vloer om het podium | Klokstreepjes: elk streepje is een Zetel, of vijf zijn een Provincie |
| Alle wanden | Bij de Eerste Kamer: haar zaal |

Wat voor de tafel staat, blijft onder het tafelblad. Alle AR-beelden werken zo. Staat het grote scherm op een camera vooraan, zet dan `"groot_scherm": true` bij die camerastand: de poster komt dan daar, en niet ook op de zijpanelen.

De maten kun je aanpassen in `podium.json` in dezelfde map. Alles mag ontbreken; dan geldt de standaard uit `crates/renderer/src/ar/podium.rs`:

```json
{
  "vloer": 0.151,
  "glas": { "x": 0.0, "z": 1.55, "breedte": 2.9, "hoogte": 1.0 },
  "ring": { "straal": 2.44, "lengte": 0.3, "hoogte": 0.07, "boog": 208, "dicht": 0.46 }
}
```

- `vloer` is de hoogte van het hout van het podium. `glas.x` en `glas.z` zijn het midden van de voet van het glas.
- `ring.straal` begint net naast het podium, gerekend vanaf de oorsprong. `boog` is in graden, met het midden naar voren, en `dicht` is het deel van zijn vak dat een streepje vult.
- De Renderer leest `podium.json` opnieuw zodra je het opslaat. Zo verschuif je het terwijl het in beeld staat, zonder bouwen of herstarten.

## Tafel en ledschermen

- `plek.voor` is hoe ver de tafel vóór het paneel doorloopt, in meter. Zo ver is het paneel in het tafelblad te zien.
- `ledwand` (mag ontbreken) is het midden, de breedte en de hoogte van de wand achter de presentator, een centimeter vóór de wand in het beeld.
- `ledvlakken` (mag ontbreken) zijn de andere schermen waar het Podiumbeeld iets op zet. `draai` is in radialen; bij 0 kijkt het scherm naar voren.

```json
"ledwand": { "positie": [0.0, 1.75, -4.455], "breedte": 3.0, "hoogte": 2.035 },
"ledvlakken": [
  { "rol": "poster", "positie": [-4.132, 1.763, -2.387], "draai": 1.0508, "breedte": 1.016, "hoogte": 2.06 },
  { "rol": "flank", "positie": [-2.25, 1.736, -4.455], "draai": 0.0, "breedte": 1.5, "hoogte": 2.005 },
  { "rol": "scherm", "positie": [-2.268, 1.54, 3.681], "draai": -0.244, "breedte": 1.0, "hoogte": 2.0 }
]
```

- `poster` is een smal zijpaneel van ongeveer 1 bij 2, en `scherm` het staande scherm vooraan, ook 1 bij 2.
- `flank` is de achterwand links of rechts van de ledwand. De titel en de kaart lopen daar zonder naad op door. Zet een flank in hetzelfde vlak als de ledwand, anders zie je van opzij een kier.
- `eerste_kamer` (mag ontbreken) is een beeld van de zaal van de Eerste Kamer dat over alle wanden doorloopt. `beeld` is het bestand, en `vlakken` zegt per scherm waar het hangt (`positie`, `draai`, `breedte`, `hoogte`) en welk deel van het beeld er staat (`uv`: links, boven, rechts en onder, van 0 tot 1).
- Zonder kaart tekent de Renderer alleen de tekst. De achtergrond van de schermen hoort dus in het beeld van het pakket. Maak die uit één stuk over alle wanden.

## Zetellijn

Kies in de Regie **AR** en een vaste studiocamera, bijvoorbeeld **31 Podium** of **32 Podium links**. Gebruik hiervoor een Studiopakket met ledwand. Met **Take** zet je het gekozen beeld op de ronde voorkant van het podium.

### Provinciale Staten

Kies een provincie en **Statenzetels per partij**. Zodra die provincie zetelcijfers heeft, kun je haar uitslag tonen. De landelijke prognose hoeft nog niet beschikbaar te zijn.

Links komt de gekozen provincie naar voren op de kaart. Rechts staan alle partijen met een zetel in twee kolommen. De grootste partij staat linksboven. Lees eerst de linkerkolom van boven naar beneden en dan de rechterkolom. Naast elke partij staat het zeteltal. De lengte van de balk in de partijkleur geeft het aantal zetels weer. Beide kolommen gebruiken dezelfde schaal. Bij een gedeelde eerste plaats krijgen de koplopers dezelfde nadruk en blijft de provincie neutraal van kleur.

Druk op **M** om uit te klappen. Alle partijen blijven op hun plek in de rangorde. De balken groeien en daarnaast verschijnt de verandering in zetels. Groen met een plus betekent winst, rood met een min betekent verlies. Bij een gelijk aantal blijft het verschil weg. Wie de laatste zetel verliest, verschijnt in volledig beeld met nul zetels en het verlies.

Het jaar onder de kaart hoort bij de vorige uitslag van die provincie. De keuze van de Regie voor een eerdere uitslag gaat voor. De vergelijking telt de zetels van voorgangers mee. Zonder bruikbare eerdere uitslag blijven het jaar en de verschillen weg. Met de volgende Take kun je in volledig beeld van provincie wisselen.

Kies **Nederland** en **Koplopers per provincie** om de twaalf provincies te vergelijken. De aantallen op het podium geven aan in hoeveel provincies een partij alleen bovenaan staat. Gedeelde eerste plaatsen staan apart. In volledig beeld staat naast elke provincie wie er bovenaan staat. Bij een provincie zonder cijfers staat **Nog open**.

### Eerste Kamer

Kies **Eerste Kamer** voor de landelijke zetelverdeling. Dit beeld gebruikt de Doorrekening of de actuele uitslag voor de Eerste Kamer. De oranje streep staat na zetel 38. De provinciekaart blijft weg.

| Beeld | Wat de kijker ziet |
| --- | --- |
| Eerste Kamer per partij | De verdeling van 75 zetels. In volledig beeld staat bij elke partij het aantal zetels. Je kunt dit ook tonen zonder een kabinet te kiezen. |
| Zetellijn kabinet | Naast **Kabinet** staat één zeteltotaal. De open vakken lopen door tot de streep bij 38. |
| Zetellijn met steun | Kies een partij buiten het kabinet. Je ziet de naam van de gekozen partij naast **Kabinet** en het gezamenlijke zeteltotaal. De grens van 38 blijft op dezelfde plek. |

### Vormgeving

Zonder extra instellingen gebruikt de Zetellijn rechte balken en de kleuren van de kaart en het achtergrondvlak. In het stijlpakket kun je onder `zetellijn` de kleuren `land`, `overige_zetels`, `eindkleur` en `gloed` opgeven. Met `schuinte_pct` verschuif je de bovenrand van de balken horizontaal met 0 tot 100 procent van de balkhoogte. De zetelaantallen en partijkleuren komen uit de uitslag.

### Van het podium naar volledig beeld en terug

Met **Volledig beeld** (**M**) komt de boog in 1,36 seconde naar voren bij de standaardsnelheid. De camera blijft op haar statief. Met **Terug naar podium** (**M**) gaat dezelfde uitslag terug naar de gekozen studiocamera. Ook halverwege kun je de richting omkeren. **Uit beeld** (**X**) haalt de Zetellijn weg. De volgende opkomst begint weer op het podium.

De boog volgt de straal van de ring en de vloerhoogte uit `podium.json`. Een krappe tafelcamera ziet de podiumrand niet. Dan verschijnt een kleinere boog voor de tafel. Bij een bewegende camera verschijnt het bijbehorende gewone AR-paneel zodra de tracking de camera vindt.

### Beeldproef

De eerste opdracht maakt losse beelden van alle provincies, het overzicht en de Eerste Kamer. De overige opdrachten nemen elk een eigen film op met de oefencijfers van 04.00 uur in `cijfers/repetitie-ps-2027`. Elke film heet `zetellijn.rgba` en bevat ongecomprimeerde beelden van 1920 × 1080 pixels bij 50 beelden per seconde. Gebruik aparte uitvoermappen. Reken op 27,4 GB voor alle provincies (66 seconden), 5,5 GB voor één provincie (13,2 seconden) en 11 GB voor de Eerste Kamer (26,4 seconden), of schrijf via een named pipe rechtstreeks naar een encoder.

```sh
studio zetellijn PAKKET cijfers/repetitie-ps-2027 UITMAP/beelden 31 32
studio zetellijn PAKKET cijfers/repetitie-ps-2027 UITMAP/provincies provincies 31 32
studio zetellijn PAKKET cijfers/repetitie-ps-2027 UITMAP/zeeland provincie Zeeland 31 32
studio zetellijn PAKKET cijfers/repetitie-ps-2027 UITMAP/kamer landelijk 31 32
```

## Bewegende camera's

Een camera met bewegend beeld heeft een video en een of meer referenties. Daarmee zoekt de [tracking](adr/0008-tracking-op-beeld-in-de-renderer.md) in elk videobeeld waar de camera staat.

```json
"referenties": [
  {
    "naam": "tafel",
    "beeld": "ref-tafel.jpg",
    "diepte": "ref-tafel-diepte.png",
    "kanteling": 0.0,
    "stand": { "positie": [2.1, 1.7, 6.5], "draai": 0.31, "helling": -0.007, "beeldhoek": 0.43 }
  }
],
"cameras": [
  {
    "nummer": 1,
    "naam": "Draait en zoomt",
    "video": "camera-1.mp4",
    "fps": 50,
    "referenties": ["tafel"],
    "rijdt": false,
    "stand": { "positie": [2.1, 1.7, 6.5], "draai": 0.31, "helling": -0.007, "beeldhoek": 0.257 }
  }
]
```

- **Referentie:** één scherp beeld waarvan de camera bekend is. Neem hem breed, zodat alles erop staat waar de camera naartoe kan draaien. In de dieptekaart is alles wat kan bewegen 0: mensen, ledschermen, glazen, stoelen en ook een zenderlogo. Zet bij een camera die rijdt ook glanzende vlakken op 0, zoals een tafelblad: een spiegeling schuift dan mee. Op een vaste plek staan spiegelingen stil en helpen ze juist. Op die plekken zoekt de tracking niet.
- **Meer referenties:** zoomt een camera ver in en uit, of staat hij in het ene shot ergens anders dan in het andere, geef hem dan per kader een referentie. De tracking leunt steeds op één ervan en stapt over als die niet meer past. Zoeken duurt per extra referentie langer. Bij een camera op een vaste plek geldt de plek van de eerste.
- **`rijdt`:** `false` voor een camera op een vaste plek die draait en zoomt. Dat is nauwkeuriger en sneller terug te vinden. Bij `true` mag hij ook van zijn plek; dan moeten de afstanden in de referentie kloppen.
- **`stand`** van een camera is ongeveer waar hij staat. De tracking bepaalt de echte stand.
- De video is 16:9 en gaat naar 1080p. De Renderer leest hem met `ffmpeg` en speelt hem in een lus.

Meten hoe goed de tracking is, met beelden waarvan de echte camera bekend is:

```sh
cargo run --release -p tracking --example meet -- <map met beelden en echt.json> <pakket> <referenties> [rijdt] [los]
```

### Afstanden verbeteren met echte beelden

Een model van de studio klopt nooit precies. Rijdt de camera, dan raakt de tracking daardoor beelden kwijt. Met een reeks echte beelden van die camera, van verschillende momenten, zijn de afstanden te verbeteren:

```sh
ls beelden/*.jpg | cargo run --release -p tracking --example waarneem -- <pakket> <referenties> w.json
python3 scripts/ijk-referentie.py w.json <pakket> <referenties> <nieuwe map>
```

Begin altijd bij het model en doe dit één keer. Ga niet af op de fout in pixels die de tracking zelf meldt: bijna alle punten liggen op de achterwand, en die kunnen perfect passen terwijl de voorgrond tientallen pixels verkeerd ligt. Kijk met `teken` naar iets op de voorgrond dat niet meetelt, zoals de rand van de tafel, en houd een deel van de beelden apart om op te toetsen.
