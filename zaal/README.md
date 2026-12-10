# De Zaal voor de Renderer

Geef `ZAAL_MODEL` de map met het Blender-model. Lever `blend/zaal.blend` aan of bouw het met `build.py` in die map. Als de modelmap `webexport.py` of `tools/fetch_polyhaven.py` bevat, gebruikt de export die voor gescande materialen. Het model van de Tweede Kamer staat in de privé-repository `wimjan123/blender-kit`.

Zet het bronprofiel in `$ZAAL_MODEL/zaal.json`. Voor een bestaande modelmap van de Tweede Kamer volstaat het meegeleverde [standaardprofiel](tweede-kamer.json). De export controleert de Stoelnamen en schrijft `zaal.json` naast `zaal.glb`. Het manifest bevat de hash van beide bestanden.

```sh
ZAAL_MODEL=/pad/naar/model zaal/maak.sh /pad/naar/zaal
uitslagavond-server --zaal /pad/naar/zaal
uitslagavond-renderer --rol ether --zaal /pad/naar/zaal
```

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

Nodig: `python3`, `blender` (5.2 of nieuwer, zonder scherm met `-b`) en een Nvidia-kaart voor de bak. De hele run duurde op een RTX PRO 6000 ongeveer 6 minuten (OptiX): de zaal bakken 2 minuten 42, de Stoelen 1 minuut 23, het omgevingsbeeld 41 seconden. Op de CPU duurt het naar schatting uren.

## Formaat van zaal.json

`zaal.json` is UTF-8 JSON. Gebruik meters en glTF/Bevy-assen. Y wijst omhoog. Voor Blender-coördinaten `(x, y, z)` wordt dat `(x, z, -y)`. Het [proefprofiel met 75 Stoelen](tests/afwijkend.json) laat de vereiste velden zien.

| Veld | Betekenis |
|---|---|
| `versie`, `naam` | Formaatversie `1` en een stabiele sleutel voor de Zaal. De server bewaart bewerkte vaste camera's per geladen Zaal zolang de sleutel gelijk blijft. |
| `stoelaantal`, `meerderheid` | Aantal Stoelen en het aantal Zetels voor een Meerderheid. |
| `stoelen` | Lijst met per Stoel `stoel: {vak, rij, nummer}` en `positie: [x,y,z]` bovenaan de rugleuning. Gebruik positieve nummers van 1 tot 255. De bijbehorende mesh heet `Stoel_<vak>_<rij>_<nummer>`. De lijstvolgorde is de index van de stoelkleuren in de Stand. |
| `stoelvolgorde` | Uitslagindeling als een permutatie van de indices in `stoelen`, beginnend bij index 0. De lijst bepaalt de vulvolgorde en de volgorde van de Kleurgolf. |
| `materialen` | `basiskleur` als sRGB-hex, exacte materiaalnamen in `bekleding`, en `ruwheid` en `glans` van de bekleding. Alleen de genoemde bekleding op een Stoel krijgt partijkleuren. Met `bies` en `naad` kun je optioneel delen van de bekleding dezelfde kleurovergang geven in een donkere tint. `stoel_gebakken` kiest welke stoelmaterialen licht uit de stoelkaart krijgen. |
| `kleurkracht_dimfactor` | Omgevingslicht bij maximale Kleurkracht, tussen 0 en 1, met 0 exclusief. Bij gekleurde Stoelen is het licht `factor ^ (Kleurkracht / 100)`. Bij Kleur uit is het licht 1. |
| `schil` | Vanaf `plafond_y` of `voor_z` hoort een punt bij de schil. Een camera op of voorbij die grens ziet de schil niet. `naamvoorvoegsels` markeert losse schilobjecten. `studioverloop: [vanaf_y, helemaal_y]` is optioneel. |
| `vliegruimte` | `achterwand` is `rond` of `recht`. Bij `rond` is `straal` de radius om de oorsprong. Bij `recht` is het de diepte vanaf z=0. `voor_halve_breedte` geldt bij een rechte zaal ook achter z=0. `voor_diepte` is de voorwand op +z. |
| `vliegruimte.vloer_rond`, `vloer_voor`, `vloer_overgang`, `plafond` | De vloer achter is een lijst van paren `[afstand, hoogte]`, oplopend op afstand. Bij een rechte zaal meet de afstand langs -z. Rond z=0 mengt de server over `vloer_overgang` meter naar `vloer_voor`. `plafond` is de maximale hoogte vóór de helling naar de studio. |
| `vliegruimte.studio`, `route_midden` | `studio` geeft `helling_van` op de z-as en de uiterste `hoogte`, `diepte` en `vloer` achter de voorwand. `route_midden` is het punt waar camera-overgangen naartoe buigen. |
| `standpunten` | A, S, D, F, G, H en `boven-het-paneel` als [Standpunt](../dashboard/src/typen/Standpunt.ts), met `vast: true`. `draai`, `helling` en `beeldhoek` zijn radialen. De lens gebruikt de verticale beeldhoek. |
| `cameraritten` | Q, W, E, T, Y, U als [Camerarit](../dashboard/src/typen/Camerarit.ts), met `vast: true`. Vul `opname` met minstens twee punten `[x,y,z,draai,helling,beeldhoek]` op 100 Hz. De hoeken zijn radialen. |
| `meerderheidslijn`, `meerderheidsgetal`, `vloertreden` | Optionele lijn als minstens twee punten op de vloer, plek van het getal en maatvoering van de treden voor de vloerbelichting. `vloertreden` bevat `vanaf`, `diepte`, `hoogte` en `aantal`. |

`materialen.afwerking` wijst namen of voorvoegsels met `*` toe aan `verzadiging`, lineaire RGB-factoren `kleur`, optionele `ruwheid`, `glans` en `metaal`, en factoren voor `contrast`, `fijner` en `relief`. Een exacte naam gaat voor een voorvoegsel. Bij meerdere passende voorvoegsels geldt de langste. `tinten` stelt per materiaal een hexkleur en optionele helderheidsfactor in. `desaturatie` stelt in hoeveel verzadiging een materiaal bij partijkleuren verliest. `verborgen` noemt delen van `Zaal_Vast` die de Renderer weglaat. `emissie` en `emissiefactor` regelen stralende materialen. `stoelwapen` benoemt het embleem dat bij een close-up wordt gedempt. `neutrale_bekleding` stelt de helderheid in waarmee bekleding buiten de Stoelen vergrijst.

Optionele `camerabewegingen` beschrijven gerichte overzichtsritten bij Graphics, zoals `zaal-opbouw` en `paneel-indalen`. Elk segment bevat `tot` als oplopende voortgang tot 1, `zacht: [start, stop]` en twee opstellingen `begin` en `einde`. `standpunt` verwijst via `letter` naar een vast Standpunt. `stand` bevat een positie en hoeken in graden. `richting` bevat een positie, doel en beeldhoek in graden, met optionele offsets `variatie: [positie, doel, beeldhoek]` voor de omvang van de coalitie. Zonder baan gebruikt de server A of Totaal boven het paneel. `aanschuif_vanaf: [x,z]` en `aanschuif_voor_z` zijn optionele grenzen voor gerichte partijshots.

`stoelhoogte` en `stoelvoet_voor` geven in meters de voetpositie ten opzichte van de gemeten rugleuning. `materialen.opbouwkleur` geeft de optionele wachtkleur bij Opbouw. `titellicht` bevat `spot`, `doel` en `vloerplek`. Met `sleutellicht` kun je de grenzen voor close-uplicht opgeven via `voor_z`, `straal`, `plafond_y`, optioneel `laag_voor: [z, hoogte]` en `laag_achter: [afstand, hoogte]`. Zonder die grenzen gebruikt het close-uplicht de vliegruimte. `schil.studio_stil_y` geeft optioneel de hoogte waarop de Renderer een langzame camerabeweging in de studio als rustig genoeg voor de Meerderheidslijn beschouwt.

`export` bevat optionele Blender-instellingen voor normalen en baklicht. Het Tweede Kamer-profiel laat alle sleutels zien. Zonder `export` blijven de lampen op de waarden uit het Blender-model.

## Waarom niet in Git

De uitvoer is ongeveer 410 MB: `zaal.glb` 18 MB, `lichtkaart.bin` 268 MB (8192 bij 8192 pixels, 4 bytes per pixel) en `stoelkaart.bin` 67 MB. Dat past niet in de gewone Git-geschiedenis, en Git LFS van GitHub heeft een quotum van 1 GB opslag en verkeer per maand, dus elke CI-run of verse checkout zou dat snel opmaken. Daarom staat alleen de exportstap in Git. `manifest.json` in de uitvoer noemt de sha256 van elk bestand, zodat je twee Zalen kunt vergelijken.

CI heeft geen GPU en geen Zaal. De check **Renderer-beeld** tekent daarom de graphics zonder Zaal, en de proef met de echte Zaal staat in `cargo test` uit (`proef_gpu`, zie de README in de root).

## Wat de exportstap doet

1. De Zaal bouwen in Blender (`build.py` uit de modelmap) met de gescande materialen van Poly Haven.
2. **Normalen draaien per los onderdeel.** Een gesloten vorm die binnenstebuiten staat draait om. Voor een open vlak kijkt een ray cast een paar centimeter voor en achter het vlak: raakt de voorkant ander materiaal en is de achterkant vrij, dan draait het vlak om. Zo wijst het front van de interruptiebalk niet meer de holte van 14 mm in, en bakt het niet meer zwart. Beslist de ray cast niets, dan geldt de oude regel: van het midden van de zaal af is verkeerd om.
3. Alle vaste delen samenvoegen tot `Zaal_Vast`, met een tweede UV-laag voor de lichtkaart. De eilanden worden ingepakt op hun echte vorm (`--pak CONCAVE`), niet als rechthoek.
4. Licht bakken met Cycles: de plafondspots, hanglampen, tribunelampen en het daglicht door het glas. De spots onder de tribune hangen in het model vlak voor de wand en tekenen er elk een lichtboog op, zoals op de foto's. Metaal is tijdens de bak mat; glas is tijdens de bak helemaal doorzichtig, zodat het daglicht de lichtschacht in valt. De Stoelen werpen schaduw op banken en vloer.
5. **De Stoelen** krijgen hun eigen lichtkaart, `stoelkaart.bin`: elke unieke stoelmesh krijgt een lichtkaart-UV en bij het bakken krijgt elke Stoel een eigen vak (`stoelkaart.json`). De kaart bewaart alleen licht, geen kleur, dus de Stoelen kunnen nog van kleur wisselen. De bekleding is tijdens de bak neutraal grijs. `materialen.stoel_gebakken` bepaalt welke delen dit licht krijgen: Bevy maakt per deel met een lichtkaart een eigen groep van vier, en alle zes delen van 150 Stoelen kostten 6 ms per beeld.
6. **Ontruisen**: beide kaarten gaan na de bak door OIDN (de Denoise-node van de compositor). Een lichtkaart heeft geen textuur, dus het filter maakt het plafond glad zonder iets weg te poetsen.
7. **Omgevingsbeeld voor reflecties** (#65): Cycles neemt de zaal op als kubus van zes vlakken van 1024 px (256 samples, 49 seconden op een RTX PRO 6000), vanuit het midden van de doos om alles wat vast staat. Hier zijn metaal en glas echt, en het daglicht en de Stoelen staan erin. De Renderer zet die kubus in een reflectieprobe met de doos van de zaal als grens, filtert hem één keer op de GPU en geeft er alleen glans mee: licht en schaduw blijven uit de bak.
8. `zaal.glb` en `zaal.json` schrijven en opnemen in het manifest.

## Uitvoer

| Bestand | Inhoud |
|---|---|
| `zaal.glb` | Het model. Elke Stoel heet `Stoel_<vak>_<rij>_<nummer>`. |
| `zaal.json` | Het zaalprofiel voor de server en de Renderer. |
| `lichtkaart.bin` | Het gebakken licht als RGB9E5 (kop `LK95`, breedte, hoogte). |
| `stoelkaart.bin` | Het gebakken licht van de Stoelen, in hetzelfde formaat; 4096 px, 13 bij 12 vakken (ongeveer 315 px per Stoel; met 3072 px waren de overgangen van licht naar schaduw op de kuip grof). |
| `stoelkaart.json` | Per Stoel (`Stoel_<vak>_<rij>_<nummer>`) zijn vak in `stoelkaart.bin`, in UV van glTF (v omlaag). |
| `standpunten.json` | De camera's uit het model in de assen van Bevy. De hoofdcamera achter de Voorzitter is `zaal-3`. |
| `licht.json` | De lampen met hun sterkte in Bevy-eenheden. Alles zit in de bak; de Renderer gebruikt ze live alleen voor glans en voor wat niet gebakken is (lampen, microfoons, klapstoelen). Een oudere Zaal had het daglicht `live`. |
| `omgeving.bin` | Het omgevingsbeeld voor reflecties: zes vlakken onder elkaar (+X, -X, +Y, -Y, +Z, -Z, in de assen van de kubustextuur), in hetzelfde formaat als de lichtkaart. 25 MB. |
| `omgeving.json` | Waar de kubus is opgenomen en de halve maten van de zaal, in de assen van Bevy. |
| `omgeving-voorbeeld.png` | De zes vlakken naast elkaar om te bekijken; de Renderer gebruikt hem niet. |
| `manifest.json` | Driehoeken, Stoelen, omgedraaide onderdelen, gegevens van de bak en de sha256 van elk bestand. |
| `lichtkaart-voorbeeld.png`, `stoelkaart-voorbeeld.png` | De lichtkaarten om te bekijken; de Renderer gebruikt ze niet. |

Zonder `omgeving.bin` start de Renderer gewoon, met een waarschuwing, en zijn metaal en glas mat. Een oudere Zaal zonder `stoelkaart.bin` werkt ook: dan krijgen de Stoelen live licht en is het daglicht live.

## Licht en beeld in de Renderer

Alle instelwaarden staan in `BEELD` in `crates/renderer/src/beeld.rs`: belichting (EV100 0,3), toonweergave (ACES: meer contrast en diepte dan TonyMcMapface), een zachte gloed om spots en daklicht, een neutrale witbalans en iets minder verzadiging (ACES verzadigt zelf al), een lichte vignet (boven en onder sterker dan opzij, waar de Graphics staan), occlusie uit de diepte (`occlusie.rs`: hoeken en de vloer naast bureaus iets donkerder, ook op het gebakken licht, ongeveer 0,5 ms per beeld; dezelfde stap legt licht op de vloer: het licht rond de voeten van het blok in de Opbouw, de lichtplek van de Titelkaart en de lijn bij 76, alleen op tapijt en treden, want hij kent de hoogte van de treden van de rijen; de lijn bij 76 valt ook op de stootborden, zodat hij één gloed is) en hoe ver de lampen live reiken (12 m). Na het laden past `afwerking.rs` de materiaalinstellingen uit het zaalprofiel toe. In de Tweede Kamer zijn die: hout iets donkerder, zijdeglans gelakt en met een fijnere nerf, de bladen van de bureaus donkerder dan het hout eromheen, het tapijt grijsgroen en donkerder, het plafond iets donkerder en warm beige, de tribune donkerder, de hanglampen glanzend aluminium, en mipmaps voor alle texturen, zodat fijne patronen in de verte niet flikkeren. `zaal.rs` geeft al het hout één honingkleurig perenhout (#D48E3E, met de helderheid uit het model) en de Stoelen hun eigen koningsblauwe leer (#223A9A) met een zachte glans; het model gaf zalmroze, limoengroene en elektrisch blauwe tinten. De kleuren zijn gekozen naast foto `zaal-1` en `zaal-3`. Zolang de Stoelen partijkleuren hebben, verliest het hout de helft van zijn kleur (warm lichtbruin met dezelfde helderheid), zodat oranje Partijen als de VVD en de SGP niet wegvallen tegen de bureaus. Dat geldt ook voor het leer op de balies vooraan en de lamellen op de wand; bij hun oranje of warmbruine textuur rekent `zaal.rs` de gemiddelde kleur van de textuur mee. Het leer van de Stoelen krijgt een 2,6 keer zo sterk kleurverschil, een 4 keer zo sterke normal map en een zachte glans: de textuur uit het model is bijna vlak. De bies en de naad van een Stoel krijgen een donkere tint van zijn leer (`zaal.rs`); in het model zijn ze blauw. De voetplaat tussen de binnenste poten van de voorzittersbank (materiaal `middenvak_alu`, in `Zaal_Vast`) laat de Renderer weg: hij las als een wit streepje onder de katheder. De vloer eronder is zwart gebakken, dus daar ligt nu een smalle donkere streep, zoals de donkere voeten onder de buitenste poten; een nieuwe bak zonder die plaat haalt hem weg. In een close-up op Stoelen valt een zachte spot schuin van boven en opzij op de Stoelen waar de lens op scherp staat (`zaal.rs`, met zachte schaduwen (PCSS, schaduwkaart van 2048 px), onder het plafond, ook onder het lage plafond van de nis en de tribune), houdt het leer van de Stoelen 40 procent van zijn gebakken licht en de rest van de Zaal 30 procent, en wordt het wapen een donkere laag over het leer: een Stoel loopt van licht naar schaduw en de muur achter de banken loopt naar donker. Staat er geen Stoel in beeld (de vlag, de katheder, een wand), dan vloeit die close-up-belichting in 0,6 seconde terug naar het gewone gebakken licht: anders viel de spot willekeurig op de architectuur. Een vlak licht uit de bak (boven het podium) geeft live een zachte, brede glans in plaats van een kegel met een harde rand. Gekozen naast foto's van de plenaire zaal aan de Bezuidenhoutseweg. Gloed, toonweergave en kleurcorrectie werken alleen op de Zaal: de Graphics komen er daarna overheen en veranderen niet. De kom van elke plafondspot straalt in de Renderer, zoals de lamp in Cycles; de lens van het model zit erachter.

## Vergelijken met Cycles

`--beelden` rendert na het omgevingsbeeld Cycles-beelden vanuit Standpunten uit het model, met hetzelfde licht als de Renderer en dezelfde belichting (EV100 0,2, AgX als toonweergave; zonder de kleurcorrectie en gloed van de Renderer). De proef `drie_standpunten_naast_cycles` tekent dezelfde Standpunten in de Renderer.

```sh
ZAAL_MODEL=/pad/naar/model zaal/maak.sh /pad/naar/zaal --alleen-omgeving --beelden zaal-3,overzicht-zaal,dassenman-zaal --beelden-map cycles
UITSLAGAVOND_ZAAL=/pad/naar/zaal UITSLAGAVOND_BEWIJS=cycles \
  cargo test --release -p renderer drie_standpunten -- --ignored
```

Met twee kaarten kies je de kaart voor Blender met `CUDA_VISIBLE_DEVICES=1` en voor de Renderer met `DRI_PRIME=pci-0000_33_00_0`.

`zwart_per_materiaal` in het manifest telt het hele oppervlak van een materiaal, ook onderkanten die tegen de vloer liggen. Het is alleen zinvol voor een open paneel, zoals `middenvak_paneel` (het front van de interruptiebalk).

## Plattegrond voor server en dashboard

`zaalkaart.py` haalt uit `zaal.glb` waar de 150 Stoelen en de 18 hanglampen staan en schrijft dat als Rust-code naar `crates/gedeeld/src/zaalkaart.rs`. Het dashboard gebruikt die gegevens voor de plattegrond van de Tweede Kamer (`cargo test -p gedeeld` zet het in `dashboard/src/typen/zaalkaart.ts`). Werk bij een modelwijziging ook `stoelen` en `stoelvolgorde` in het zaalprofiel bij.

```sh
blender -b --factory-startup --python-exit-code 1 --python zaal/zaalkaart.py -- /pad/naar/zaal/zaal.glb crates/gedeeld/src/zaalkaart.rs
rustfmt --edition 2024 crates/gedeeld/src/zaalkaart.rs
```

Een beeldenreeks van een camera-overgang met de echte Zaal maakt `scripts/camera-reeks.sh <zaalmap> <uitmap> A G`.

Een beeldenreeks van de kleurgolf tussen twee sets (voorbeeldgegevens) maakt `scripts/kleurgolf-reeks.sh <zaalmap> <uitmap>`. Een overzicht van alle Stoelen binnen de onzichtbare ruimte: `STAND='{"positie":[0,4.5,2.0],"draai":0,"helling":-0.55,"beeldhoek":1.75}'`.

## De onzichtbare ruimte van de camera

`ruimte.py` tekent de ruimte waarin de camera mag vliegen in Blender naast het model: vloer net boven de banken (30 cm boven het hoogste van banken en tafels, ook 60 cm opzij), wanden 10 cm binnen de muren, plafond 50 cm onder de laagste hanglamp. Losse voorwerpen tellen niet mee (microfoons, schermen, de katheder). Het meet de Zaal met stralen, schrijft de gemeten maten naar JSON en bewaart `ruimte.blend` met het model en de ruimte, plus twee beelden van boven en opzij. Werk bij een modelwijziging ook `stoelen` en `stoelvolgorde` in het zaalprofiel bij.

```sh
blender -b --factory-startup --python-exit-code 1 --python zaal/ruimte.py -- \
    /pad/naar/zaal/zaal.glb crates/gedeeld/src/ruimte.json /pad/naar/uitmap
```

De tests van de server controleren dat de ruimte onder alle hanglampen ligt, dat de vloer boven elke Stoel ligt en dat de vaste Standpunten erin staan.

### De studio en de schil

Totaal vanaf voorzitter (Standpunt A) staat niet in de Zaal maar erboven en erachter, op 13 m hoogte en 11 m achter het midden, 31,5 graden omlaag, met een lens van 48 graden. Van daar oogt het halfrond minder plat dan vanaf de wand achter de Voorzitter, zodat de Stoelen groter in beeld staan, het plafond uit beeld is en de lege kabinetsbanken vooraan grotendeels onder de rand vallen. De verhouding met de Graphics: de achterste rij staat op y 433, ruim onder de kaartjes van de Zetelverdeling (tot y 360), en in het midden, waar het Opbouwlabel staat (vanaf y 760), reiken de Stoelen tot y 686; opzij lopen de voorste Stoelen door tot y 860. Sjablonen met een paneel onderin (Uitslag van een Stemming, Zetelbalk, Coalitiebalk) kiezen Totaal boven het paneel (`camera::BOVEN_HET_PANEEL`): steiler, met alle Stoelen van y 130 tot 493. Zolang de camera in de studio staat, legt `crates/renderer/src/studio.rs` boven en onder in beeld een donker verloop, tot net boven de achterste rij en vanaf net onder de voorste Stoelen; de tribune en het balkon zijn donkerder afgewerkt (`afwerking.rs`), zodat de boog van de Kamerbanken het lichtst is.

Dat werkt als in een virtuele studio. De server laat de camera daar vliegen: boven de Voorzitter loopt het plafond van de ruimte zacht op naar de studio, en achter de voorwand mag de camera boven 4 m (`Ruimte` in `crates/server/src/camera.rs`). De Renderer splitst bij het laden de schil af (`crates/renderer/src/schil.rs`): alles boven 5 m (plafond, daklicht, hanglampen en spots) en alles achter z 4,55 (de nis achter de Voorzitter met de zuil, het lage plafond en de voorwand). Elk deel van het model houdt twee meshes, heel en zonder schil, en tekent de mesh die bij de plek van de camera past; alleen als twee camera's in één Renderer het oneens zijn (het Voorbeeld), staat de schil los op een eigen laag die alleen een camera in de Zaal ziet. Een camera die van A de Zaal in vliegt, ziet het plafond dus pas als hij eronder is.
