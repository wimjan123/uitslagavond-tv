# Beeldproef van de Zaal

**Nog niet vrijgeven voor 1080p50.** Op de RTX 3080 duren sommige beelden van beide Kamers
langer dan 20 ms. De proef zonder venster controleert de HDMI-uitgang en de mixer niet.

Op 2 januari 2027 tekende `renderer-heaven meet` per proef 1500 beelden op 1920 × 1080, zonder pauze.
De Zaalpakketten kwamen uit Blender 5.2.2 met kitversie `47f1a6b`. De tijd omvat het wachten op de GPU.

| Zaal | Proef | Mediaan | Langste beeld | Boven 20 ms |
| --- | --- | ---: | ---: | ---: |
| Eerste Kamer | rit | 13,72 ms | 32,15 ms | 17 |
| Eerste Kamer | kleurgolf | 11,16 ms | 24,52 ms | 9 |
| Tweede Kamer | rit | 12,90 ms | 27,22 ms | 19 |
| Tweede Kamer | kleurgolf | 13,08 ms | 27,51 ms | 19 |

In elke reeks vielen alle overschrijdingen in één aaneengesloten groep. Bij herhaling van de rit
door de Eerste Kamer kostten 16 beelden achter elkaar meer dan 20 ms. De oorzaak is nog onbekend.

## Beeldkwaliteit per uitgang

* Het Voorbeeld stuurt 1280 × 720 naar de Regie. Alleen daar rekent de engine de Zaal op een lagere
  resolutie uit en vergroot hij die voor het eindbeeld. Dit geldt ook voor de Ether-monitor in het dashboard.
* De Ether en Reserve tekenen standaard op 1920 × 1080, met 50 beelden per seconde als doel.
  Een groter schermformaat verhoogt de tekenmaat. Bij een 720p-uitgang wordt het eindbeeld verkleind.
* `Opname`, `--beeld` en `--reeks` tekenen twee keer zo breed en hoog. Voor Full HD wordt dat
  3840 × 2160. Na alle lagen middelt de Renderer elk blok van 2 × 2 pixels in lineair licht.
  Een draaiboek loopt in stappen van 20 ms, ook als het tekenen langer duurt. `--reeks` volgt de
  server in werkelijke tijd en kan daardoor minder beelden opslaan dan gevraagd.
* `renderer-heaven meet` gebruikt de live-instelling. `stil` en `reeks` gebruiken standaard de opnamekwaliteit.
  Vergelijk een Zaal met de live-uitgang via `ZAAL_RECONSTRUCTIE=volledig`. Met `eigen` reproduceer
  je de vroegere schaal van 720p naar 1080p. Beide keuzes gebruiken nu de stabilisatie bij stilstand.

Bij een vaste camera, gelijk licht en dezelfde vloer kan de engine langer details uit opeenvolgende
beelden combineren. Bij beweging of een knip stopt dit meteen. Een nieuwe Stoelkleur maakt alleen
de betreffende pixels ongeldig. Na vijftig gelijke beelden kan de hele Zaal blijven staan.
De beeldproef `microfoons_blijven_zichtbaar_en_stil_in_de_zetelbalk` dwingt de Renderer om door te
tekenen. Hij controleert het contrast van de vier microfoons en telt sterke helderheidssprongen in
twintig beeldparen, zowel live als bij een opname.

Bij de proef van 29 december 2026 op de RTX 3080 duurden 241 van de 9000 volledig doorgerekende
beelden langer dan 20 ms. Dat waren zes reeksen van 1500 beelden op native Full HD, zonder venster
en zonder pauze tussen beelden. Bij een tweede proef met een geplande start om de 20 ms waren dat
130 van de 9000. De langste knip duurde toen 80 ms. Dit zijn rekentijden, geen telling van gemiste
beelden op de mixer. De eerdere proeven verderop beschrijven de toenmalige instellingen.

## Van Stand naar beeld

* Open één `app::Uitgang` per uitvoer met `Uitgang::open(map, maat, methode)`. Dit levert ook de vaste `Zaal`.
  De 198 lichtbronnen van de Tweede Kamer worden 137 lampen. In de Eerste Kamer zijn er 111 lampen uit 111 bronnen.
  Spots en puntlichten nemen de straal van de bron over. Invullicht krijgt geen eigen spiegeling in de lak.
  Vlaklichten nemen hun halve zijden en oriëntatie over uit het model. Bij oudere pakketten bepaalt de naam de afmetingen.
  Brede vlakken met een begrensde bundel bestaan uit meerdere spots.
  Naburige gelijkgerichte spots met gelijke kleur delen buiten de rij langs de wand een lamp. De bundeling en breedte zijn benaderingen.
* Geef elke uitgang één `Beeldklok`. Roep voor elk beeld eenmaal `stap` aan, bij een opname met 20 ms.
  Geef elke nieuwe Stand aan `zaal::Volging::volg(profiel, stand, rol, &klok)`.
  Voor de server doet `volging::Ontvangst::ontvang(volger, profiel, rol, &klok)` dit. De camerabuffer volgt
  afzonderlijk de tikken van de server. `Ontvangst::punt(rol, nu)` geeft de camera met wereld en snede.
* Bij een verticale beeldhoek onder 46 graden opent het diafragma geleidelijk tot f/2,8 bij 40 graden.
  De scherpstelling volgt de middelste afstand van de rugleuningen rond het beeldmidden.
  Een Persoonskaart verlegt de scherpte naar de gekozen Stoel en opent verder tot f/2.
* `Volging::beeld(zaal, punt, maat, &klok)` levert het Frame, de bekleding per Stoel en het vloerlicht.
  `Volging::opbouw()` levert begin, stappen en eventueel het moment van overslaan voor `layout2d::Moment`.
* Roep tijdens het starten `Uitgang::warm` aan met een Zaalbeeld, ook bij een opening op de Kaart. Dit tekent acht
  verborgen beelden. `teken(beeld, rust)` gebruikt alleen bij rust een geslaagde trace op dezelfde maat. Geef
  alleen rust door als ook de camera, alle materialen en het licht zijn uitgewerkt. Een knip of `formaat` dwingt
  een trace af. `ander_beeld` laat de laatste trace ongemoeid.

## Zelf draaien

Gebruik de SDK van de engine met Slang en voor DLSS ook de gedeelde bibliotheken op het zoekpad. Bouw met
`cargo build --release --locked -p renderer`.
Voor het inpakken zijn Python met NumPy en Pillow en het lettertype DejaVu Sans Bold nodig. Voor de reeks is
ook ffmpeg met libx264 nodig. Geef alle uitvoermappen buiten de werkboom op. Gebruik een nieuwe map per proef.

```sh
export RAYON_NUM_THREADS=5
export BIN="$CARGO_TARGET_DIR/release/renderer-heaven"
python3 zaal/pak-heaven.py "$BRON" "$PAK" --renderer "$BIN"
"$BIN" stil "$PAK" A "$UIT/stil"
for proef in kleurgolf opbouw rit knip persoon coalitie titel vervagen
do
    "$BIN" reeks "$PAK" "$proef" "$UIT/$proef"
    python3 crates/renderer/proef/reeks.py "$UIT/$proef"
done
for methode in eigen dlss dlss-reset volledig
do
    ZAAL_RECONSTRUCTIE="$methode" "$BIN" reeks "$PAK" kleurgolf "$UIT/$methode"
    python3 crates/renderer/proef/reeks.py "$UIT/$methode"
done
for ronde in 1 2 3
do
    for proef in rit kleurgolf persoon
    do
        python3 crates/renderer/proef/meting.py "$BIN" "$PAK" "$proef" "$UIT/$proef-$ronde"
    done
done
```

Speel daarna een korte uitzending: een echte server op een vrije poort met een eigen, tijdelijke map, de Ether en het
Voorbeeld zonder venster, en Take, Fade, Cut, Kleurgolf en Opbouw (`tk`) of de Kaart en de studio (`ps`). In de uitvoermap
komen beelden van beide Monitors en `rapport.json` met de tijd per beeld en het verbruik in rust. Bouw de server en de
Renderer uit dezelfde commit, anders weigert de server hem.

```sh
python3 crates/renderer/proef/uitzending.py "$SERVER" "$CARGO_TARGET_DIR/release/uitslagavond-renderer" \
    "$UIT/uitzending" tk --zaal "$PAK"
```

Met `UITSLAGAVOND_TIJDEN=<bestand>` schrijft elke uitgang van elk beeld een regel: milliseconden sinds de start, de tijd
tot het beeld naar de videokaart was, de rekentijd van de videokaart, en wat er te tekenen was.

De bron bevat de vlakke Zaalexport (`zaal.glb`), het profiel (`zaal.json`) en `licht.json`. Voor de Tweede Kamer
zonder eigen profiel is `--profiel zaal/tweede-kamer.json` meegegeven. De omzetter controleert de namen van alle
Stoelen en bepaalt voor elke Stoel met een wapen het scherpstelpunt uit de vorm. Pak bestaande exporten opnieuw in.
Gebruik voor de Eerste Kamer het eigen profiel, met 75 Stoelen. Neem daarvoor de reeksen `A`, `kleurgolf`,
`opbouw`, `rit`, `knip`, `persoon` en `coalitie` op. In deze Zaal staat 38 in het middenpad.
De engine comprimeert de vormen en texturen. Er is geen vooraf berekende belichting. Bouw en meet op een gedeelde
machine volgens de lokale afspraken, met exclusieve toegang tot de GPU tijdens het tekenen.

## Wat de proef meet

De beeldklok loopt op 50 Hz. Het schrijven van de losse PNG's mag langer duren. De gebeurtenis begint op beeld 25.
Na afloop volgt minstens één seconde rust. De PNG's zijn de bron van de metingen. De video en het contactblad
zijn voor het kijken. De tijdproef schrijft geen beeldbestanden en gebruikt steeds `Base::Trace`.

* `tijden.json` bevat de wandtijd per beeld vanaf de klokstap tot en met het wachten op de GPU. De rit volgt
  baan Q heen en terug. De Kleurgolf wisselt elke seconde alle 150 Stoelen. Voor de Persoonskaart blijft de
  close-up staan met lens en Sleutellicht. Elke meting start een nieuw proces en tekent 1500 beelden.
* `meting.json` bevat de belasting en het vrije geheugen voor en na, de hoogste RSS via wait4 en de
  geheugenmonsters van het proces via nvidia-smi pmon. De Vulkan-waarde per beeld telt alleen lokale heaps.
  De p50 en p99 zijn de 750e en 1485e tijd op volgorde. Na acht verborgen traces volgt één Clear als
  vervanger voor de Kaart. Het eerste zichtbare Zaalbeeld telt mee. Start omvat de GPU, het pakket en
  het opwarmen, tot en met Clear. Pakket is het deel vanaf het lezen van het profiel tot het inrichten van de Zaal.
* `beeld.json` beschrijft de laatste 25 opeenvolgende beeldparen. Per paar meten we de gemiddelde absolute
  afwijking per sRGB-kanaal en het percentage pixels met meer dan 8 verschil op ten minste één kanaal.
* `kleuren.json` bevat per Stoel de twee geprojecteerde meetvlakken naast het wapen (samen 40 pixels per beeld,
  vastgelegd ten opzichte van het meetpunt), doel, gemeten kleur en restkleur per beeld. We nemen de mediaan
  per kanaal voor de Golf (beelden 10 tot en met 24) en na de Golf (laatste 20). Vanaf het eerste beeld waarop
  de Stoel klaar hoort te zijn tellen we hoe lang de afwijking in de richting van de oude kleur boven 5% van
  de totale kleursprong blijft. Dit meet het midden van de rugleuning. Naden en randen vragen afzonderlijke
  inspectie. De 5% is een meetdefinitie, geen norm voor goedkeuring.

## Herstelronde

We hebben de twee echte Zalen opnieuw ingepakt. De kleuren, de camera en de animaties gebruiken dezelfde
Stand en dezelfde stappen van 20 ms. Dit zijn gerichte beeldproeven met de eigen ruisonderdrukking van de
engine. De tijdgrenzen zijn in deze ronde niet opnieuw getoetst.

### Tweede Kamer

Per rij vergelijken we dezelfde uitsnede vóór en na het herstel. Helderheid is het gemiddelde van de drie
sRGB-kanalen op de schaal 0 tot 255. Een telling of een percentiel beschrijft alleen de genoemde uitsnede.

| Beeld | Meting | Eerst | Nu |
| --- | --- | ---: | ---: |
| Rit 197 naar 198 | Gemiddeld absoluut verschil over het hele beeld | 19,41 | 4,10 |
| Rit 198 naar 260 | Helderheid midden van de Stoelen | 119 naar 81 | 121 naar 116 |
| Rit 430 t/m 580 | Pixels boven 185 links in 16 opnamen om de tien beelden | 19.881 | 0 |
| Persoonskaart 100 | Horizontale contraststappen boven 15 rond het wapen | 37 | 1.621 |
| Knip 50 t/m 75 | Pixels boven 180 onder het balkon per beeld | 22,46 | 0 |
| Knip 25 naar 40 | Helderheid hele beeld | 84,94 naar 77,02 | 85,37 naar 77,35 |
| Kleurgolf 125 | Deel van het beeld onder 16 | 49,93% | 41,38% |
| Opbouw 100 | Van de laatste 90 Stoelen onder 16 naast het wapen | 90 | 8 |
| Persoonskaart 24 | Helderheid hout | 181 | 138 |
| Persoonskaart 100 | Mediane helderheid opdruk | 212 | 106 |
| Knip 70 | Pixels boven 100 op de wapenlaag | 451 | 648 |
| Kleurgolf 125 | 99,9e percentiel van het zwakste kanaal rond witte wapens | 128 | 206 |
| Opbouw 100 | Onderste kwartiel van de helderheid onder de Stoelen | 27 | 8 |
| Kleurgolf 125 | Rode pixels onder de bies, rood boven 45 en meer dan tweemaal groen | 16 | 2 |
| Kleurgolf 125 | 98e percentiel op de zuil | 72 | 32 |
| Knip 75 | Helderheid in de lichtplek op de wand | 51 | 30 |
| Coalitie 125 | 97e percentiel boven en onder in 76 | 204 en 131 | 215 en 214 |

* De Schil blijft licht weerkaatsen wanneer de camera erbuiten komt. Het studioverloop vangt de passage
  door het plafond op. De witte vlek verdween al bij herstel van de lichtweg. Messing is als oorzaak
  niet aangetoond. De zuil liep door het plafond. De omzetter snijdt driehoeken nu op de grens.
* Met bijna uitgeschakelde spots onder de tribune mat dezelfde plek op de wand 12. Met de afzonderlijke
  spots blijft de wand verlicht en verdelen de lichtplekken zich gelijkmatiger. De wand blijft korrelig.
* Het profiel blijft de lampen dimmen. De lege Stoelen houden hun wachtkleur. Het Opbouwlicht versterkt
  de kleur van het tapijt en laat de schaduw staan. Die gloed is daardoor zwakker in de donkerste hoeken.
  Op de bies zijn nog enkele gekleurde punten te zien.
* De werkelijke positie van het wapen bepaalt de scherpstelling. Het wapen mengt met het leer volgens
  de dekking van de textuur en wordt dichtbij een donkere afdruk. De afzonderlijke tellingen bevatten
  ook de invloed van de nieuwe lichtsterkte en scherpte.

### Eerste Kamer

De proef omvat de 75 Stoelen, de groene banken, de galerij en de meerderheid van 38. De lijn liet eerst
252 van 252 pixels tussen de cijfers boven 185 uitkomen, nu zijn het er nul. Beide cijfers blijven vrij
van de tafel. Bij de rit schakelde een Stoel achter de camera het studioverloop uit. In de bovenste
160 rijen tussen kolom 480 en 1440 ging de helderheid bij beeld 296 naar 297 van 104,36 naar 27,60.
Na het herstel gaat ze van 29,25 naar 27,60.

### Open punten

* De eerste beelden na de knip missen detail in beide Zalen. De camera loopt 40 ms achter, hooguit
  twee beelden bij 50 Hz. Zelfs beeld 27 heeft in de Tweede Kamer nog een helderheid van 81,06.
  De engine voert bij de knip zelf een extra trace uit en begint daarna opnieuw met de geschiedenis van
  het zichtbare beeld. Voorbereiden vraagt een afzonderlijke geschiedenis per camera die zonder presentatie
  kan worden bijgewerkt en bij de knip direct kan worden gekozen. Ook moet de nieuwe camera op tijd bekend zijn.
* In de Eerste Kamer hangen lampen ver onder het plafond. Ze verdwijnen bij het passeren van de Schil
  midden in beeld. Het gemiddelde absolute verschil tussen beelden 317 en 318 is 9,64.
  Geleidelijk gebruik van `Frame.fades` bracht dit op 5,38 en gaf zichtbare stippen op het glas. Die proef is
  afgewezen. Hier is een vloeiende overgang nodig die het camerabeeld met en zonder de lamp mengt,
  terwijl de lichtberekening in beide gevallen gelijk blijft.
* Het herstel van de verlichting en de wapens verandert de meetwaarden op de rugleuningen. Onderstaande
  vergelijking gebruikt dezelfde meetvlakken en drempel van 5%. De bijdrage van elke wijziging afzonderlijk
  aan de toename van de restkleur is onbekend. Herhaal deze proef na de wijziging van de beeldgeschiedenis
  in de engine. Controleer dan ook de kalibratie van de Partijkleuren.

| Kleurgolf | Gemiddelde absolute kanaalfout | P95 | Max | Stoelen met restkleur | Maximaal aantal beelden | Verschil in rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Tweede Kamer vóór herstel | 3,08 | 8 | 11 | 14 van 150 | 2 | 0,346 |
| Tweede Kamer na herstel | 5,81 | 17 | 22 | 42 van 150 | 12 | 0,356 |
| Eerste Kamer | 4,81 | 13,5 | 23 | 5 van 75 | 5 | 0,329 |

De langste nasleep zit bij Stoelindex 43 in de Tweede Kamer en index 44 in de Eerste Kamer.
Bij de eerste zijn bij de wissel van rood naar oranje rode stippen langs de naad te zien.
De meetwaarde is een projectie op de kleurverandering. Ook een langzame verandering in het licht
kan daarin meetellen.

## Eerste meting op 26 december 2026, vóór de herstelronde

**Niet vrijgeven voor de volgende fase.** De kleur van de vorige verdeling blijft bij DLSS Ray Reconstruction te
lang zichtbaar. De eigen ruisonderdrukking van de engine beperkt dit, maar de naden en randen blijven onrustig.
Ook de tijden overschrijden de grenzen. Getest op een RTX 3080 met 10 GB en engineversie `9a97d4a`.

### Vier keer dezelfde Kleurgolf

Alle 150 Stoelen wisselen bij normale snelheid in één seconde. DLSS en Eigen rekenen intern op 1280 × 720
en reconstrueren naar 1920 × 1080. Volledig rekent ook intern op 1920 × 1080. De tribune is een vast vlak
van 800 × 145 pixels vanaf (560, 150) waar niets van kleur hoort te wisselen. De laatste kolom is de gemiddelde
absolute verandering per kanaal daar gedurende de 50 beeldparen van de Golf.

| Methode | Stoelen met restkleur | Langste reeks beelden | Gem. kleurfout / 255 | p95 | Max | Tribune |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| DLSS | 83 | 36 | 4,26 | 10 | 13 | 0,135 |
| DLSS met reset bij elke kleurwijziging | 0 | 0 | 3,38 | 9 | 11 | 1,023 |
| Eigen (standaard) | 14 | 2 | 3,08 | 8 | 11 | 0,175 |
| Eigen volledig | 6 | 1 | 3,10 | 8 | 11 | 0,158 |

Bij rood naar oranje tonen beelden 63, 67 en 75 nog rood in DLSS. Met identieke materialen en
`Frame.cut` bij elke wijziging verdwijnt die restkleur. Daarmee is het gebruik van eerdere beelden de oorzaak.
Elke reset tekent ook een extra proefbeeld en veroorzaakt ruim zeven keer zo veel verandering op de tribune.
Deze instelling dient alleen als controle. De engine zou de geschiedenis voor de veranderde materiaalpixels
en hun randen apart moeten kunnen verwerpen, met behoud van de geschiedenis van het licht in de rest van de Zaal.

Eigen combineert de actuele bekleding met afzonderlijk gefilterd licht. Indirect licht van de bekleding blijft
neutraal, zodat de Partijkleur de omgeving niet mee kleurt. Bij 136 Stoelen is het midden direct schoon,
bij 13 na één beeld en bij één na twee beelden. Ook bij volledige resolutie blijven langer rode stippen langs de
naden zichtbaar. De afwijking in het midden onderschat dit. De vijf medianen in sRGB bij Eigen zijn als volgt.

| Doel | Gemeten R | G | B |
| --- | ---: | ---: | ---: |
| #d4202c | 207 | 32 | 43 |
| #00ae41 | 0 | 176 | 65,5 |
| #0a2cca | 12,75 | 46,125 | 201 |
| #ff7a00 | 250 | 128 | 2 |
| #95c11f | 148 | 184 | 33 |

### Reeksen en rust

Van alle 2813 PNG's zijn maat, volgorde en aantal gecontroleerd. De elf video's hebben volgens ffprobe
dezelfde aantallen op 50 Hz. De visuele controle betrof geselecteerde beelden en uitsneden per reeks.
De laatste twee kolommen beschrijven de uitschieters in de laatste halve seconde.

| Reeks | Beelden | Gem. verschil / 255 | Pixels boven 8 (%) | Max |
| --- | ---: | ---: | ---: | ---: |
| Kleurgolf | 126 | 0,346 | 0,17510 | 163 |
| Opbouw | 1053 | 0,345 | 0,17399 | 147 |
| Camerarit Q | 676 | 0,353 | 0,09694 | 172 |
| Knip van A naar D | 76 | 0,653 | 0,39445 | 233 |
| Persoonskaart | 101 | 0,527 | 0,19060 | 56 |
| Coalitie | 126 | 0,341 | 0,11184 | 163 |
| Titelkaart | 126 | 0,327 | 0,06132 | 182 |
| Vervagen | 151 | 0,346 | 0,17316 | 155 |
| DLSS | 126 | 0,282 | 0,00120 | 84 |
| DLSS met reset | 126 | 0,284 | 0,00451 | 75 |
| Eigen volledig | 126 | 0,329 | 0,09323 | 158 |

Bij de knip zie ik geen vorig shot door het nieuwe heen. Het eerste beeld is korrelig, vooral rond het plafond.
Ook in rust veranderen kleine heldere puntjes. In de rit komt bij de overgang naar het overzicht het verloop
over de tribune. Er is geen duidelijke lichtlekkage in de bekeken uitsneden. De uiterste vakken zijn donker.
De Persoonskaart verlegt de scherpte naar de linker Stoel. Het hout is bij aanvang erg licht. De Opbouw volgt
de vijf groepen met een gloed op de vloer. De lijn bij 76 loopt na correctie van de hoogtecontrole door over
alle vijf stootborden. Bij het inlezen van de echte geometrie lag het eerste stootbord ruim 10 cm voorbij
de positie uit het profiel.

### Tijd en geheugen

Alle tijden in ms. GPU is het hoogste monster van het proces in MiB, RAM de hoogste RSS in MiB.
Druk en vrij geven telkens de waarde voor en na, in procenten en MiB. Elke rij telt 1500 beelden.
Het laatste cijfer van de naam is de poging. Bij 10% belasting of meer vervalt de poging.

#### Eerste serie

De kaart was vrij volgens de controles. Op de gedeelde machine liepen tegelijk ook compilaties en de verwerking
van PNG's op de CPU. Van de 13.500 beelden duurden er 77 langer dan 20 ms.

| Proef | p50 | p99 | Max | >20 | Eerste | GPU | RAM | Pakket | Start | Druk | Vrij |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| kleurgolf-1-1 | 6,86 | 8,43 | 16,60 | 0 | 5,67 | 512 | 1598 | 18,7 | 461,8 | 0/0 | 8838/8826 |
| kleurgolf-2-1 | 7,86 | 25,81 | 60,45 | 70 | 6,29 | 512 | 1592 | 19,4 | 429,7 | 0/0 | 8838/8838 |
| kleurgolf-3-1 | 6,99 | 10,19 | 16,98 | 0 | 6,21 | 512 | 1592 | 21,6 | 421,9 | 0/0 | 8834/8836 |
| persoon-1-1 | 6,52 | 9,57 | 16,68 | 0 | 9,39 | 552 | 1653 | 18,6 | 443,7 | 0/0 | 8826/8826 |
| persoon-2-1 | 6,52 | 9,25 | 51,60 | 1 | 11,71 | 552 | 1676 | 20,3 | 468,7 | 0/0 | 8838/8838 |
| persoon-3-1 | 6,57 | 10,52 | 17,63 | 0 | 7,32 | 552 | 1662 | 24,3 | 479,3 | 0/0 | 8836/8836 |
| rit-1-1 | 6,63 | 14,70 | 42,96 | 3 | 7,51 | 528 | 1592 | 51,9 | 950,3 | 0/0 | 8826/8825 |
| rit-2-1 | 6,39 | 11,03 | 17,55 | 0 | 11,37 | 528 | 1654 | 21,0 | 500,3 | 0/0 | 8830/8836 |
| rit-3-1 | 6,48 | 13,49 | 26,00 | 3 | 8,26 | 528 | 1615 | 17,8 | 668,9 | 0/0 | 8836/8836 |

#### Herhaling na het maken van de video's

Zelfde instellingen en beeldinhoud, nu zonder gelijktijdige beeldverwerking voor deze proef. Ook nu duurden
drie beelden langer dan 20 ms. De belasting voor en na bewijst niet dat de machine tijdens elke meting vrij was.
De precieze oorzaak van de uitschieters is onbekend.

| Proef | p50 | p99 | Max | >20 | Eerste | GPU | RAM | Pakket | Start | Druk | Vrij |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| kleurgolf-1-1 | 7,00 | 8,52 | 16,73 | 0 | 6,35 | 512 | 1592 | 17,6 | 409,4 | 0/0 | 8838/8838 |
| kleurgolf-2-1 | 7,07 | 9,59 | 17,60 | 0 | 6,13 | 512 | 1624 | 18,0 | 463,8 | 0/0 | 8838/8838 |
| kleurgolf-3-1 | 7,16 | 18,04 | 25,16 | 2 | 6,10 | 512 | 1594 | 18,3 | 417,4 | 0/0 | 8838/8838 |
| persoon-1-1 | 6,63 | 9,66 | 16,87 | 0 | 14,15 | 552 | 1655 | 17,7 | 457,8 | 0/0 | 8838/8838 |
| persoon-2-1 | 6,54 | 9,41 | 17,46 | 0 | 9,44 | 552 | 1652 | 18,7 | 468,5 | 0/0 | 8838/8836 |
| persoon-3-1 | 6,72 | 16,91 | 23,60 | 1 | 8,02 | 552 | 1601 | 75,3 | 1083,7 | 0/0 | 8838/8830 |
| rit-1-1 | 6,21 | 8,95 | 15,88 | 0 | 7,48 | 528 | 1671 | 18,1 | 453,7 | 0/0 | 8838/8838 |
| rit-2-1 | 6,40 | 13,12 | 19,82 | 0 | 6,85 | 528 | 1614 | 18,2 | 458,4 | 0/0 | 8838/8838 |
| rit-3-1 | 6,25 | 8,51 | 18,45 | 0 | 8,51 | 528 | 1620 | 21,2 | 434,7 | 0/0 | 8838/8838 |

#### Besluit

| Grens | Uitkomst over beide series |
| --- | --- |
| p99 per meting onder 14 ms | Niet gehaald, maximaal 25,81 ms en bij herhaling 18,04 ms |
| Geen beeld boven 20 ms | Niet gehaald, 77 en 3 |
| Eerste zichtbare trace na opwarmen onder 20 ms | Gehaald, maximaal 14,15 ms bij dezelfde camera als tijdens opwarmen |
| Proces onder 800 MB op de GPU | Gehaald, maximaal 552 MiB in de monsters, circa 579 MB |
| Laden onder 0,5 s | Pakket tot 75,3 ms. Niet gehaald voor de hele start, tot 1083,7 ms met gevulde shadercache |

Een nieuw gecompileerde shader maakte de eerste start bij de opname van de Coalitie nog veel langer (20,19 s).
Een start zonder cache hoort dus ruim voor de uitzending. Ook de knip vraagt aandacht. Beeld 25 van de opname
duurde 20,79 ms. Bij de PNG-opnamen waren er ook uitschieters bij de Coalitie (30), Opbouw (41), rit (4),
Kleurgolf (1) en Vervagen (1). Die opnamen hebben andere tussenpozen door teruglezen en opslaan. Ze vallen buiten
de 27.000 beelden van de twee tijdproeven.
