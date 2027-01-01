<img src="assets/icon.svg" width="64" height="64" alt="">

# uitslagavond-tv

Live tv-graphics van de Tweede Kamer. Woorden en keuzes: [GLOSSARY.md](GLOSSARY.md), [PRODUCT.md](PRODUCT.md), [docs/adr/](docs/adr/).

## Onderdelen

| Map | Wat |
| --- | --- |
| `crates/gedeeld` | De Stand, de Opdrachten en de berichten. De TypeScript-typen van het dashboard komen hieruit. Met feature `volger`: de client die de Stand volgt. |
| `crates/server` | De server (`uitslagavond-server`): de enige bron van de Stand. WebSocket op `/ws`, HTTP op `/api/opdracht` en `/api/stand`, het dashboard op `/`. |
| `crates/renderer` | De Renderer (`uitslagavond-renderer`, op [heaven-engine](https://github.com/wimjan123/heaven)): tekent één beeld met een rol (Ether, Reserve, Voorbeeld of Videowand). |
| `uitrol/` | Installeren op de studiomachines: pakket, opstartbestanden voor Ubuntu 26.04 en de gamepad. Zie [uitrol/INSTALLEREN.md](uitrol/INSTALLEREN.md). |
| `zaal/` | De exportstap van de Zaal: model van de Tweede Kamerzaal (niet openbaar) uit Blender, ingepakt voor de Renderer. Zie [zaal/README.md](zaal/README.md). |
| `crates/tracking` | Tracking op beeld voor AR: rekent uit videobeeld uit waar de camera staat, hoe hij kijkt en hoe ver hij inzoomt. |
| `dashboard` | Het dashboard van de Regie (TypeScript en React), uitgeleverd door de server. `src/typen` is gegenereerd. |

## Bouwen

Nodig: Rust (stable), Node 24, en op Linux `libwayland-dev` en `libxkbcommon-dev` voor de Renderer en `libudev-dev` voor de gamepad van de server.

De Renderer draait op een videokaart met **Vulkan 1.3, ray queries en mesh shaders** (zoals een Nvidia RTX) en vertaalt zijn shaders met Slang. Zet die compiler één keer per machine klaar met `python3 tools/setup.py --no-dlss` uit een checkout van [heaven-engine](https://github.com/wimjan123/heaven); hij komt in `~/.cache/heaven-engine/sdk`. Bouwen en de gewone tests kunnen zonder. Het [pakket voor de studio](uitrol/INSTALLEREN.md) heeft de compiler aan boord.

```sh
cargo build -p server
cargo build -p renderer
(cd dashboard && npm ci && npm run build)
```

Met [`scripts/controleer-typen.sh`](scripts/controleer-typen.sh) vergelijk je de Rust-exports met `dashboard/src/typen` zonder de werkmap te wijzigen. Verander je een type in `crates/gedeeld`, werk de TypeScript-bestanden dan bij met `cargo test --locked -p gedeeld`. Controleer ook welke bestanden zijn vervallen en commit de wijzigingen mee.

## Draaien

```sh
export UITSLAGAVOND_SLEUTEL='een-lange-gedeelde-sleutel'
target/debug/uitslagavond-server --map data            # luistert op 0.0.0.0:7400
ZAAL_MODEL=/pad/naar/model zaal/maak.sh /pad/naar/zaal  # eenmalig, zie zaal/README.md
target/debug/uitslagavond-renderer --rol ether --server 127.0.0.1:7400 --zaal /pad/naar/zaal
target/debug/uitslagavond-renderer --rol voorbeeld --server 127.0.0.1:7400 --zaal /pad/naar/zaal   # op de regie-pc
target/debug/uitslagavond-renderer --rol videowand --server 127.0.0.1:7400 --volledig-scherm      # aan het aanraakscherm
```

- **[Duiding](docs/duiding.md)** in Uitzending bevat de uitleg bij de uitslag, coalities en gemeenten. Bij Voorbereiden vind je ook de aanloop naar de exitpoll, correcties, het laden van kiezersonderzoek, terugblik, geluidsinstellingen en kleurproeven. De Presentator ziet het onderwerp en de aanwijzingen op `/presentator`.
- **AR in de studio** (Provinciale Staten): geef de server en de Renderers met `--studio <map>` (of `UITSLAGAVOND_STUDIO`) hetzelfde [Studiopakket](docs/studiopakket.md). Kies op het scherm **AR** (`/ar`) voor een kaart, een paneel of de [Zetellijn](docs/studiopakket.md#zetellijn) op de podiumrand. De Zetellijn toont de Statenzetels per provincie, de koplopers in Nederland of de landelijke stand voor de Eerste Kamer. Onder **Camera** kies je de studiocamera of **Studio zonder AR**. Met Take zet je de keuze live. **Start rondje** laat alle Provincies met hun uitslag vanzelf langskomen, in je eigen volgorde en tempo. De knop **Volledig beeld** (toets M) brengt de Zetellijn naar voren of laat het land van de tafel naar de Kaart vliegen. Druk opnieuw om terug te gaan. Een camera met bewegend beeld wordt op beeld gevolgd ([ADR 0008](docs/adr/0008-tracking-op-beeld-in-de-renderer.md)); het dashboard toont of de tracking vastligt. Zo'n opname leest de Renderer met `ffmpeg`, dat dus op die machine moet staan.
- Zonder `--zaal` (of `UITSLAGAVOND_ZAAL`) tekent de Renderer alleen de graphics op een effen achtergrond.
- Open `http://<server>:7400/` en vul de eerste keer een naam voor de Werkplek (zonder inlog) en de sleutel in. Het dashboard heeft vier schermen, elk met een eigen adres dat je op een laptop kunt vastzetten:
  - Op `/uitzending` kiest de Regie direct **Nederland**, **Provincies** of **Eerste Kamer**. Bij Tweede Kamerverkiezingen is er één tab **Tweede Kamer**. Kies zo nodig een partij of weergave onder het beeld. Klik op de tegel om het beeld klaar te zetten of gebruik een favoriet (toets 1 tot en met 9). Take of spatie zet het live. X haalt uit beeld, B zet nieuwe cijfers live, Enter toont nooit iets.
  - `/ar` voor de regie: hetzelfde scherm, maar dan voor de beelden op de tafel in de studio (alleen in Provinciale Staten met een Studiopakket).
  - `/redactie` voor de cijfers: per Provincie of Kamer de Zetels invullen en controleren. Hier kan niets live gaan.
  - `/voorbereiden` met al het andere gereedschap: Presets maken, camera, Stemmingen, Coalitie, alle cijferinstellingen en de vormgeving.
- De Renderer met rol Voorbeeld draait zonder venster en stuurt kleine beelden van het Voorbeeld en de Ether naar het dashboard (de multiviewer): 640 bij 360, tot 60 per seconde, en alleen als het beeld verandert. Draait de Ether op dezelfde pc zonder uitgang, zoals bij oefenen, geef die dan `--tempo 2`: dan is de videokaart er voor het Voorbeeld. Een bewegend beeld kost ongeveer 3 MB per seconde per beeld en per Werkplek.
- De Renderer met rol Videowand tekent in Provinciale Staten het eigen beeld van de Videowand (Kaart of Meerderheid, los van de Ether) en stuurt elke tik als Opdracht naar de server. De Regie stuurt en vergrendelt de wand via de knop Videowand rechtsboven; het live voorbeeld in die lade komt van de Renderer Voorbeeld.
- Zonder sleutel start de server niet, en zonder de juiste sleutel weigert hij elke verbinding (401).
- De server bewaart de Stand in `data/stand.json`, elke Opdracht met tijd en afzender in `data/logboek.jsonl` en de portretfoto's in `data/fotos/`. In `data/miniaturen/` staan de kleine beelden bij de keuzes op het dashboard ([ADR 0010](docs/adr/0010-miniaturen-uit-de-voorbeeld-renderer.md)); die map mag altijd weg.
- Een knop of Stream Deck stuurt dezelfde Opdrachten over HTTP:

  ```sh
  curl -H "Authorization: Bearer $UITSLAGAVOND_SLEUTEL" -H "X-Afzender: Stream Deck" \
       -H "Content-Type: application/json" -d '{"soort":"Toon"}' http://127.0.0.1:7400/api/opdracht
  ```

  Andere Opdrachten: `ZetKlaar` (met een `graphic`, zoals `{"sjabloon":"Titelkaart","kop":"...","regel":"..."}`), `WijzigKlaar`, `Bijwerken` en `UitBeeld`. Stuur bij `Toon` als `versie` de `voorbeeldversie` uit de bekeken Stand mee. Een Stream Deck leest die als `klaar_versie`. Verandert een klaargezette laag of de overgang, dan weigert de server de oude versie en noemt hij de laatste bewerker.

  Voor de Stream Deck met Bitfocus Companion: de knoppen voor Presets, Standpunten en de Vrije camera, en de status op de knoppen (`GET /api/knoppen`) staan in [docs/stream-deck.md](docs/stream-deck.md).

- Graphics bestaan uit Blokken (Vlak, Tekst, Getal, Zetelbalk, Partijlogo, Foto Kamerlid, Lijn, Glasplaten en Programmalogo), elk met een eigen animatie in en uit (ADR 0003). Een Sjabloon is data: zie `crates/gedeeld/src/sjabloon.rs`; de vaste Sjablonen, zoals de Titelkaart, staan daar ook. Kleuren, lettertypes, programmalogo en snelheid komen uit de Stijl in de Stand.
- De standaard-Stijl heet Inkt: vlak en zonder kaders, vijf kleuren, het lettertype Schibsted Grotesk (ingebouwd in de Renderer) en een Beweging met de tijden van de animaties. Geen programmalogo in beeld. Kleuren, maten, de Beweging en per Sjabloon de Blokken staan in [docs/vormgeving.md](docs/vormgeving.md). Een omroep zet zijn eigen vormgeving in de Stijl en de Sjablonen, met het dashboard of met de Opdrachten `ZetStijl` en `ZetSjabloon`.
- **Programmalogo**: leg het logo (wit op doorzichtig, PNG) neer als `data/bestanden/programmalogo.png`. De Renderers halen het op en tonen het in elk Sjabloon met een Blok Programmalogo. De vaste Sjablonen hebben dat Blok sinds Inkt niet meer: voeg het in de Sjabloon-editor toe waar je het logo wilt. Het logo zit niet in de software; zonder dat bestand staat er in dat Blok "Uitslagavond" in de kopletter.
- **Vormgeving > Stijl** in het dashboard: de vijf kleuren, de drie lettertypes (ingebouwd of een eigen TTF of OTF), het programmalogo (een eigen PNG of JPEG, of alleen tekst) en de snelheid. De Beweging (de tijden en maten van de animaties) staat ook in de Stijl en verander je met `ZetStijl`. Een wijziging geldt na **Opslaan**: het Voorbeeld toont hem meteen, de Graphic in de Ether houdt haar vorm tot de volgende Toon. De klaargezette Graphic telt dan als net veranderd, dus een Toon van een ander scherm dat nog de oude vorm liet zien, weigert. **Standaard-Stijl** zet de standaard-Stijl terug in het formulier. Een geplaatst logo of lettertype krijgt een eigen naam bij zijn inhoud in `data/bestanden/` (`POST /api/bestand`), zodat een Renderer nooit een oude kopie toont. Een `stand.json` met de eerste standaardstijl (van vóór 22 november 2026) krijgt bij het starten de huidige standaard; een zelf aangepaste Stijl blijft.
- **Vormgeving > Sjablonen** in het dashboard: één blokkeneditor voor vaste en eigen Sjablonen. Per Blok plek, grootte, kleur, lettertype en animatie in en uit met "start na"; per Sjabloon de achtergrond, wat de Stoelen doen, het standaard Standpunt en de snelheid. Een vast Sjabloon heeft **Terug naar standaard**; komt een nieuwe versie met een andere standaard, dan blijft de aanpassing en meldt de tab dat. Een eigen Sjabloon zet je klaar onder Maken. Net als bij de Stijl geldt een wijziging na Opslaan en in de Ether pas bij de volgende Toon. Zie [docs/vormgeving.md](docs/vormgeving.md#sjablonen-bewerken).
- Lettertypes, logo's en foto's legt de omroep in `data/bestanden/` (bijvoorbeeld `data/bestanden/logos/pvv.png`; de Stijl en het invoerbestand noemen ze met dat pad). De Renderers halen ze bij de server en bewaren een kopie in `~/.cache/uitslagavond-tv/bestanden` (andere map: `--kopie`). Ontbreekt een partijlogo, dan staat de korte naam op die plek.
- Renderer zonder venster: `--zonder-venster --beeld ether.png` slaat het beeld op zodra de Stand binnen is. `scripts/renderer-beeld.sh` doet de hele keten (server, Opdracht, Renderer).
- De Stoelen krijgen hun kleur met de Opdracht `ZetStoelkleuren`: 150 hexcodes in de volgorde vak, rij, nummer (zie `Stoel::alle` in `crates/gedeeld`). Een lege lijst geeft ze hun eigen blauwe leer terug.
- **Kleur uit** (knop onder Uit beeld, toets Z, Opdracht `KleurUit`): de Stoelen in de Ether krijgen direct hun eigen blauwe leer terug; de Graphic blijft staan. De volgende Graphic die de Stoelen kleurt, zet de kleuren weer aan. Een Sjabloon kan dat ook zelf: Stoelen "Uit".
- **Kleurovergang**: de Stoelen wisselen van kleur als **Golf** van links naar rechts (standaard 1 seconde) of door **Vervagen**, alle tegelijk (standaard 1,5 seconde). Je kiest hem onder Vormgeving > Stijl; een Sjabloon kan een eigen Kleurovergang hebben, ook de **Opbouw**.
- **Opbouw** (de Zetelverdeling): de Stoelen worden donker en lichten dan één Partij tegelijk op, de grootste eerst, standaard 1,5 seconde per Partij. Per Sjabloon kies je of de Stoelen van een Partij samen vervagen (standaard), hun blok van links naar rechts vullen of Stoel voor Stoel vloeiend oplichten. Een groot label op de vloer toont intussen alleen die Partij. Na de laatste staan alle Partijen als kaartjes op één rij in het plafond, in dezelfde volgorde als hun Stoelen van links naar rechts. **Opbouw overslaan** (knop onder Kleur uit, toets C, Opdracht `SlaOpbouwOver`) kleurt de rest in een halve seconde en zet de kaartjes meteen neer. De Partij die aan de beurt is, gloeit even na, zodat je ook een donkere partijkleur ziet oplichten. Bijwerken gaat als Golf, zonder Opbouw. De server zet bij elke nieuwe kleur welke overgang geldt (`Stand::kleurovergang`), zodat Ether en Reserve hetzelfde doen.
- **Kleurkracht** (Vormgeving > Stijl, 0 tot 100): hoe hoger, hoe voller de kleur van de Stoelen en hoe donkerder de rest van de Zaal zolang er Stoelen gekleurd zijn. Bij 100 houdt de Zaal een tiende van zijn licht over, bij 50 ongeveer een derde; het licht gaat mee met de Kleurovergang.
- Tijd per beeld meten: `scripts/meet-zaal.sh /pad/naar/zaal` (release-build, standaard 600 seconden).
- Dashboard tijdens het ontwikkelen: `npm run dev` in `dashboard/` stuurt `/ws` en `/api` door naar een server op `127.0.0.1:7400`.

## Reserve en storingen

- Ether en Reserve verbinden met dezelfde server en starten hun animaties zodra de Stand binnenkomt; een verschil van een of twee beelden is normaal. Valt de Ether uit, dan schakel je op de **mixer** over naar de Reserve.
- **Versie**: elk programma heeft de versie uit `Cargo.toml` plus de commit, zoals `0.1.0+4a46080` (`uitslagavond-server --version`). De server weigert een Renderer met een andere versie; onder Systeem zie je welke machine en welke versie dat is. Installeer dan op die machine hetzelfde pakket; de Renderer probeert het elke seconde opnieuw en verbindt daarna vanzelf.
- **Server weg**: de Renderers houden het laatste beeld vast en verbinden elke seconde opnieuw. Het dashboard toont een rode balk en de status van de Renderers is dan onbekend.
- **Renderer herstart** (of start halverwege de uitzending): hij krijgt meteen de hele Stand en toont het eindbeeld, zonder animatie, Kleurovergang of camera-overgang.
- **Server herstart**: hij leest de Stand uit `data/stand.json`, dus er verandert niets in beeld.

## Cijfers: het invoerbestand

Geef een JSON-bestand of een map mee met `--invoer <pad>`. De server leest de JSON-bestanden direct in de map op alfabetische volgorde, en daarna alleen gewijzigde en nieuwe bestanden. Ook na een herstart slaat hij een ongewijzigd bestand over, zodat Zetels en het Kabinet die iemand met de hand aanpaste blijven staan. Wil je een bestand toch opnieuw inlezen, wijzig dan iets in het bestand. Het dashboard meldt wat binnenkwam en welke sets zijn overgeslagen.

```json
{
  "verkiezing": { "naam": "Tweede Kamer 2025", "datum": "2025-10-29" },
  "partijen": [
    { "sleutel": "pro", "naam": "PRO", "kort": "PRO", "kleur": "#C8102E", "logo": "logos/pro.png", "voorgangers": ["gl-pvda"] },
    { "sleutel": "groep-x", "naam": "Groep X", "kort": "X", "fractie_zonder_lijst": true }
  ],
  "sets": [
    { "id": "exit", "soort": "exitpoll", "label": "Exitpoll 21:00", "tijd": "21:00", "bron": "Ipsos I&O",
      "zetels": { "pro": 22, "overig": 128 } }
  ],
  "vergelijk_met": "tk2025"
}
```

(Voorbeeldgegevens.) Regels:

- `soort` is `peiling`, `exitpoll`, `prognose`, `tussenstand`, `voorlopige_uitslag` of `uitslag`. Een Partij die in `zetels` ontbreekt heeft nul Zetels. `overig` telt mee voor wat de set niet apart noemt.
- Partijen en sets met een bekende `sleutel` of `id` worden bijgewerkt, nieuwe komen erbij. Wat niet in het bestand staat, blijft staan.
- Een set met een Partij die niet in de partijlijst staat, of een fout veld, wordt overgeslagen. Wijkt de som af van het zetelaantal van het onderdeel, dan leest de server de set in met een waarschuwing.
- Zet `vergrendeld: true` in JSON of gebruik `VergrendelSet` om een set te vergrendelen. Het slot blijft na een herstart staan. De Regie kan het openen met `OntgrendelSet`.
- Zonder geldige `kleur` (`#RRGGBB`) krijgt een Partij een tijdelijke kleur; zonder `logo` staat de korte naam op die plek.
- Winst en verlies rekent het systeem uit tegen `vergelijk_met`, met de som van de Voorgangers. Per onderdeel kan een Voorganger bij één deelnemende Partij horen.

### Cijfers voor de Provinciale Staten en Eerste Kamer

- Geef elke set een unieke `id` en een `onderdeel`. Gebruik `EersteKamer`, `TweedeKamer` of de CBS-provinciecode `PV20` tot en met `PV31`. Zonder `onderdeel` hoort een set bij de Tweede Kamer.
- Gebruik één bestand voor de partijlijst, bijvoorbeeld `00-partijen.json`. Geef elke Partij een `doet_mee_in`-lijst van onderdelen. Zonder dit veld doet de Partij alleen in de Tweede Kamer mee. Geef gezamenlijke lijsten een eigen `sleutel`.
- `voorgangers` geldt overal waar de Partij meedoet. Met `voorgangers_per_onderdeel` geef je voor een onderdeel een andere lijst, bijvoorbeeld `{"PV29":["pvda-gl"]}`. Voor regionale lijsten geeft `regionaal: true` de Eerste Kamer-koppeling `opnl`. Met `ek_koppeling` kan elke provinciale lijst per provincie van bestemming wisselen, bijvoorbeeld `{"PV30":"cu"}`.
- Voeg voor een archiefset `jaar` en `historisch: true` toe. De set komt standaard vergrendeld binnen. Per onderdeel geldt de uitslag met `jaar: 2023` als standaard Vergelijkingsset, tenzij je een andere set kiest.
- Met `onderdelen` overschrijf je instellingen per onderdeel. Bijvoorbeeld `{"PV29":{"zetelaantal":41,"vergelijk_met":"zeeland-2023","sortering":"grootte"}}`. Voor een vaste sorteervolgorde gebruik je `"vast"`.
- Voor provinciale sets bevat `gemeenten` de stemmen per gemeentecode en Partij, bijvoorbeeld `{"GM0687":{"pro":8000}}`. Geef de provinciale Zetels apart op in `zetels`.

Gebruik de [Kiesraad-EML-import](scripts/kiesraad-naar-invoer.md) voor de historische PS- en EK-uitslagen, de kandidatenlijsten en de Stemwaarden. De [repetitiemap PS 2027](cijfers/repetitie-ps-2027/README.md) bevat vier oefenscenario's met instructies voor de server.

`cijfers/uitslag-tk2025.json` is de uitslag van 29 oktober 2025 (Kiesraad, open data, CC0), zonder kleuren en logo's: die levert de omroep. Opnieuw maken uit "Verkiezingsuitslag Tweede Kamer 2025 (Deel 1)" op [data.overheid.nl](https://data.overheid.nl/dataset/verkiezingsuitslag-tweede-kamer-2025):

```sh
python3 -I scripts/kiesraad-naar-invoer.py Resultaat_TK2025.eml.xml Totaaltelling_TK2025.eml.xml > cijfers/uitslag-tk2025.json
```

## Kamerleden uit de open data

De server haalt de Kamer die zit uit de [OData API van de Tweede Kamer](https://opendata.tweedekamer.nl/documentatie/odata-api) (CC0): bij het starten en daarna elke 10 minuten (`--open-data-elke <minuten>`, uitzetten met `--zonder-open-data`). Hij bewaart alles lokaal, dus tijdens de uitzending is de API niet nodig.

- Een nieuw Kamerlid telt mee vanaf de dag van de beëdiging (`Van` van de `FractieZetelPersoon`). Een Graphic in beeld verandert niet vanzelf: die heeft zijn eigen gegevens.
- Het dashboard meldt wissels (wie wie opvolgt op dezelfde FractieZetel), Fracties die niet in de partijlijst stonden en Kamerleden zonder foto.
- Een Fractie die niet in de partijlijst staat, komt erbij als Fractie zonder lijst, met een tijdelijke kleur en de korte naam op de plek van het logo. Komt de Partij later in het invoerbestand, dan hoort de Fractie daarna bij die Partij.
- Foto's (ongeveer 210 MB voor 149 Kamerleden) staan in `<map>/fotos/open-data/`. Een eigen foto van de omroep zet je met `PUT /api/foto/<id>` (JPEG of PNG als body) en haal je weg met `DELETE`; die staat in `<map>/fotos/eigen/` en gaat voor. `GET /api/foto/<id>` geeft de foto die geldt. De rechten op foto's liggen bij de omroep.
- Zonder foto toont de Persoonskaart een vlak in de Fractiekleur met de voorletters (`Kamerlid::voorletters`, zoals "DG" voor Dieke van Groningen).
- Van elk Kamerlid komt de hele geschiedenis van `FractieZetelPersoon` mee. De vroegste `Van` is de eerste dag in de Kamer, ook als die in een eerdere Kamerperiode lag.

## Persoonskaart

Bij **Maken** kies je de Persoonskaart: zoek een Kamerlid op naam of Partij, of klik op zijn Stoel in de plattegrond bovenin (dat kan zolang het formulier open is). De kaart toont naam, foto en Partij, de functie alleen bij een fractievoorzitter, een vrije regel die leeg mag blijven en met een vinkje leeftijd, woonplaats, geboorteplaats en het jaar van de eerste dag in de Kamer. **Maak standaard** zet de vinkjes voor een nieuwe kaart; dat verhuist later naar de vormgevingstab.

- **De Stoel licht op** en de camera gaat naar een shot dat de server per Stoel uitrekent: schuin van voren, met de Stoel links in beeld (de kaart staat rechts), binnen de onzichtbare ruimte. De overgang is die van een Standpunt (2 seconden, zachte start en stop); een eigen Standpunt voor de Graphic gaat voor.
- **Zonder Stoel** licht niets op en gaat de camera naar het Standpunt van het Sjabloon (S, Laag over de banken). Bij een Kamerlid zonder Stoel en bij een persoon zonder foto waarschuwt het formulier.
- **Eigen personen**: iemand die geen Kamerlid is, zoals een lijsttrekker, met naam, Partij, vrije regel, geboortedatum, woonplaats en geboorteplaats. Ze blijven bewaard in de Stand, dus ook in een Preset. Een eigen foto (van een Kamerlid of een eigen persoon) plaats je met **Eigen foto** in het formulier; die van een eigen persoon staat in `<map>/fotos/personen/`.
- De Graphic houdt de gegevens van het moment van klaarzetten, ook de Stoel. Een Renderer haalt een foto op als `GET /api/bestand/fotos/<open-data|eigen|personen>/<id>`.

## Controle na de uitzending

Na de Stemmingen haalt de server zelf de officiële uitslag op van elke Stemming op de lijst van de dag, en zet die naast wat de Regie invoerde (Stemmingen, knop **Controle**):

- **Debat Direct** (`--debat-direct <adres>`): elke minuut, tot elke Stemming een uitslag heeft. De Kamer laat die daar ongeveer 2 uur na de Stemming zien. Het is de interne API van de app van de Kamer, zonder documentatie; hij kan zonder aankondiging veranderen.
- **De open data** (`Stemming`-regels): elke 10 minuten (`--open-data-elke`), ongeveer 18 uur na de Stemming. Die gaan voor Debat Direct.
- Het kijkt tot twee dagen na de dag van de lijst. Een amendement of een motie die de Regie met de hand typte, komt pas met de open data (of nooit) binnen.

Per Stemming: **Uitkomst anders**, **Verschil per Fractie**, **Wacht op officieel** of **Gelijk**, de ernstigste bovenaan en met de tijd als de Stemming in de Ether was. De server verandert de invoer nooit zelf. Bij een verschil kiest de Regie **Neem officieel over** of **Onze invoer klopt**; een Preset en de Graphic in de Ether houden hun eigen gegevens.

De vertraging van Debat Direct meten: de server schrijft de eerste keer dat Debat Direct een uitslag heeft in zijn log hoeveel minuten na de hamerslag dat was (`Debat Direct heeft de uitslag van <nummer>: <n> minuten na de hamerslag (<hamerslag>)`). Dezelfde tijden staan per Stemming in `stand.json` (`controle.debat_direct_gezien` en `controle.officieel.hamerslag`) en in de tabel.

## Stoelenplan voor de Tweede Kamer

Start de server met `--stoelenplan stoelenplan/tk2025.json`. Dat bestand zegt per Stoel (vak, rij, nummer) welk Kamerlid er zit, met het id uit de open data; de naam staat er alleen bij om het te kunnen lezen. De Fractie volgt uit het Kamerlid, dus na een overstap kleurt de Stoel vanzelf naar de nieuwe Fractie. Een bestaand startcommando met `--zaalindeling` kan het eigen bestand blijven gebruiken.

- `tk2025.json` is overgezet uit de PDF [Zetelverdeling plenaire zaal, november 2025](https://www.tweedekamer.nl/sites/default/files/2025-11/202511%20Zetelverdeling%20plenaire%20zaal.pdf) met `stoelenplan/overzetten.py`, met de Kamerleden van 22 november 2026. De PDF toont alleen blokken per Fractie, geen namen: binnen een blok staat de fractievoorzitter voorop en de rest op volgorde van de FractieZetel. Een afgesplitste Fractie (Groep Markuszower, Lid Keijzer) zit achterin het blok waar ze uit kwam.
- Stoelen verschuiven: pas het bestand aan. De server leest het binnen een halve seconde in. De controle (ontbrekende of dubbele Stoelen, een Kamerlid op twee Stoelen) staat in het dashboard bij Systeem, onder de Kamer.
- Bij een wissel stelt het dashboard voor dat het nieuwe Kamerlid de Stoel van de vertrokken persoon krijgt (eerst op dezelfde FractieZetel, anders in dezelfde Fractie). **Geef Stoel** bevestigt dat, en de server schrijft het terug in het bestand. Tot dan heeft het nieuwe Kamerlid geen Stoel.
- Kies bij de Zetelverdeling in de Zaal (Voorbereiden, Presets) voor **Uitslagindeling** (een set, per Partij één blok) of **Stoelenplan** (de Kamer die zit, elk Kamerlid op zijn eigen Stoel).

## Camera: Vrije camera, eigen Standpunten en Cameraritten

De server rekent de camera uit (ADR 0002) en leest zelf de gamepad: een Xbox-controller met snoer aan de pc waar de server draait. Zonder controller start de server gewoon (in het log staat dan "nog geen gamepad aangesloten"); een controller die je later insteekt, telt meteen mee.

| Gamepad | Wat |
| --- | --- |
| Linker stick | Vooruit, achteruit en opzij (horizontaal, in de kijkrichting) |
| Rechter stick | Rondkijken |
| Rechter trigger / linker trigger | Omhoog / omlaag |
| Rechter bumper / linker bumper | Inzoomen / uitzoomen |
| A | Langzaam of snel |
| B | Opname van een Camerarit starten of stoppen, net als R (alleen tijdens Oefenen) |
| Start | Vrije camera aan of uit, net als V op het dashboard |

- De stick doet alleen iets met de Vrije camera aan. Na loslaten glijdt de camera in een halve seconde tot stilstand; hij kantelt nooit opzij en kijkt hooguit 85 graden omhoog of omlaag.
- De camera blijft in de onzichtbare ruimte (`zaal/ruimte.py`, zie [zaal/README.md](zaal/README.md)). Bij de rand remt hij af in de richting van de rand en glijdt hij erlangs.
- Een Standpunt kiezen (een letter, een pin, of Toon met een Graphic) zet de Vrije camera uit en beweegt de camera vanaf waar hij is. Naar een rustige beweging door de Zaal (zoals Veeg of Langs) vloeit het beeld over, want erheen rijden gaf een snelle zwaai. Heeft een Zaal zelf geen banen voor die bewegingen, dan leidt de server ze af van haar vaste Standpunten.
- **Bewaar als Standpunt** (in het camerablok of onder Camera, met de Vrije camera aan) bewaart waar de camera nu staat. Eigen Standpunten hebben geen maximum; de eerste drie krijgen J, K en L, de rest kies je in de lijst onder Camera of als pin op de plattegrond. Onder Camera geef je een naam, verplaats je een toets, vervang je de plek door de camera van nu, en wis je.
- Wissen kan niet zolang iets het Standpunt gebruikt: de klaargezette Graphic, de Graphic in de Ether, een Preset, een bewerkt Sjabloon, of de camera van de Ether of het Voorbeeld. Het dashboard zegt dan waar.
- Dezelfde Opdrachten over HTTP: `ZetVrijeCamera`, `BewaarStandpunt` (zonder `stand` neemt de server de camera van nu), `OverschrijfStandpunt`, `HernoemStandpunt`, `ZetStandpuntToets` en `WisStandpunt`.
- **Oefenen** (O, of de knop naast Vrij): de gamepad stuurt alleen de camera van het Voorbeeld; de Ether blijft staan. Oefenen en Vrij gaan niet samen. Het Voorbeeld krijgt een amber lijn en het label Oefenen.
- **Vaste Cameraritten** (Q, W, E, T, Y, U): Onthulling (dichtbij boven de voorste banken, dan terug tot de hele halve cirkel in beeld is, 16 s), Zwenk linkerflank naar rechterflank (24 s), Rondje boven de zaal (50 s, herhaalt), Panorama vanuit het midden (20 s), Kraan omhoog naar overzicht (14 s) en Naar de katheder (14 s). Ze komen mee met de software (`crates/gedeeld/src/vaste_ritten.rs`): hun opname staat niet in de Stand, alleen hun naam en schuifjes. Onder Camera schaaf je ze bij zoals een eigen rit; **Terug naar standaard** zet ze terug (Opdracht `HerstelCamerarit`). Wissen of opnieuw opnemen kan niet. Zetelverdeling in de Zaal staat stil op Standpunt A, zodat tijdens de Opbouw elk blok in beeld is; de Onthulling kies je zelf met Q.
- **Aanschuiven**: de camera schuift in 8 seconden langzaam naar het blok Stoelen van de gekozen Partij en blijft daar. Partij uitgelicht doet dat standaard; in een Sjabloon of Preset kies je het als "Aanschuiven naar de gekozen Partij" (sleutel `aanschuiven`). Zonder Partij gaat de camera naar het Standpunt van de soort Graphic.
- **Opnemen** (R, of B op de gamepad) kan alleen tijdens Oefenen. De server bewaart 100 standen per seconde van het Voorbeeld, tot 60 seconden. Na Stop staat de Camerarit op de eerste vrije letter van J, K en L (gedeeld met de eigen Standpunten) en speelt hij af in het Voorbeeld: eerst de gewone overgang vanaf de Ether naar het beginpunt, dan de rit.
- Een Camerarit kies je overal waar je een Standpunt kiest: met zijn letter, als vierkante pin op de plattegrond, onder Maken of in een Preset. Onder Camera schaaf je hem bij met schuifjes (gladheid, duur, begin eraf, eind eraf, zacht starten en stoppen) en kies je het begin (eerst overgang of knippen) en het eind (stoppen of herhalen; herhalen kan alleen als begin en eind bijna gelijk zijn). Elke wijziging speelt meteen af in het Voorbeeld. Onder Camera stel je ook de overgang naar een Standpunt in (duur, zacht starten en stoppen, bewegen of knippen, stil of langzaam schuiven).
- Opdrachten over HTTP: `ZetOefenen`, `ZetOpnemen` (bij stoppen zonder `opname` vult de server in wat hij opnam), `ProbeerInVoorbeeld`, `ZetStandpuntOvergang` en `BijschaafCamerarit`. `HernoemStandpunt`, `ZetStandpuntToets`, `WisStandpunt` en `KiesStandpunt` werken ook met de sleutel van een Camerarit (`R1`, `R2`, ...).

### Testen met een echte controller

1. Steek de Xbox-controller met snoer in de pc en start de server en een Renderer met rol Ether (zie Draaien). In het log van de server staat "gamepad aangesloten: <naam>".
2. Open het dashboard. Druk op Start: de Vrij-toets gaat aan, de camera heet "Vrije camera" en op de plattegrond staat de ruimte gestippeld.
3. Rijd met de linker stick, kijk rond met de rechter, ga omhoog en omlaag met de triggers en zoom met de bumpers. Laat los: de camera glijdt kort uit. Druk op A en rijd opnieuw: nu sneller.
4. Rijd tegen een wand, het plafond en omlaag naar de banken: de camera blijft binnen en schuift langs.
5. Druk op Bewaar als Standpunt: er komt een pin en een J-toets bij. Druk op A (het Standpunt) en daarna op J: de camera gaat terug naar je eigen plek.
6. Druk nog eens op Start (of V): de stick doet niets meer.
7. Druk op O (Oefenen): het Voorbeeld wordt amber. Rijd met de stick: alleen het Voorbeeld beweegt, de Ether niet. Druk op B, rijd een stuk, en druk nog eens op B: onder Camera staat een nieuwe Camerarit op J, K of L en het Voorbeeld speelt hem af.

Werkt de controller niet: op Linux moet de gebruiker van de server `/dev/input/event*` kunnen lezen (groep `input`).

## Testen

```sh
cargo test --locked -p gedeeld -p server  # de Stand, en de server van buiten via WebSocket en HTTP
cargo test --locked -p tracking
cargo test --locked -p renderer           # de Renderer, zonder videokaart
(cd dashboard && npm run typecheck && npm test)

# met een videokaart (zie Bouwen)
scripts/renderer-beeld.sh renderer-beeld  # beeld uit de Renderer zonder venster
python3 scripts/beeldproeven.py volledig  # alle beeldproeven, ook die van renderer-beeld.sh
UITSLAGAVOND_ZAAL=/pad/naar/zaal python3 scripts/beeldproeven.py volledig   # ook met de Zaal uit zaal/maak.sh
```

Beeldenreeksen van de animaties maakt `scripts/animaties-video.sh`.

### Welke controles draaien er?

Bij elke PR naar `main` controleert [CI](.github/workflows/ci.yml) de Rust-code, de gegenereerde typen, het dashboard en de gegevensbestanden. Voor een PR die alleen het dashboard of de documentatie raakt, slaat CI de Rust-controles over.

**De beelden zelf controleert CI niet**: runners van GitHub hebben geen videokaart die ray queries en mesh shaders kan. De check **Renderer-beeld** draait daarom Clippy op de Renderer en de tests van de scripts. Verander je iets aan het tv-beeld, draai dan zelf de beeldproeven op een machine met zo'n kaart. [Het script](scripts/beeldproeven.py) kiest de groepen bij je wijziging:

```sh
python3 scripts/beeldproeven.py --basis origin/main  # toon de selectie voor de commits op deze branch
python3 scripts/beeldproeven.py kaart labels         # teken die groepen
python3 scripts/beeldproeven.py volledig             # alle proeven, inclusief de keten
python3 scripts/beeldproeven.py --release snelheid   # tijdmetingen, op een machine die verder niets doet
```

Vóór het [inpakken van een release](uitrol/INSTALLEREN.md) draait de volledige set vanzelf. De twee proeven met het zaalmodel draaien mee als `UITSLAGAVOND_ZAAL` naar een ingepakte Zaal wijst. De beelden komen in `target/renderer-beeld` of in de map die je opgeeft met `UITSLAGAVOND_BEWIJS`. Een nieuwe beeldproef krijgt `#[ignore]` en draait daarna mee in `volledig`.

## Licentie

De code valt onder MIT of Apache-2.0, naar keuze ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). De meegeleverde lettertypes hebben hun eigen licentie (zie `crates/renderer/assets/fonts/`). De 3D-Zaal en het programmalogo staan niet in deze repo.
