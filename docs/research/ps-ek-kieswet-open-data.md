# Kieswet, stemwaarden, kiescolleges en open data voor PS en EK 2027

Onderzoek voor ticket [Kieswet, stemwaarden, kiescolleges en open data voor PS en EK 2027](https://github.com/wimjan123/uitslagavond-tv/issues/31) op de kaart [Provinciale Statenverkiezingen 2027 (Eerste Kamer en 12 provincies)](https://github.com/wimjan123/uitslagavond-tv/issues/30).

- Stand van de bronnen: 7 december 2026.
- Wetteksten: geconsolideerde XML uit het Basiswettenbestand (Kieswet BWBR0004627, versie 1 oktober 2026; Provinciewet BWBR0005645, versie 1 juli 2026; Wet openbare lichamen BES BWBR0028142, versie 15 september 2026; Wet kiescollege niet-ingezetenen BWBR0047384, versie 1 januari 2023), opgehaald via `repository.officiele-overheidspublicaties.nl`. Wetten.overheid.nl zelf zat achter een browsercontrole; artikelnummers hieronder zijn dezelfde.
- Elke claim heeft een bronverwijzing tussen haken, zoals [B3]. De bronnenlijst staat onderaan.
- Wat **berekend** is (door mij, met de wettelijke formule op officiële cijfers) staat er expliciet bij. Wat **niet** gevonden of niet zeker is, staat in "Open punten".

## Kern

1. **Data 2027**: PS-, waterschaps-, eilandsraad- en kiescollegeverkiezingen op woensdag 17 maart 2027; Eerste Kamerverkiezing op maandag 24 mei 2027 [B10][B11][B12].
2. **Zetels PS 2027**: de peildatum is 1 januari 2026. Met de CBS-cijfers van die datum krijgt elke provincie hetzelfde aantal zetels als in 2023: samen **572 Statenleden** (berekend) [B1][B15].
3. **Stemwaarde provincie** = inwonertal per 1 januari 2027 / (100 × aantal Statenleden), afgerond (half naar boven) [B2 art. U 2]. De definitieve stemwaarden 2027 bestaan dus pas als het CBS de cijfers per 1 januari 2027 publiceert; de Kiesraad maakt ze vóór 24 mei 2027 bekend in de Staatscourant [B2 art. U 2 lid 4][B12].
4. **Caribisch Nederland**: zelfde formule met het aantal kiescollegeleden. Nieuw in 2027: de kiescolleges (gelijk aan de eilandsraden) groeien naar **11 (Bonaire), 7 (Sint Eustatius) en 7 (Saba)**, in werking per 1 januari 2027 [B2 art. Ya 31e][B4 art. 94a][B6][B7].
5. **Kiescollege niet-ingezetenen**: stemwaarde = geregistreerde kiezers / (100 × leden) × (inwoners Nederland / kiesgerechtigden PS en Caribische kiescolleges) [B2 art. Ua 4]. In 2023: 25 leden, stemwaarde 20 [B13].
6. **Zetelverdeling PS**: kiesdeler, volle zetels, restzetels via grootste gemiddelden (PS heeft altijd 19 of meer zetels), geen kiesdrempel, meerderheidsregel P 9 [B2 art. P 5 t/m P 10].
7. **Zetelverdeling EK**: stemmen × stemwaarde, kiesdeler = totaal / 75, restzetels via grootste gemiddelden, **geen kiesdrempel** (ook lijsten zonder volle zetel dingen mee), voorkeurdrempel = kiesdeler [B2 art. U 3, U 7 t/m U 10, U 15][B16].
8. **Lijstencombinaties bestaan niet meer**: voor de EK geschrapt per 2011, voor alle verkiezingen per 1 december 2017 [B8][B9]. Wel blijven "stel gelijkluidende lijsten" en "lijstengroep" bestaan [B2 art. R 10, U 4, U 5].
9. **Regionale partijen**: zitten in de EK via **OPNL** (tot 2020/2023 OSF), met één zetel in 2011, 2015, 2019 en 2023 [B25][B26][B27][B16]. In 2023 kreeg OPNL 17 Statenstemmen, precies zoveel als de PS-zetels van regionale partijen in die provincies [B19][B20] (berekend).
10. **Open data**: officiële EML- en CSV-uitslagen PS 2023 en EK 2023 (en EK 2011, 2015, 2019) staan als CC0 op data.overheid.nl. Op de uitslagavond zelf schrijft de wet **geen** open telbestand voor; gemeenten publiceren proces-verbaal en EML pas na hun zitting op donderdag 18 maart 2027 [B19][B20][B2 art. Na 1, Na 33][B11].

## 1. Kalender 2027

| Datum | Wat | Bron |
| --- | --- | --- |
| ma 21 december 2026 | Laatste dag registratie partijnaam (PS) | [B12] |
| ma 1 februari 2027 | Kandidaatstelling PS | [B11][B12] |
| vr 5 februari 2027, 17.00 uur | Openbare zitting centraal stembureau (CSB) per provincie: geldigheid en nummering kandidatenlijsten | [B11] |
| wo 17 maart 2027 | Stemming PS, waterschappen, eilandsraden, kiescolleges Caribisch Nederland en kiescollege niet-ingezetenen | [B10][B12] |
| do 18 maart 2027 | Openbare zitting gemeentelijk stembureau (GSB) voor PS; daarna publiceert de burgemeester proces-verbaal en digitaal uitslagbestand | [B11][B2 art. Na 1, Na 33] |
| ma 22 maart 2027, 10.00 uur | Hoofdstembureaus (provincies met meer kieskringen) | [B11] |
| niet eerder dan do 25 maart 2027 | CSB stelt de PS-uitslag vast (proces-verbaal P 22); Kiesraad adviseert donderdagmiddag na 12.00 uur | [B11][B2 art. P 20] |
| wo 31 maart 2027 | Oude Staten treden af; eerste vergadering nieuwe Staten | [B11][B2 art. C 4] |
| di 20 april 2027 | Kandidaatstelling Eerste Kamer (34 dagen voor de stemming) | [B14][B2 art. T 1] |
| ma 24 mei 2027, 15.00 uur | Stemming Eerste Kamer in de Staten en kiescolleges | [B12][B14][B2 art. T 1 lid 2] |

Voor de EK is de Kiesraad zelf het centraal stembureau en berekent en publiceert hij de stemwaarden [B12]. In 2023 lag de officiële EK-uitslag twee dagen na de stemming vast (stemming 30 mei, uitslag 1 juni) [B13][B16].

## 2. Zetelaantallen Provinciale Staten 2027

### Wettelijke staffel

Artikel 8 lid 1 Provinciewet [B1]:

| Inwoners | Zetels |
| --- | --- |
| tot en met 400.000 | 39 |
| 400.001 tot en met 500.000 | 41 |
| 500.001 tot en met 750.000 | 43 |
| 750.001 tot en met 1.000.000 | 45 |
| 1.000.001 tot en met 1.250.000 | 47 |
| 1.250.001 tot en met 1.500.000 | 49 |
| 1.500.001 tot en met 1.750.000 | 51 |
| 1.750.001 tot en met 2.000.000 | 53 |
| meer dan 2.000.000 | 55 |

- Inwonertal = CBS-bevolkingscijfers per 1 januari; peildatum is **1 januari van het jaar vóór de verkiezing**, voor 2027 dus **1 januari 2026** [B1 art. 1].
- Uitzondering: op verzoek van Provinciale Staten kan het CBS het inwonertal vaststellen per de eerste dag van de vierde maand vóór de maand van kandidaatstelling (voor kandidaatstelling in februari 2027 is dat 1 oktober 2026), als aannemelijk is dat een grens is overschreden [B1 art. 1 lid 2].
- Een wijziging van het aantal zetels gaat pas in bij de eerstvolgende periodieke verkiezing [B1 art. 8 lid 2].

### Zetels 2027 (berekend)

CBS-cijfers per 1 januari 2026 uit StatLine-tabel 03759ned [B15], getoetst aan de staffel:

| Provincie | CBS-code | Inwoners 1-1-2026 | Zetels 2027 | Zetels 2023 [B13] |
| --- | --- | ---: | ---: | ---: |
| Groningen | PV20 | 601.286 | 43 | 43 |
| Fryslân | PV21 | 665.208 | 43 | 43 |
| Drenthe | PV22 | 508.109 | 43 | 43 |
| Overijssel | PV23 | 1.202.375 | 47 | 47 |
| Flevoland | PV24 | 462.816 | 41 | 41 |
| Gelderland | PV25 | 2.173.349 | 55 | 55 |
| Utrecht | PV26 | 1.415.104 | 49 | 49 |
| Noord-Holland | PV27 | 3.009.386 | 55 | 55 |
| Zuid-Holland | PV28 | 3.882.708 | 55 | 55 |
| Zeeland | PV29 | 394.538 | 39 | 39 |
| Noord-Brabant | PV30 | 2.676.955 | 55 | 55 |
| Limburg | PV31 | 1.138.374 | 47 | 47 |
| **Totaal** | | | **572** | **572** |

- Dichtst bij een grens: **Zeeland** zit 5.463 inwoners onder 400.001 (41 zetels) en **Drenthe** 8.109 boven 500.000. De uitzondering van artikel 1 lid 2 werkt alleen bij overschrijding; volgens de voorlopige CBS-maandcijfers had Zeeland op 1 oktober 2026 396.313 inwoners, dus nog onder de grens [B15, tabel 37230ned].
- Ik heb geen provinciaal besluit of Kiesraadpublicatie gevonden die de 572 voor 2027 bevestigt; het getal volgt rechtstreeks uit wet plus CBS-cijfers.
- Let op: de Kiesraadpagina "Organiseren verkiezing" noemt "570 leden van Provinciale Staten" en "25 leden van kiescolleges" [B18]. 570 was het aantal in 2019; voor 2023 meldt de Kiesraad zelf 572 [B13][B16]. De 25 Caribische kiescollegeleden klopt pas voor 2027 (11+7+7).

## 3. Stemwaarden en kiescolleges

### Formules

| Kiezer | Formule | Bron |
| --- | --- | --- |
| Statenlid | inwonertal provincie / (100 × aantal Statenleden) | [B2 art. U 2 lid 1] |
| Kiescollegelid Bonaire, Sint Eustatius, Saba | inwonertal openbaar lichaam / (100 × aantal kiescollegeleden) | [B2 art. Ya 31e] |
| Lid kiescollege niet-ingezetenen (KCNI) | (geregistreerde kiezers KCNI / (100 × leden KCNI)) × (inwoners Nederland / kiesgerechtigden PS en Caribische kiescolleges) | [B2 art. Ua 4 lid 1] |

- **Afronden**: telkens op een geheel getal, een breuk van 1/2 of meer naar boven, anders naar beneden [B2 art. U 2 lid 1, Ua 4 lid 1].
- **Inwonertal**: CBS-cijfers per **1 januari van het jaar van de EK-verkiezing**, dus 1 januari 2027. Let op het verschil met de PS-zetels (1 januari 2026) [B2 art. U 2 lid 2, Ua 4 lid 3][B1 art. 1].
- **KCNI-noemer**: het aantal kiesgerechtigden "bij de voorgaande verkiezing van provinciale staten en voornoemde kiescolleges" [B2 art. Ua 4 lid 4]. **KCNI-teller**: geregistreerde kiezers 34 dagen voor de dag van stemming [B2 art. Ua 4 lid 2].
- **Grootte kiescollege Caribisch Nederland** = grootte eilandsraad [B4 art. 94a]. Huidige wet: 9/5/5 [B4 art. 9]. De Wet verhoging aantal eilandsraadsleden en eilandgedeputeerden (Kamerstuk 36 867) maakt dit **11/7/7**; aangenomen door de Eerste Kamer op 7 juli 2026, Stb. 2026, 221, en in werking per **1 januari 2027** (Stb. 2026, 260). Een wijziging gaat in bij de eerstvolgende periodieke eilandsraadverkiezing, dat is 17 maart 2027 [B6][B7][B5].
- **Grootte KCNI**: staffel naar geregistreerde kiesgerechtigden, 9 leden (tot 3.000) tot 55 leden (meer dan 2.000.000); peildatum vijf weken voor de stemming van het kiescollege, voor 2027 is dat 10 februari 2027 (berekend) [B3 art. 5]. In 2023: 37.455 geregistreerden, 25 leden (staffel 35.001 tot en met 40.000) [B13][B3 art. 5].
- **Publicatie**: het CSB (de Kiesraad) stelt de stemwaarden vast en publiceert ze vóór de stemming in de Staatscourant [B2 art. U 2 lid 4, Ua 4 lid 6]. In 2023 kwam het nieuwsbericht op 4 mei 2023, bijna vier weken voor de EK-stemming van 30 mei [B13]. Voor 2027 verwacht ik dus eind april of begin mei 2027 (verwachting, niet bevestigd).

### Stemwaarden 2023 (officieel) en controle

Officiële tabel van de Kiesraad [B13]; ik heb elke waarde opnieuw uitgerekend met de formule en alle 15 provinciale en Caribische waarden kloppen exact (berekend).

| Kieskring | Inwoners 1-1-2023 | Leden | Stemwaarde |
| --- | ---: | ---: | ---: |
| Groningen | 596.163 | 43 | 139 |
| Fryslân | 659.612 | 43 | 153 |
| Drenthe | 502.120 | 43 | 117 |
| Overijssel | 1.184.551 | 47 | 252 |
| Flevoland | 444.850 | 41 | 109 |
| Gelderland | 2.133.751 | 55 | 388 |
| Utrecht | 1.387.657 | 49 | 283 |
| Noord-Holland | 2.956.223 | 55 | 537 |
| Zuid-Holland | 3.804.737 | 55 | 692 |
| Zeeland | 391.142 | 39 | 100 |
| Noord-Brabant | 2.626.368 | 55 | 478 |
| Limburg | 1.128.334 | 47 | 240 |
| Bonaire | 24.090 | 9 | 27 |
| Sint Eustatius | 3.293 | 5 | 7 |
| Saba | 2.035 | 5 | 4 |
| Kiescollege niet-ingezetenen | 37.455 geregistreerd | 25 | 20 |

- Som van leden × stemwaarde = **178.970**, precies het totaal van de officiële EK-uitslag 2023 (100% opkomst, geen blanco) [B16] (berekend).
- KCNI-controle: met de kiesgerechtigden uit dezelfde Kiesraadtabel (13.283.255) en 17.811.291 inwoners [B15] kom ik op 20,09, dus 20 (berekend). Welke set kiesgerechtigden de Kiesraad precies gebruikte ("voorgaande verkiezing") heb ik niet kunnen nagaan; de uitkomst is in elk geval 20.
- De Kiesraadtabel gebruikt de CBS-cijfers zoals ze in 2023 gepubliceerd waren; StatLine toont nu licht gewijzigde cijfers (bijvoorbeeld Noord-Holland 2.952.622 in plaats van 2.956.223) [B13][B15]. Voor de stemwaarde telt het cijfer dat het CBS vóór de verkiezing openbaar maakte.
- De Kiesraad wijst erop dat de KCNI-stemwaarde anders wordt berekend dan de andere stemwaarden en adviseert alle stemwaarden op dezelfde basis te berekenen [B21]. De Wet stroomlijning verkiezingsproces (met wijzigingen rond het KCNI) treedt naar verwachting **niet** in werking vóór maart 2027 [B12].

### Indicatie 2027 (berekend, niet officieel)

Met CBS-cijfers per 1 januari 2026 [B15] als benadering van 1 januari 2027, de zetels uit paragraaf 2 en de Caribische kiescolleges van 11/7/7:

| Kieskring | Inwoners 1-1-2026 | Leden | Stemwaarde (indicatie) | Gewicht (leden × stemwaarde) |
| --- | ---: | ---: | ---: | ---: |
| Groningen | 601.286 | 43 | 140 | 6.020 |
| Fryslân | 665.208 | 43 | 155 | 6.665 |
| Drenthe | 508.109 | 43 | 118 | 5.074 |
| Overijssel | 1.202.375 | 47 | 256 | 12.032 |
| Flevoland | 462.816 | 41 | 113 | 4.633 |
| Gelderland | 2.173.349 | 55 | 395 | 21.725 |
| Utrecht | 1.415.104 | 49 | 289 | 14.161 |
| Noord-Holland | 3.009.386 | 55 | 547 | 30.085 |
| Zuid-Holland | 3.882.708 | 55 | 706 | 38.830 |
| Zeeland | 394.538 | 39 | 101 | 3.939 |
| Noord-Brabant | 2.676.955 | 55 | 487 | 26.785 |
| Limburg | 1.138.374 | 47 | 242 | 11.374 |
| Bonaire | 27.611 | 11 | 25 | 275 |
| Sint Eustatius | 3.348 | 7 | 5 | 35 |
| Saba | 2.270 | 7 | 3 | 21 |
| KCNI | onbekend | onbekend | onbekend | onbekend |

- Totaal zonder KCNI: 181.654 (berekend); in 2023 was het KCNI-gewicht 25 × 20 = 500.
- Door de grotere kiescolleges dalen de Caribische stemwaarden, terwijl hun gezamenlijke gewicht ongeveer gelijk blijft.
- Het KCNI-gewicht 2027 hangt af van het aantal geregistreerde kiezers begin 2027; dat cijfer heb ik niet gevonden.

## 4. Zetelverdeling volgens de Kieswet

### Provinciale Staten (per provincie)

1. **Gelijkluidende lijsten en lijstengroepen**: provincies met meer kieskringen (de Tweede Kamer-kieskringen, eventueel verder opgedeeld) kunnen per kieskring lijsten hebben. Identieke lijsten tellen als één lijst; lijsten met dezelfde aanduiding of dezelfde eerste kandidaat vormen een lijstengroep die als één lijst zetels krijgt [B2 art. E 1 lid 2, H 11, P 2, P 3, P 12, P 13].
2. **Kiesdeler** = som van de stemcijfers / aantal zetels [B2 art. P 5].
3. **Volle zetels**: zo vaak als de kiesdeler in het stemcijfer past [B2 art. P 6].
4. **Restzetels**: bij 19 of meer zetels (altijd zo bij PS) één voor één naar de lijst met het grootste gemiddelde na toewijzing; bij gelijke gemiddelden beslist het lot [B2 art. P 7 lid 1].
5. **Geen kiesdrempel**: de eis dat een lijst de kiesdeler moet halen om mee te dingen naar een restzetel geldt alleen voor de Tweede Kamer [B2 art. P 7 lid 2].
6. **Meerderheidsregel**: een lijst met de volstrekte meerderheid van de stemmen maar niet van de zetels krijgt er één bij, ten koste van de laatst toegewezen restzetel [B2 art. P 9].
7. **Lijstuitputting**: te weinig kandidaten, dan gaat de zetel naar andere lijsten [B2 art. P 10].
8. **Voorkeur**: gekozen met voorkeurstemmen is wie meer dan 25% van de kiesdeler haalt (binnen de zetels van de lijst) [B2 art. P 15].

**Controle op echte data (berekend)**: ik heb deze regels geprogrammeerd en losgelaten op de officiële stemcijfers (EML 510d) van PS 2023. De uitkomst is in alle 12 provincies gelijk aan de officiële zetelverdeling (EML 520) [B19]:

| Provincie | Zetels | Kiesdeler | Volle zetels | Restzetels |
| --- | ---: | ---: | ---: | ---: |
| Groningen | 43 | 6.692,09 | 36 | 7 |
| Fryslân | 43 | 7.885,58 | 33 | 10 |
| Drenthe | 43 | 6.136,79 | 37 | 6 |
| Overijssel | 47 | 12.577,11 | 37 | 10 |
| Flevoland | 41 | 3.980,49 | 33 | 8 |
| Gelderland | 55 | 18.848,00 | 45 | 10 |
| Utrecht | 49 | 13.316,20 | 40 | 9 |
| Noord-Holland | 55 | 21.572,95 | 46 | 9 |
| Zuid-Holland | 55 | 27.052,98 | 45 | 10 |
| Zeeland | 39 | 4.684,79 | 31 | 8 |
| Noord-Brabant | 55 | 19.925,53 | 47 | 8 |
| Limburg | 47 | 9.951,64 | 39 | 8 |

### Eerste Kamer (75 zetels)

1. **Kieskringen**: elke provincie, elk Caribisch openbaar lichaam en "kieskring buitenland" (KCNI) is een kieskring; Statenleden en kiescollegeleden stemmen in vergadering op de lijsten van hun kieskring [B18][B2 art. Ua 1].
2. **Lijsten per kieskring**: bij een lijst hoort voor elke provincie waarvoor hij wordt ingeleverd een ondersteuningsverklaring van minstens één Statenlid uit die provincie; elk Statenlid mag maar één lijst steunen. Ontbreekt die, dan is het een verzuim [B2 art. R 2, S 1 lid 3]. In 2023 was bijvoorbeeld de lijst van BBB ongeldig in het KCNI en de Caribische kiescolleges, en die van Volt in Fryslân, Flevoland, Limburg, Sint Eustatius en Saba [B22].
3. **Gewogen stemmen**: per kieskring worden stemmen per kandidaat en stemcijfers per lijst vermenigvuldigd met de stemwaarde [B2 art. U 3].
4. **Gelijkluidende lijsten en lijstengroepen** tussen provincies werken zoals bij PS [B2 art. R 10, U 4, U 5, U 12, U 13].
5. **Kiesdeler** = som van de gewogen stemcijfers / 75 [B2 art. U 7]. In 2023: 178.970 / 75 = 2.386 20/75 [B16].
6. **Volle zetels**, daarna **restzetels** via grootste gemiddelden, zonder drempel: alle lijsten dingen mee, ook zonder volle zetel [B2 art. U 8, U 9][B23].
7. **Geen meerderheidsregel** zoals P 9 in het U-hoofdstuk (gecontroleerd: het woord "meerderheid" komt in hoofdstuk U niet voor) [B2].
8. **Voorkeurdrempel** = de kiesdeler (in 2023: 2.387) [B2 art. U 15][B16].
9. **Lijstencombinaties**: voor de EK geschrapt door de wet van 18 november 2010 (Stb. 2010, 790, in werking 2011), voor alle verkiezingen afgeschaft door de wet van 28 juni 2017 (Stb. 2017, 302, in werking 1 december 2017) [B8][B9].

**Controle op echte data (berekend)**: uit de stemmen per provincie (EK 2023 CSV) × stemwaarde krijg ik exact de officiële gewogen stemcijfers en zetels, en dezelfde volgorde van de zeven restzetels als de Kiesraad noemt: BBB, PvdA, D66, VVD, SGP, ChristenUnie, CDA [B20][B16].

| Lijst | Gewogen stemcijfer | Zetels |
| --- | ---: | ---: |
| BBB | 36.976 | 16 |
| VVD | 22.194 | 10 |
| GROENLINKS | 17.313 | 7 |
| PvdA | 15.862 | 7 |
| CDA | 13.136 | 6 |
| D66 | 11.144 | 5 |
| PVV | 10.922 | 4 |
| Partij voor de Dieren | 8.560 | 3 |
| JA21 | 8.289 | 3 |
| SP | 7.404 | 3 |
| ChristenUnie | 6.595 | 3 |
| Forum voor Democratie | 4.866 | 2 |
| Volt | 4.826 | 2 |
| SGP | 4.436 | 2 |
| 50PLUS | 3.264 | 1 |
| OPNL | 3.183 | 1 |

## 5. Regionale partijen bij de Eerste Kamerverkiezing

### OSF en OPNL

- **Onafhankelijke Politiek Nederland (OPNL)** is een samenwerkingsverband van regionale partijen met een gezamenlijke kandidatenlijst voor de Eerste Kamer; tot 13 juni 2023 heette de fractie Onafhankelijke Senaatsfractie (OSF) [B24]. Opgericht in 1999 door provinciale onafhankelijke partijen; de aangesloten partijen houden hun eigen identiteit [B25].
- **Zetels**: OSF had 1 zetel in 2011, 2015 en 2019 (officiële EML-uitslagen) [B26][B27]; OPNL 1 zetel in 2023 [B16]. Senator sinds 2023: Auke van der Goot (FNP) [B24][B28].
- **Aangesloten partijen** volgens parlement.com (secundaire bron, Montesquieu Instituut): FNP, Groninger Belang, Lokaal Brabant, Lokaal-Limburg, Lokale Partijen Gelderland, Onafhankelijke Politiek Zuid-Holland, Onafhankelijke Politiek Noord-Holland, Partij voor Zeeland, Provinciaal Belang Fryslân, Sterk Lokaal Drenthe, Sterk Lokaal Flevoland, U26 Gemeenten [B28]. Opnl.nl noemt onder meer Lokaal-Brabant, Lokaal-Limburg, Groninger Belang, Provinciaal Belang Fryslân, Sterk Lokaal Drenthe en Sterk Lokaal Flevoland [B25].

### Wat de stemcijfers van 2023 laten zien (berekend)

De stemming is geheim, maar het aantal stemmen per lijst per kieskring is openbaar (EML 510 en CSV) [B20]. Naast de PS-zetels van partijen zonder eigen EK-lijst [B19]:

| Provincie | PS-zetels 2023 van partijen zonder eigen EK-lijst | EK-stemmen op OPNL |
| --- | --- | ---: |
| Groningen | Groninger Belang 3, Partij voor het Noorden 1 | 4 |
| Fryslân | FNP 4, Provinciaal Belang Fryslân 1 | 5 |
| Drenthe | Sterk Lokaal Drenthe 1 | 1 |
| Flevoland | Sterk Lokaal Flevoland 1 | 1 |
| Zeeland | Partij voor Zeeland 2 (en PvdA/GROENLINKS 6) | 2 |
| Noord-Brabant | Lokaal Brabant 2 (en ChristenUnie-SGP 1) | 2 |
| Limburg | Lokaal-Limburg 2 | 2 |
| Overige vijf provincies | geen | 0 |
| **Totaal** | **17 regionale zetels** | **17** |

- De 17 OPNL-stemmen vallen per provincie precies samen met de zetels van regionale partijen. Dat wijst op een vrijwel gesloten blok, maar door de geheime stemming is niet te bewijzen wie op wie stemde.
- **Gezamenlijke provinciale lijsten** splitsen zich bij de EK: in Zeeland had PvdA/GROENLINKS 6 Statenzetels en kreeg de EK-lijst PvdA 6 stemmen en GROENLINKS 0; in Noord-Brabant had ChristenUnie-SGP 1 zetel en kreeg ChristenUnie 1 stem en SGP 0 [B19][B20].
- **Caribische kiescolleges** stemmen niet volgens landelijke partijen (de eilandsraadpartijen zijn lokaal): Bonaire 9 × PvdA, Saba 5 × PvdA, Sint Eustatius 4 × D66 en 1 × CDA [B20].
- **Stemafspraken**: volgens parlement.com (secundair) haalden de toenmalige coalitiepartijen in 2023 via stemafspraken restzetels voor CDA en ChristenUnie ten koste van PVV en BBB, en stemde een GroenLinks-Statenlid uit Zuid-Holland op Volt [B29]. Ik heb hier geen primaire bron voor gevonden; de stemcijfers per provincie maken zulke afwijkingen wel zichtbaar.

## 6. Open databronnen

### Uitslagen en kandidatenlijsten

| Bron | Inhoud | Formaat en licentie | Bruikbaar voor |
| --- | --- | --- | --- |
| [Verkiezingsuitslagen Provinciale Staten 2023](https://data.overheid.nl/dataset/verkiezingsuitslag-provinciale-staten-2023) (Kiesraad) [B19] | Per provincie: Verkiezingsdefinitie (110a), Kandidatenlijsten (230), Totaaltelling (510d), Resultaat met gekozenen (520); per gemeente en stembureau tellingen | EML in drie zips (deel 1 = provinciaal niveau, 1,7 MB); CSV per gemeente en per stembureau; CC0. De CSV heet zelf "onderzoeksdata, geen officiële uitslag" | Vergelijkingsset PS 2023, Partijnamen per provincie, proefdata |
| [Verkiezingsuitslag Eerste Kamer 2023](https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-20233) (Kiesraad) [B20] | Kandidatenlijsten per kieskring, telling per kieskring, totaaltelling, resultaat; CSV met stemmen en gewogen stemmen per lijst, kandidaat en kieskring | EML en CSV, CC0 | Vergelijkingsset EK 2023, test van de doorrekening |
| [Verkiezingsuitslag Eerste Kamer 2019](https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-2019) en [EK 2011 en 2015](https://data.overheid.nl/dataset/verkiezingsuitslagen-van-de-eerste-kamer) [B26][B27] | Idem, alleen EML | EML, Kiesraad | Historische vergelijking |
| [Databank verkiezingsuitslagen](https://www.verkiezingsuitslagen.nl/) (Kiesraad) [B30] | Uitslagen 1848 tot nu per gemeente, ook PS 2023, EK 2023, eilandsraad en kiescollege | Website, CC0 volgens data.overheid.nl | Naslag; een export of API heb ik niet kunnen controleren (de site gaf een certificaatfout bij direct ophalen) |
| Gemeentewebsites, na de GSB-zitting [B2 art. Na 33] | Proces-verbaal GSB, processen-verbaal stembureaus en het digitale uitslagbestand per gemeente | PDF en EML; minstens drie maanden online na de toelating | Controle de dag na de uitzending |
| Hoofdstembureaus [B2 art. O 8] | Proces-verbaal en digitaal bestand per kieskring | Elektronisch openbaar | Idem |
| Kiesraad [B2 art. Na 36, A 3] | Verzamelt na de toelating van gekozenen de gemeentelijke bestanden en ontsluit uitslagen | Daarna data.overheid.nl (PS 2023-dataset bijgewerkt op 3 november 2023) | Voorbereiding volgende verkiezing |

Op de uitslagavond van 17 maart 2027 is er dus **geen wettelijk open telbestand**: de gemeentelijke stembureaus stellen hun uitkomst pas op donderdag 18 maart vast [B11][B2 art. Na 1]. Voor de EK-avond van 24 mei 2027 publiceerde de Kiesraad in 2023 de processen-verbaal per provincie en kiescollege op de dag van stemming [B31].

### Standaard en software

- **EML_NL** is de Nederlandse variant van OASIS EML 5.0, beheerd door de Kiesraad; specificatie, XSD's en issues staan op [github.com/kiesraad/EML_NL](https://github.com/kiesraad/EML_NL), documentatie op [kiesraad.github.io/EML_NL](https://kiesraad.github.io/EML_NL/) [B32][B33].
- Huidige versie **v1.3.1** (23 september 2026); v1.3 (13 juli 2026) voegt onder meer een verplicht `kr:Schema`-element toe en in 510-bestanden velden voor corrigenda en oude stemwaarden; v1.3.1 hernoemt `Initial...` naar `Previous...` in 510-bestanden [B33][B34]. De release-notes zeggen dat de herindelingsverkiezingen van 18 november 2026 nog v1.2.2 gebruiken; voor PS 2027 noemen ze geen versie. De bestanden van 2023 zijn ouder (`SchemaVersion="5"`, zonder `kr:Schema`). Een importer moet dus beide varianten aankunnen.
- Berichttypen in de XSD-map: 110a en 110b (verkiezingsdefinitie, stembureaus), 210 (kandidaatstelling), 230 (kandidatenlijsten), 510 (tellingen), 520 (resultaat), 630 [B33].
- **Software 2027**: gemeentelijke stembureaus gebruiken bij PS 2027 **Abacus**, hoofd- en centrale stembureaus **OSV2020-U**; kandidaatstelling via OSV2020-PP en OSV2020-KS [B12]. Abacus is open source (EUPL-1.2) op [github.com/kiesraad/abacus](https://github.com/kiesraad/abacus), laatste release v1.2.0 op 17 november 2026 [B35].

### CBS en kaart

- **Bevolking** via de CBS OData-API: tabel 03759ned (bevolking op 1 januari per provincie, met `RegioS` PV20 tot en met PV31), 37230ned (maandcijfers, 2026 nog "voorlopig") en 83698NED (Caribisch Nederland, Bonaire GM9001, Sint Eustatius GM9002, Saba GM9003) [B15].
- **Provinciegrenzen**: PDOK OGC API "CBS gebiedsindelingen", collecties `provincie_gegeneraliseerd` en `provincie_labelpoint`, met per jaar een `statcode` die aansluit op de CBS-codes (PV20 enzovoort) [B36].

### Partijkleuren en logo's

- **Geen officiële bron**: de Kiesraad publiceert geen partijkleuren. Logo's worden alleen bij het centraal stembureau voor de Tweede Kamer (of het KCNI) geregistreerd, voor gebruik op het stembiljet en het kandidatenoverzicht [B2 art. G 1a, M 6a, Pa 8]. Een open dataset van die logo's heb ik niet gevonden.
- **Wikidata** (CC0) heeft eigenschap P465 (sRGB-kleur): 59 van de 2.410 Nederlandse partij-items hebben een kleur. Landelijke partijen staan erin (bijvoorbeeld VVD `0328CB`, CDA `1F9359`, BBB `95C11F`, OPNL `CBBB9F`, FNP `21366B`), maar soms met twee waarden (JA21), en onder de naam Socialistische Partij staan items met en zonder kleur. Partij voor Zeeland, Lokaal Brabant, Sterk Lokaal Drenthe, Lokaal-Limburg, Provinciaal Belang Fryslân en Partij voor het Noorden hebben geen kleur; voor Groninger Belang en GroenLinks-PvdA vond ik geen item onder die Nederlandse naam [B37] (opgevraagd op 7 december 2026). Kleuren blijven dus handwerk in de Stijl, met Wikidata hooguit als startwaarde.

## 7. Gevolgen voor de rest van de kaart

Dit zijn feiten waar latere beslissingen op leunen, geen besluiten:

- **Zetelaantallen zijn per provincie verschillend (39 tot 55) en wettelijk vast voor 2027**: 43, 43, 43, 47, 41, 55, 49, 55, 55, 39, 55, 47. De Coalitiebalk heeft per provincie een andere meerderheid (de helft plus één: van 20 tot 28), en de EK-meerderheid is 38.
- **Doorrekenen PS naar EK** vraagt per kieskring: Statenleden of kiescollegeleden per Partij, de stemwaarde, en een koppeling van provinciale Partij naar EK-lijst (FNP naar OPNL, PvdA/GROENLINKS Zeeland naar PvdA en GROENLINKS, ChristenUnie-SGP naar ChristenUnie en SGP). Een vaste koppeling "partij volgt partij" reproduceert 2023 niet helemaal (stemafspraken, gesplitste lijsten), dus het invoerbestand moet stemmen per EK-lijst per kieskring kunnen bevatten.
- **De rekenregels zijn getoetst**: een implementatie van P 5 tot en met P 9 en U 3 tot en met U 9 reproduceert PS 2023 (12 provincies) en EK 2023 exact. Die datasets zijn geschikte testgevallen.
- **Stemwaarden 2027 komen laat** (CBS-cijfers 1 januari 2027, Kiesraadpublicatie rond eind april 2027). Tot dan zijn de indicaties in paragraaf 3 een redelijke benadering; het invoerbestand moet stemwaarden apart kunnen bijwerken.
- **Kiescolleges zijn kieskringen zonder kaartvlak in Europees Nederland**: Bonaire, Sint Eustatius, Saba en "buitenland" tellen mee in de EK maar horen niet bij de 12 provincies.
- **Domeinwoorden** die nog niet in `GLOSSARY.md` staan en uit de wet komen: stemwaarde, stemcijfer, kiesdeler, restzetel, kiescollege, kieskring, lijstengroep, voorkeurdrempel.

## Open punten en niet gevonden

- **Definitieve stemwaarden 2027**: bestaan nog niet; afhankelijk van CBS-cijfers per 1 januari 2027.
- **Grootte en stemwaarde KCNI 2027**: hangt af van het aantal geregistreerde kiezers vijf weken (grootte) en 34 dagen (stemwaarde) voor de stemming; als de kiescollegeverkiezing van 17 maart bedoeld is, is dat 10 en 11 februari 2027. Geen cijfer gevonden, en de wettekst van Ua 4 lid 2 noemt niet expliciet welke stemming.
- **Precieze KCNI-noemer**: welke "kiesgerechtigden bij de voorgaande verkiezing" de Kiesraad in 2023 gebruikte, kon ik niet uit een primaire bron halen; mijn controle met de 2023-cijfers geeft dezelfde uitkomst (20).
- **Officiële bevestiging 572 zetels**: niet gevonden; de Kiesraadpagina met "570" lijkt verouderd.
- **EML_NL-versie voor PS 2027**: niet expliciet vermeld; v1.3.1 is de geldende standaard.
- **Databank verkiezingsuitslagen.nl**: export of API niet gecontroleerd door een certificaatfout bij direct ophalen.
- **Stemafspraken bij de EK**: alleen een secundaire bron (parlement.com).
- **CBS-licentie**: de licentievoorwaarden van StatLine heb ik niet apart gecontroleerd.

## Bronnen

- [B1] Provinciewet, art. 1 en 8 (BWBR0005645, versie 1 juli 2026). https://wetten.overheid.nl/BWBR0005645 ; XML: https://repository.officiele-overheidspublicaties.nl/bwb/BWBR0005645/2026-07-01_0/xml/BWBR0005645_2026-07-01_0.xml
- [B2] Kieswet (BWBR0004627, versie 1 oktober 2026), o.a. art. A 3, C 4, E 1, G 1a, H 11, M 6a, Na 1, Na 32, Na 33, Na 36, O 8, P 2 t/m P 22, Pa 8, R 2, R 10, T 1, U 2 t/m U 16, Ua 1 t/m Ua 4, Ya 31e. https://wetten.overheid.nl/BWBR0004627 ; XML: https://repository.officiele-overheidspublicaties.nl/bwb/BWBR0004627/2026-10-01_0/xml/BWBR0004627_2026-10-01_0.xml
- [B3] Wet kiescollege niet-ingezetenen, art. 1, 3 en 5 (BWBR0047384). https://wetten.overheid.nl/BWBR0047384
- [B4] Wet openbare lichamen Bonaire, Sint Eustatius en Saba, art. 9 en 94a (BWBR0028142, versie 15 september 2026). https://wetten.overheid.nl/BWBR0028142
- [B5] Eerste Kamer, Wet verhoging aantal eilandsraadsleden en eilandgedeputeerden (36.867): tabel stap 1 (2027) 11/7/7, aangenomen 7 juli 2026. https://www.eerstekamer.nl/wetsvoorstel/36867_wet_verhoging_aantal
- [B6] Stb. 2026, 221, Wet van 8 juli 2026 (nieuw art. 9 WolBES: elf, zeven, zeven). https://zoek.officielebekendmakingen.nl/stb-2026-221.html
- [B7] Stb. 2026, 260, Besluit van 31 augustus 2026, inwerkingtreding 1 januari 2027. https://zoek.officielebekendmakingen.nl/stb-2026-260.html
- [B8] Stb. 2010, 790, Wet van 18 november 2010 (o.a. beperking lijstencombinaties, tijdstip EK-stemming). https://zoek.officielebekendmakingen.nl/stb-2010-790.html
- [B9] Stb. 2017, 302, Wet van 28 juni 2017 (afschaffen lijstencombinaties). https://zoek.officielebekendmakingen.nl/stb-2017-302.html
- [B10] Rijksoverheid, "Wanneer zijn de verkiezingen voor de Provinciale Staten en de waterschappen?". https://www.rijksoverheid.nl/documenten/vraag-en-antwoord/verkiezingen/wanneer-zijn-de-verkiezingen
- [B11] Kiesraad, Verkiezingskalender Provinciale Staten- en waterschapsverkiezingen 2027 (28 mei 2026). https://www.kiesraad.nl/documenten/2026/05/28/verkiezingskalender-provinciale-staten--en-waterschapsverkiezingen-2027
- [B12] Kiesraad, Uitvoeringsplan Verkiezingen 2027 (17 september 2026), o.a. inleiding, software, hoofdstuk 4 en 6. https://www.kiesraad.nl/site/binaries/site-content/collections/documents/2026/09/17/uitvoeringsplan-verkiezingen-2027/uitvoeringsplan-verkiezingen-2027.pdf
- [B13] Kiesraad, "Stemwaarden Eerste Kamerverkiezing 2023 vastgesteld" (4 mei 2023). https://www.kiesraad.nl/actueel/nieuws/2023/04/26/stemwaarden-eerste-kamerverkiezing-2023-vastgesteld ; uitleg: https://www.kiesraad.nl/verkiezingen/eerste-kamer/uitslagen/stemwaarde
- [B14] Kiesraad, agenda: dag van kandidaatstelling EK (20 april 2027) en dag van stemming EK (24 mei 2027). https://www.kiesraad.nl/actueel/agenda/verkiezingen/05/eerste-kamer/dag-van-kandidaatstelling-23-april-2019 ; https://www.kiesraad.nl/actueel/agenda/verkiezingen/05/eerste-kamer/dag-van-stemming
- [B15] CBS StatLine OData: 03759ned (bevolking op 1 januari, gewijzigd 23 juni 2026), 37230ned (bevolkingsontwikkeling per maand, tot oktober 2026), 83698NED (Caribisch Nederland, 2026 definitief). https://opendata.cbs.nl/ODataApi/odata/03759ned ; https://opendata.cbs.nl/ODataApi/odata/37230ned ; https://opendata.cbs.nl/ODataApi/odata/83698NED
- [B16] Kiesraad, "Uitslag Eerste Kamerverkiezing 2023" (1 juni 2023). https://www.kiesraad.nl/actueel/nieuws/2023/06/01/uitslag-eerste-kamerverkiezing-2023
- [B18] Kiesraad, Eerste Kamer: "Organiseren verkiezing". https://www.kiesraad.nl/verkiezingen/eerste-kamer/organiseren-verkiezing ; algemeen: https://www.kiesraad.nl/verkiezingen/eerste-kamer
- [B19] data.overheid.nl, "Verkiezingsuitslagen Provinciale Staten 2023" (Kiesraad, CC0). https://data.overheid.nl/dataset/verkiezingsuitslag-provinciale-staten-2023
- [B20] data.overheid.nl, "Verkiezingsuitslag Eerste Kamer 2023" (Kiesraad, CC0). https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-20233
- [B21] Kiesraad, "Evaluatie verkiezing kiescollege niet-ingezetenen" (18 juli 2023). https://www.kiesraad.nl/actueel/nieuws/2023/07/18/evaluatie-verkiezing-kiescollege-niet-ingezetenen
- [B22] Kiesraad, "Kandidatenlijsten Eerste Kamerverkiezing vastgesteld" (8 mei 2023). https://www.kiesraad.nl/actueel/nieuws/2023/05/08/kandidatenlijsten-eerste-kamerverkiezing-vastgesteld
- [B23] Kiesraad, Eerste Kamer: "Zetelverdeling over partijen". https://www.kiesraad.nl/verkiezingen/eerste-kamer/uitslagen/zetelverdeling-over-partijen
- [B24] Eerste Kamer, OPNL-fractie. https://www.eerstekamer.nl/fractie/onafhankelijke_politiek_nederland
- [B25] OPNL, "ANBI / Doneer" (geschiedenis) en "Politiek". https://www.opnl.nl/doneer-anbi ; https://www.opnl.nl/politiek
- [B26] data.overheid.nl, "Verkiezingsuitslag Eerste Kamer 2019" (Kiesraad, EML). https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-2019
- [B27] data.overheid.nl, "Verkiezingsuitslagen Eerste Kamer 2011 en 2015" (Kiesraad, EML). https://data.overheid.nl/dataset/verkiezingsuitslagen-van-de-eerste-kamer
- [B28] Parlement.com (Montesquieu Instituut, secundair): OPNL en "Auke van der Goot eerste kandidaat OPNL". http://www.parlement.com/partij/opnl-onafhankelijke-politiek-nederland ; https://www.parlement.com/nieuws/202303/auke-van-der-goot-eerste-kandidaat-opnl-voor-eerste-kamer
- [B29] Parlement.com (secundair), "Eerste Kamerverkiezingen 2023". https://www.parlement.com/eerste-kamerverkiezingen-2023
- [B30] data.overheid.nl, "Databank Verkiezingsuitslagen - Kiesraad". https://data.overheid.nl/dataset/databank-verkiezingsuitslagen---kiesraad ; https://www.verkiezingsuitslagen.nl/
- [B31] Kiesraad, "Eerste Kamerverkiezing in provincies en kiescolleges" (30 mei 2023). https://www.kiesraad.nl/actueel/nieuws/2023/05/30/eerste-kamerverkiezing-in-provincies-en-kiescolleges
- [B32] Kiesraad, "EML-standaard". https://www.kiesraad.nl/verkiezingen/osv-en-eml/eml-standaard ; consultatie EML_NL 1.3: https://www.kiesraad.nl/actueel/nieuws/2025/11/11/internetconsultatie-nieuwe-versie-eml_nl-standaard
- [B33] GitHub kiesraad/EML_NL (releases, `xsd/`). https://github.com/kiesraad/EML_NL ; https://kiesraad.github.io/EML_NL/
- [B34] EML_NL release v1.3.1 (23 september 2026). https://github.com/kiesraad/EML_NL/releases/tag/v1.3.1
- [B35] GitHub kiesraad/abacus. https://github.com/kiesraad/abacus
- [B36] PDOK, OGC API CBS gebiedsindelingen. https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections
- [B37] Wikidata Query Service, eigenschap P465 (sRGB-kleur) op Nederlandse politieke partijen. https://query.wikidata.org/ ; https://www.wikidata.org/wiki/Property:P465
