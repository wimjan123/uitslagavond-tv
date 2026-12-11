# Herontwerp van de Kaart voor Provinciale Staten

De Kaart van variant B (#40) was klein, plat en zei niets over hoe zeker de cijfers waren. Dit herontwerp maakt hem geschikt voor de uitzending: groter in beeld, met beweging die alleen iets doet als er nieuws is, en met een zichtbaar verschil tussen cijfers die nog kunnen verschuiven en cijfers die vastliggen. Elke keuze hieronder is met een proef beslist; wat geen proef kan beslissen staat onder [Open keuzes](#open-keuzes).

Alle cijfers in de beelden zijn de fictieve repetitie van Provinciale Staten 2027 (`cijfers/repetitie-ps-2027`): 21.00 uur exitpolls in drie Provincies, 02.00 uur een tussenstand in acht, 04.00 uur de voorlopige uitslag in alle twaalf.

![Oud en nieuw om 02.00 uur](kaart-herontwerp/voor-na-nl-0200.jpg)

## Wat er veranderde

| | Variant B | Nu |
| --- | --- | --- |
| Eenheid in het landelijke beeld | Provincie | Provincie; gemeenten alleen bij inzoomen met gemeentecijfers (ongewijzigd) |
| Hoe zeker de cijfers zijn | niet te zien | Bij Grootste partij een **Sluier**: een Provincie met een peiling, exitpoll, prognose of tussenstand is lichter en minder kleurig, en de legenda zegt wat dat betekent ("lichter: tussenstand"). Bij Partijsterkte en Winst en verlies staat de soort onder elk label |
| Nederland in beeld | 29% van het vrije vak | 49%: kadreren op de omtrek, lens 12° en helling -34° |
| Gedimde Provincies bij inzoomen | grijs en naar de zee, soms lichter dan de gekozen Provincie | naar de lichtheid van de zee: altijd donkerder dan de gekozen Provincie |
| Grenzen | wit om elke ring, ook langs de kust en om elk eiland | alleen tussen Provincies, vereenvoudigd tot 150 m; de opgetilde Provincie houdt haar volle omlijning |
| Nieuwe cijfers | alle kleuren tegelijk naar hun doel | per Provincie een **front** vanuit haar midden, van noord naar zuid kort na elkaar, met een dun lichtrandje; het label verandert als het front halverwege is |
| Een wissel van focus (inzoomen) | kleuren glijden | alles tegelijk in 0,9 s (geen front: de camera is geen nieuws) |
| Tijd per beeld | 1,7 ms (overgang 2,2 ms) | 1,7 ms (overgang 2,5 ms) |

![Oud en nieuw: Groningen, Utrecht en Zeeland al zeker, de rest een tussenstand](kaart-herontwerp/voor-na-nl-gemengd.jpg)

## De experimenten

Elk experiment draait op de echte Renderer via de proefbank `crates/renderer/src/proef_kaartontwerp.rs`, of rekent met dezelfde kleuren en geometrie. De scripts staan in [`scripts/kaart-herontwerp`](../scripts/kaart-herontwerp).

### 1. Hoeveel zekerheidsniveaus kan een kijker onderscheiden?

Voor de zeven partijen die in de repetitie of de historie ergens de grootste zijn, rekent `nevelniveaus.py` per niveau de kleur uit en meet het verschil tussen buurniveaus (deltaE in Oklab), ook na simulatie van kleurenblindheid (colorspacious). Het criterium: een stap van minstens 0,10, vijf keer de waarneemgrens van 0,02. Ook het verwarringsrisico telt: een benevelde kleur die dichter dan 0,10 bij de volle kleur van een andere partij ligt.

| Variant | normaal: stappen te klein · verwarringen | deuteranopie | protanopie |
| --- | --- | --- | --- |
| 2 niveaus, naar neutraal | 1/7 · 4 | 2/7 · 15 | 3/7 · 14 |
| 3 niveaus, naar neutraal | 6/14 · 8 | 8/14 · 30 | 10/14 · 23 |
| 4 niveaus, naar neutraal | 21/21 · 12 | 21/21 · 43 | 21/21 · 40 |
| 3 niveaus, naar lichte mist | 14/14 · 1 | 14/14 · 20 | 14/14 · 14 |
| 2 niveaus, naar lichte mist | 3/7 · 0 | 7/7 · 12 | 5/7 · 8 |
| 2 niveaus, sluier 0,35 | 2/7 · 3 | 3/7 · 14 | 2/7 · 9 |
| **2 niveaus, sluier 0,5** | **0/7 · 0** | **1/7 · 6** | **0/7 · 4** |
| 3 niveaus, sluier | 6/14 · 3 | 8/14 · 14 | 8/14 · 11 |

**Besluit:** twee niveaus in kleur (zeker en nog niet zeker) met een sluier van 0,5: lichtheid halverwege naar 0,92 en de helft van de kleur eraf (Oklab). Drie of vier niveaus in kleur zijn niet te lezen. Het verschil tussen exitpoll en tussenstand staat daarom in tekst: in de legenda, en onder elk label zodra er meer dan één onzekere soort tegelijk in beeld is.

De sluier geldt alleen bij Grootste partij, waar een kleur een Partij is. Bij Partijsterkte en Winst en verlies is lichter al een waarde (minder aandeel, minder winst). Een sluier zou daar liegen, en de beeldproef van Partij uitgelicht liet zien dat "lichter: prognose" in de legenda naast een even licht vak voor 0% kwam te staan. Daar staat de soort onder elk label.

### 2. Hoe ver dimmen?

Een gedimde Provincie moet donkerder zijn dan elke gekozen Provincie, ook een zonder cijfers (neutraal, Oklab-lichtheid 0,368), en lichter dan de zee (0,268). Over alle 91 partijkleuren en de kaartkleuren (`dimmen.py`):

| Dimmen | gedimd | marge tot de gekozen Provincie | boven de zee |
| --- | --- | --- | --- |
| lichtheid × 0,45 | 0,185 tot 0,402 | -0,034 | -0,082 |
| lichtheid × 0,35 | 0,144 tot 0,313 | +0,055 | -0,124 |
| naar de zee, 25% | 0,304 tot 0,424 | -0,056 | +0,036 |
| naar de zee, 15% | 0,289 tot 0,362 | +0,006 | +0,022 |
| **naar de zee, 10%** | **0,282 tot 0,330** | **+0,038** | **+0,014** |

**Besluit:** de lichtheid schuift naar die van de zee en houdt 10% van het verschil, en 15% van de kleur. Variant B dimde grijs en 80% naar de zee: een gedimde BBB-Provincie (lichtheid 0,43) bleef zo lichter dan een gekozen Provincie zonder cijfers (0,37).

![Utrecht ingezoomd, oud en nieuw](kaart-herontwerp/voor-na-utrecht-0400.jpg)

### 3. Kadrering

De camera paste het RD-kader van Nederland in beeld; met de draai van -12° kosten de lege hoeken van dat kader veel ruimte. `kadrering_sweep` in `crates/gedeeld/src/kaart.rs` meet hoeveel van het vrije vak (graphics safe volgens EBU R 95, onder de legenda) het land vult, en hoeveel kleiner een kilometer in het noorden is dan in het zuiden (noord/zuid).

| | vult | noord/zuid |
| --- | --- | --- |
| variant B: kader, lens 28°, helling -46° | 29,0% | 0,71 |
| omtrek, lens 28°, helling -46° | 40,0% | 0,68 |
| omtrek, lens 28°, helling -28° | 63,8% | 0,48 |
| **omtrek, lens 12°, helling -34°** | **49,0%** | **0,78** |
| omtrek, lens 12°, helling -28° | 58,0% | 0,73 |

**Besluit:** kadreren op de omtrek (het convexe omhulsel van de buitenringen), met een lange lens van 12° en een helling van -34°. Nederland staat 1,7 keer zo groot in beeld en het noorden is minder verkleind dan in variant B. Een lagere camera vult meer, maar maakt Groningen en Fryslân te klein. Een opgetilde Provincie vult haar vak nu gemiddeld voor 26,7% (was 17,2%) en staat onder de legenda. De camera mag daarvoor verder weg (`kaart::klem`).

### 4. Labels

Contrast in het slechtste geval over alle vlakkleuren, met en zonder sluier (`labelcontrast.py`, WCAG-contrast, lineair gemengd zoals de Renderer):

| Labelstijl | naam (Hoofd) | waarde (Accent) | voorbehoud (Tekst) |
| --- | --- | --- | --- |
| **plaatje in Vlak, 92%** | **9,3:1** | **6,1:1** | **6,1:1** |
| zachte gloed, 72% | 4,0:1 | 2,6:1 | 2,6:1 |
| alleen tekstschaduw | 1,3:1 | 1,0:1 | 1,0:1 |

Een plaatje moet minstens 88% dekken om overal 4,5:1 te halen. Een zacht blok (hetzelfde plaatje met een zachte rand) was op het beeld niet van het gewone te onderscheiden.

![Blok, zacht blok, gloed, schaduw](kaart-herontwerp/labels.jpg)

Hoeveel van het land de labels afdekken (`bedekking.py`, met en zonder labels uit dezelfde Renderer): om 02.00 uur 29,1% bij variant B, **17,7%** nu. De labels zijn even groot gebleven, het land is groter.

**Besluit:** het plaatje van variant B blijft. De gloed en de schaduw zijn na dit experiment uit de code gehaald.

### 5. Kleurovergangen: lineair of Oklab?

`overgangen.py` meet voor elk paar partijen dat van grootste kan wisselen hoe diep de kleurkracht halverwege zakt. Lineair: gemiddeld 0,050, hooguit 0,112. Oklab: gemiddeld 0,049, hooguit 0,109. In Oklab zakt hij net zo diep, want een rechte lijn tussen twee tinten gaat door het grijs.

**Besluit:** lineair mengen. Het front zorgt dat een Provincie nooit in haar geheel een tussenkleur heeft: elke pixel springt binnen een smalle rand van oud naar nieuw.

![Het front om 02.00 uur, om de 0,16 s](kaart-herontwerp/front.jpg)

### 6. Duur en volgorde van de overgang

Met 0,5, 0,9 en 1,4 s per Provincie en 0,12 s tussen twee Provincies duurt een update van alle twaalf 1,8, 2,2 en 2,7 s (clips `overgang_s-0.5.mp4` en `overgang_s-1.4.mp4`, gemaakt voordat de labels met het front meeliepen). Bij 0,5 s groeien de fronten snel na elkaar en blijven ze te volgen. Bij 1,4 s is er de eerste halve seconde na het nieuws nog niets te zien, omdat het front zacht begint, en komt de laatste Provincie 2,7 s na het nieuws.

**Besluit:** 0,9 s per Provincie, van noord naar zuid, 0,12 s na elkaar. De snelheid van de Stijl schaalt dit mee. Het label krijgt zijn nieuwe waarde als het front halverwege is, zodat kleur en getal samen veranderen.

### 7. Grenzen en kustlijn

`grenzen_tellen` in `crates/renderer/src/kaart.rs` telt de lijnstukken in Nederland totaal, en hoeveel ervan korter zijn dan een pixel (daar rafelt een lijn):

| Grenzen | lijnstukken | korter dan 1 px |
| --- | --- | --- |
| variant B: alle ringen | 44.132 | 87% |
| alleen tussen Provincies | 4.922 | 78% |
| **tussen Provincies, vereenvoudigd tot 150 m** | **808** | **9%** |
| tussen Provincies, vereenvoudigd tot 400 m | 429 | 12% |

De ringen van het kaartbestand delen hun punten exact, dus een gedeelde grens is te vinden en wordt één keer getekend; vereenvoudigen per stuk tussen twee knooppunten (Douglas-Peucker) houdt de aansluitingen intact. De kust heeft geen lijn meer nodig: daar is de rand van het land de grens.

![Zeeland: alles, binnengrenzen, 150 m, 400 m](kaart-herontwerp/grenzen.jpg)

### 8. Nevelruis en codering

Een bewegende ruis in de sluier (`ruis=0.4`) kostte na H.264 4:2:0 op 8 Mbit/s 1,6 dB (65,2 tegenover 66,8 dB PSNR in de beelden met sluier): geen zichtbare blokken. Maar op het beeld leest hij als vlekken, niet als mist, en hij voegt niets toe aan wat de kijker moet zien.

![Met en zonder ruis](kaart-herontwerp/ruis.jpg)

**Besluit:** geen ruis, zoals de occlusie van de Zaal: stil beeld blijft stil. De ruis is uit de shader gehaald.

### 9. Tijd per beeld

`proef_kaartontwerp_tijd` meet CPU en GPU samen (wachtend op de GPU) met de Kaart in beeld, om en om oud en nieuw op een verder rustige machine (RTX 3080):

| | stil gemiddeld · p99 | overgang gemiddeld · p99 |
| --- | --- | --- |
| variant B | 1,67 · 2,45 ms | 2,13 · 2,74 ms |
| nu | 1,68 · 2,42 ms | 2,57 · 3,69 ms |

De eerste versie met een eigen bindgroep per vlak kostte 9,8 ms in rust en een p99 van 24 ms tijdens een overgang, boven de 20 ms van een beeld op 50 Hz. Het materiaal is daarom bindless (`Kaartvlak`): alle 682 vlakken van een Kaartset staan in één buffer.

## Gevolgen elders

- **Videowand.** Met de lange lens staat er rond een ingezoomde Provincie meer land en minder zee in beeld. Naast de Kaart tikken om terug te gaan naar Nederland lukt dus op minder plekken; de NL-knop linksboven blijft altijd werken.
- **Beeldproeven.** De proeven met de verzonnen prognose voor Utrecht (`proef_provincie`, `proef_videowand`) verwachten nu de kleur met sluier.

## Open keuzes

Deze keuzes kan geen proef beslissen. De standaard staat tussen haakjes.

1. **Welke soort cijfers geldt als zeker?** (voorlopige uitslag, uitslag en Doorrekening; een prognose niet). Let op: de standaardsoort van een Cijferset is een prognose, en die krijgt dus een sluier. Zie `kaartbeeld::zeker`.
2. **Hoeveel zekerheidsniveaus ziet de kijker?** De proef zegt: twee in kleur. Of het onderscheid tussen exitpoll en tussenstand in de legenda en de labels hoort, is een redactionele keuze.
3. **Verdwijnt de Kaartmodus Binnen?** Met de sluier ziet de kijker in elke modus wat al zeker is. Binnen is niet aangeraakt.
4. **België en Duitsland als silhouet?** Niet gebouwd. De lege zee is kleiner geworden doordat Nederland groter in beeld staat.
5. **Het karakter van de beweging.** 0,9 s per Provincie is een midden. Bij 0,5 s bleef het front te volgen; 1,4 s voelt traag na het nieuws.
6. **De kleuren van de Stijl.** Neutraal (zonder cijfers) ligt dicht bij de zee; een lichter neutraal geeft het dimmen meer ruimte.
7. **De Kaart in Blender bakken zoals de Zaal?** Niet gedaan: elke gemeentelijke herindeling zou dan een nieuwe bak vragen.
8. **De Kaart zichtbaar verbinden met de Eerste Kamer en de Doorrekening?** Niet gedaan.

## Kijktest

Een kit om met mensen die de kaart niet kennen te meten of ze in 3 seconden aflezen wat de kaart zegt, met de oude en de nieuwe kaart om en om per tester. Bouwen:

```sh
uv run --script scripts/kaart-herontwerp/kijktest.py <map>
```

Open `<map>/index.html` op een tv; `LEESMIJ.txt` beschrijft de opzet. De test is nog niet gedaan.

## Opnieuw draaien

Alles schrijft naar `KAART_ONTWERP` (standaard `/tmp/kaart-herontwerp`):

```sh
scripts/kaart-herontwerp/varianten.sh                      # proefbank: ontwerp en varianten (GPU)
scripts/kaart-herontwerp/codeer.sh                         # H.264-clips en PSNR
cargo test -p gedeeld -- --ignored --nocapture kadrering_sweep
cargo test -p renderer -- --ignored --nocapture grenzen_tellen
for s in nevelniveaus dimmen overgangen labelcontrast; do uv run --script scripts/kaart-herontwerp/$s.py .; done
uv run --script scripts/kaart-herontwerp/bedekking.py
```

De beelden van variant B komen uit dezelfde proefbank op `main`, met de proefbank erbij gezet.
