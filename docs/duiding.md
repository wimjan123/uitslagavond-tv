# Duiding tijdens de uitslagavond

Open tijdens de uitzending **Uitzending > Duiding**. Bij **Uitslag** staan de laatste zetel, kabinet plus één partij, het gewicht van de provincies en de basis van de prognose. De beschikbare cijfers bepalen welke beelden je ziet. Kies een partij voor de onzekerheidsmarge of kiezersstromen. Bij **Coalities** vind je de sleutelpartij, politieke blokken en de coalitiekaart. Bij **Gemeenten** kun je één of twee gemeenten tonen.

Onder **Nederland > Voortgang telling** kies je de kaart of **Nog open**. Onder **Eerste Kamer** staan vier hoofdkeuzes. Kies bij **Zetelverdeling** voor zaal, balk of staven. **Winst en verlies** vergelijkt alle partijen. Bij **Partij uitgelicht** kun je één partij vergelijken met een eerdere verkiezing of verwachting. **Meerderheid** toont de zaal of beide Kamers. Kies eerst de weergave onder de tegel en klik dan op het beeld.

Open voor de repetitie **Voorbereiden > Duiding**. Zet één vraag klaar en controleer het Voorbeeld. **Take** gebruikt de versie van het hele Voorbeeld. Een aanwijzing, een tik op de Videowand en de afspeelknoppen van de terugblik veranderen de Ether niet. **Correctie live zetten** werkt de getoonde uitslag wel direct bij.

## Repetitie voor de Regie

| Onderwerp | Handeling | Controle |
| --- | --- | --- |
| #129 Studio | Zet een provincie klaar op een ingemeten camera en wissel naar de Kaart en terug. | Het glas rust op tafel. Voorwerpen voor het glas dekken het af. Bij verloren tracking verdwijnt het paneel. Gebruik per stand in het Studiopakket `zonder_contact` of `zonder_reflectie` bij een onbetrouwbare plaat. |
| #130 Bijwerken | Pas de cijfers van dezelfde Graphic aan. Probeer Bijwerken en daarna Correctie. | De oude grens blijft bij normale snelheid 0,35 s staan. De beweging duurt 0,9 s. De melding verdwijnt binnen 6 s. Een correctie noemt de oude en de nieuwe aantallen. Kies bij Partij uitgelicht een oudere uitslag of verwachting. |
| #131 Exitpoll | Bewaar onder Uitslag de aanloop of een stille preset met één vraag. Zet de preset klaar en geef Take. | Het beeld wacht op de Regie. Er is geen Take op een kloktijd. Passeer 38 of 76 in beide richtingen. Stel de aanloop en de rust van het accent in bij Stijl. |
| #132 Geluid | Kies de uitgang, gebeurtenissen en vertraging. Druk op Toepassen. | De standaard is uit. Test ook overslaan, afbreken, Reserve en Alle signalen uit. |
| #133 Bron en onzekerheid | Vul de brongegevens in. Kies Onzekerheid of Laatste restzetel bij een geschikte set. | Een ontbrekend cijfer blijft weg. Een gemeten nul blijft zichtbaar. Een vergrendelde set wordt daardoor niet vastgesteld. |
| #134 Partijen | Laad onderzoek voor de nettostromen. Selecteer in Coalities de deelnemende partijen. | De teller geeft aan in hoeveel minimale meerderheden de gekozen partij voorkomt. Bij weglaten van één deelnemer valt zo'n meerderheid weg. Een blok is een eigen optelling van de Redactie. |
| #135 Kaart | Zet in Uitzending bij Provincies een provincie klaar. Kies daarna bij Duiding > Gemeenten één of twee gemeentecodes. | Controleer de provincie met haar uitslag in staven. Controleer daarna de gekozen gemeenten en hun cijfers. |
| #136 Camera | Laat E uitlopen en houd het eindbeeld vast. Probeer ook Aanschuiven, een opgenomen rit en een knip. | De rit eindigt, ook bij een oud herhaalverzoek. De meerderheidslijn volgt de actieve Zaal. De vaste studiocamera blijft op haar statief. |
| #137 Presentator | Open `/presentator` op de eigen monitor. Kies een provincie of partij op de wand, kies de camera en zet de combinatie klaar. | Controleer de vrije plek in Voorbeeld. Neem met Take over. De aanwijzing blijft op de eigen monitor. De wand kan intussen een eerdere stand laten zien. |
| #138 Kleur | Bekijk Kleurproef in kleur, in grijs en met verminderd kleurzicht. | Waarschuwingen blijven in de Regie. Controleer ook de getekende uitslag op beide uitgangen. |

De terugblik bewaart maximaal 64 vrijgegeven momenten van Ether en Videowand samen, met de hele zetelverdeling, het versienummer en het tijdstip in UTC. Een lopende terugblik houdt het gekozen moment vast. De server gaat bij afspelen na vier seconden naar de volgende stand. **Nu** sluit de terugblik. Via **Naar Voorbeeld** en **Take** kan een als terugblik gemarkeerde stand de Ether in. Een wissel van uitzendmodus begint met een lege geschiedenis.

## Cijfers aanleveren

Het optionele veld `info` staat in een set van het bestaande invoerbestand. Dit fragment toont fictieve waarden voor een exitpoll. Gebruik de sleutels uit de partijlijst.

```json
{
  "info": {
    "kwantielen": {
      "d66": [23, 23, 24, 24, 24, 25, 25, 25, 25, 25, 25, 26, 26, 26, 26, 26, 27, 27, 28, 29]
    },
    "marges": { "vvd": 2 }
  }
}
```

De twintig waarden zijn de zetelaantallen op de kwantielen 2,5%, 7,5% en zo verder tot en met 97,5%. Ze staan in oplopende volgorde. Eén stip vertegenwoordigt 5% van de verdeling. Als de bron alleen een marge in zetels geeft, vul dan alleen `marges` in.

| Veld in `info` | Betekenis |
| --- | --- |
| `geteld_promille`, `gemeenten_binnen`, `opkomst_promille` | De bronregel gebruikt de eerste beschikbare maat in deze volgorde. Gebruik 0 tot en met 1000 of een paar als `[8, 12]` voor de gemeenten. |
| `onbeslist` | Zet op `true` als de bron of de Redactie de koppositie openhoudt. |
| `vastgesteld` | Alleen bij expliciete bevestiging, met soort `uitslag` en ingevulde bron. |
| `volledig` | Alleen voor een complete telling. |
| `herkomst` | Alleen een provinciecode zoals `PV26` als de bron het verband met de zetelwijziging bevestigt. |
| `vergelijkbare_gemeenten` | Lijst met gemeentecodes die bij de vorige verkiezing vergelijkbaar waren. Zonder geldige koppeling vervalt het verschil in procentpunten. |

Probeer Laatste restzetel met [de telling van 2025](../cijfers/uitslag-tk2025.json). Gebruik voor Gemeenten de [volledige repetitie van 04.00 uur](../cijfers/repetitie-ps-2027/README.md). De provinciale stemtotalen zijn daar de som van de gesimuleerde gemeentecijfers.

De laatste restzetel gebruikt een volledige Tweede Kamertelling met stemmen per lijst, zonder samengevoegde restgroep. De berekening vergelijkt de grootste gemiddelden zonder tussentijds af te ronden en controleert de aangeleverde zetelverdeling. Bij een beslissende gelijke stand blijft de uitkomst open. Zie [Zetelverdeling over partijen van de Kiesraad](https://www.kiesraad.nl/verkiezingen/tweede-kamer/uitslagen/zetelverdeling-over-partijen).

Laad [het fictieve onderzoeksbestand](voorbeeld-onderzoek.json) onder **Uitslag > Kiezersonderzoek**. Elke stroom geeft de herkomst, bestemming en het geschatte aantal in de opgegeven eenheid. De grootste drie nettostromen per richting krijgen een eigen regel. Overig bevat de rest per richting. Alleen een volledig onderzoek krijgt een totaalsaldo. De optionele kaart gebruikt twee benoemde assen en coördinaten van -100 tot 100 uit dezelfde bron.

## Geluidsregie

Start de testontvanger op de machine van de actieve Renderer.

```sh
python3 scripts/ontvang-osc.py --zelftest
python3 scripts/ontvang-osc.py --poort 9000
```

Voor een andere ontvanger stelt de technicus op de Renderer `UITSLAGAVOND_OSC_HOST` in op het IPv4-adres. Standaard is dit `127.0.0.1`. Laat de ontvanger dan met `--adres` luisteren op het lokale studioadres. De Regie kiest een UDP-poort vanaf 1024, Ether of Reserve en een vertraging van 0 tot 500 ms. Elk OSC-bericht heeft de typeaanduiding `,hh`, met het volgnummer van de zender en het beeldnummer van de gebeurtenis als twee 64-bits gehele getallen in netwerkvolgorde. De teller begint opnieuw bij een nieuwe Renderer.

| Adres | Gebeurtenis | MIDI CC op kanaal 1 |
| --- | --- | --- |
| `/uitslag/stap` | Stap in de Opbouw | 20 |
| `/uitslag/zetels` | Begin van de zetelverschuiving | 21 |
| `/uitslag/meerderheid` | Accent op de beslissende zetel | 22 |
| `/uitslag/paneel` | Het AR-paneel verschijnt of wisselt | 23 |

De ontvanger schrijft per bericht één JSON-regel. Voeg voor een bestaande raw MIDI-uitgang bijvoorbeeld `--midi /dev/snd/midiC2D0` toe. De puls geeft waarde 127 en daarna 0. De mengtafel bepaalt de klank. Bij samenloop gaat de meerderheid voor. De wachtrij bevat hoogstens 16 signalen en laat een signaal meer dan 42 ms na het geplande verzendmoment vervallen. UDP bevestigt geen ontvangst. De Regie ziet alleen lokaal waarneembare verzendfouten. Controleer aankomst met de ontvanger en meet beeld en geluid samen in de studio.

## Beeldproef en uitgangen

Stel `UITSLAGAVOND_ZAAL` en `UITSLAGAVOND_EK` in op de twee gebakken Zalen. Gebruik een aparte map voor elke meting.

```sh
export UITSLAGAVOND_BEWIJS="$PWD/target/renderer-beeld"
scripts/cargo-werk.sh test --locked -p renderer --lib --bins -- --ignored --test-threads 1 --nocapture graphic::proef::avond_ graphic::proef::elk_vast_sjabloon proeven::wat_voor_het_paneel proeven::het_land_landt proeven::glas_en_contact kaart::proef::gpu::
```

De proef bewaart 1080p-beelden van het leer bij 0, 50 en 100% Kleurkracht. Op 50% is er ook een opname met alleen direct licht. De Zaal gebruikt de bestaande lichtberekening van Heaven. Er is geen losse RTAO-pass op halve resolutie. Bij 50 beelden per seconde is het tijdsbudget per beeld 20 ms. De GPU-meting zegt niets over uitval verderop in de keten.

SDR blijft de standaard. De toepassing doet geen extra omzetting naar videobereik. Meet op de werkelijke uitgang waar de keten volledig bereik naar videobereik omzet. Controleer zwart, wit en verzadigde kleuren voor en na compressie, op Ether en Reserve. De huidige uitvoer garandeert geen 10-bits HLG. Die optie blijft daarom buiten de bediening.

### Kleurwaarden terugmeten

Na de beeldproeven meet [duiding.py](../scripts/kleurmeting/duiding.py) de mediaan van vakjes van 5 bij 5 pixels op vaste plekken in beide Zalen, de Kaart, de Zetelbalk en het glas. Gebruik Python met Pillow. De optionele vergelijking met H.264 gebruikt ffmpeg met libx264, 4:2:0 en CRF 20 op een stilstaand beeld.

```sh
python3 scripts/kleurmeting/duiding.py "$UITSLAGAVOND_BEWIJS" --h264 > "$UITSLAGAVOND_BEWIJS/kleuren.csv"
```

De CSV vermeldt de beeldnaam, pixelcoördinaten, invoerkleur en beide gemeten waarden. De drie glasmetingen hebben geen effen referentiekleur omdat de achtergrond meespeelt. Bij een ander zaalmodel of andere camerastand moeten de meetplekken opnieuw worden gecontroleerd. De compressieproef vervangt de controle van de omroepverbinding niet.
