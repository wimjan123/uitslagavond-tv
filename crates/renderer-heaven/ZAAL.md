# Beeldproef van de Zaal

De proef tekent de 3D-laag van de Tweede Kamer op 1920 × 1080. De uitslagen en de Persoonskaart zijn proefgegevens.
De 2D-laag, foto, HDMI en het venster komen later. Het pakket van de Eerste Kamer ontbrak. De tests gebruiken daar
het proefprofiel met 75 Stoelen, ook voor de volgorde over de U-boog. Het echte beeld daarvan is nog onbekend.

## Van Stand naar beeld

* Open één `app::Uitgang` per uitvoer met `Uitgang::open(map, maat, methode)`. Dit levert ook de vaste `Zaal`.
  De 191 lichtbronnen worden 138 lampen. Brede vlakken met een begrensde bundel bestaan uit meerdere spots.
  Naburige gelijkgerichte spots met gelijke kleur delen een lamp. De bundeling en breedte zijn benaderingen.
* Geef elke uitgang één `Beeldklok`. Roep voor elk beeld eenmaal `stap` aan, bij een opname met 20 ms.
  Geef elke nieuwe Stand aan `zaal::Volging::volg(profiel, stand, rol, &klok)`.
  Voor de server doet `volging::Ontvangst::ontvang(volger, profiel, rol, &klok)` dit. De camerabuffer volgt
  afzonderlijk de tikken van de server. `Ontvangst::punt(rol, nu)` geeft de camera met wereld en snede.
* `Volging::beeld(zaal, punt, maat, &klok)` levert het Frame, de bekleding per Stoel en het vloerlicht.
  `Volging::opbouw()` levert begin, stappen en eventueel het moment van overslaan voor `layout2d::Moment`.
* Roep tijdens het starten `Uitgang::warm` aan met een Zaalbeeld, ook bij een opening op de Kaart. Dit tekent acht
  verborgen beelden. `teken(beeld, rust)` gebruikt alleen bij rust een geslaagde trace op dezelfde maat. Geef
  alleen rust door als ook de camera, alle materialen en het licht zijn uitgewerkt. Een knip of `formaat` dwingt
  een trace af. `ander_beeld` laat de laatste trace ongemoeid.

## Zelf draaien

Gebruik de SDK van de engine met Slang en voor DLSS ook de gedeelde bibliotheken op het zoekpad. De crate heeft een
eigen werkruimte. Bouw met `cargo build --manifest-path crates/renderer-heaven/Cargo.toml --release --locked`.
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
    python3 crates/renderer-heaven/proef/reeks.py "$UIT/$proef"
done
for methode in dlss dlss-reset volledig
do
    ZAAL_RECONSTRUCTIE="$methode" "$BIN" reeks "$PAK" kleurgolf "$UIT/$methode"
    python3 crates/renderer-heaven/proef/reeks.py "$UIT/$methode"
done
for ronde in 1 2 3
do
    for proef in rit kleurgolf persoon
    do
        python3 crates/renderer-heaven/proef/meting.py "$BIN" "$PAK" "$proef" "$UIT/$proef-$ronde"
    done
done
```

De bron bevat de vlakke Zaalexport (`zaal.glb`), het profiel (`zaal.json`) en `licht.json`. Voor de hier geteste
export zonder eigen profiel is `--profiel zaal/tweede-kamer.json` meegegeven. De omzetter controleert de 150 namen.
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

## Uitkomst op 26 december 2026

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
