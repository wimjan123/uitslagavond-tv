# Onderzoek: de plenaire zaal van de Eerste Kamer (Kazernestraat en Binnenhof)

Ticket: [Referentiemateriaal en zaalgegevens van de Eerste Kamer (Binnenhof vs Kazernestraat)](https://github.com/wimjan123/uitslagavond-tv/issues/33), op de kaart [Provinciale Statenverkiezingen 2027](https://github.com/wimjan123/uitslagavond-tv/issues/30).
Opgezocht op 2026-12-07. Bronnen staan onderaan als [B1] tot en met [B16]. Wat ik zelf afleid of op een foto zie, staat er als **afgeleid** of **waargenomen** bij.

## Kort

- **In maart 2027 vergadert de Eerste Kamer aan de Kazernestraat 52.** De gebouwen van de Eerste Kamer op het Binnenhof zijn in april 2026 nog in de ruwbouw: de kelders worden verlaagd en waterdicht gemaakt [B1]. De complexen gaan pas in de zomer van 2031 naar de gebruikers [B1][B2]. Het 3D-model hoort dus de **tijdelijke zaal aan de Kazernestraat** te zijn.
- **De opstelling is een lagerhuisopstelling.** Twee blokken banken staan tegenover elkaar, met een open middenruimte. Aan de ene kant zit de Voorzitter, aan de andere kant zitten de ministers [B3][B4]. De senatoren zitten per twee aan een tafel met een bank erachter [B3]. Dat is geen halfrond zoals in de Tweede Kamer.
- **Van de 75 leden zitten er 74 in de banken en één op de plek van de Voorzitter.** Dat zegt de officiële plattegrond. Links zitten 38 leden, rechts 36, in 10 posities van hooguit 4 rijen diep [B5]. De Voorzitter (dr. M.L. Vos, PRO) zit tussen twee plekken van de griffie [B5].
- **Op tv zijn de twee zalen elkaars tegenpool.** De Kazernestraat is licht: wit-grijs geschilderd hout, saliegroene banken, groene tafelbladen, groene wandvlakken en een wit cassetteplafond met kunstlicht [B3][B6]. Het Binnenhof is donker en warm: groene banken, rood tapijt, donker hout en een beschilderd, goudkleurig gewelf [B7][B8].
- **Voor het exportcontract van `zaal/maak.sh` is 150 overal vastgezet,** net als de vakken-indeling `[2, 3, 4, 5, 5, 6]`, de halve cirkel van de cameraruimte, de Tweede Kamer-materialen en de hoogte van de schil. Een tweede Zaal vraagt een zaalprofiel in plaats van constanten (zie [Wat het exportcontract nu vastlegt](#wat-het-exportcontract-nu-vastlegt)).

## 1. Welke zaal in maart 2027 in gebruik is

| Feit | Bron |
|---|---|
| De Eerste Kamer zit sinds 23 augustus 2021 aan de Kazernestraat en het Lange Voorhout. | [B9] |
| Het plenaire en het commissiewerk gebeuren in het deel aan de Kazernestraat. De fracties zitten in Huis Huguetan aan het Lange Voorhout. Bezoekadres: Kazernestraat 52. | [B10] |
| De eerste vergadering in de tijdelijke plenaire zaal was op dinsdag 18 januari 2022. Daarvoor vergaderde de Kamer door corona in de Ridderzaal. | [B11] |
| In de rapportageperiode zijn de funderingen in de kelders van de Eerste Kamer versterkt. Sinds november 2025 bereidt de aannemer voor dat de kelders onder de Eerste Kamer gedeeltelijk worden verlaagd, uitgebreid en waterdicht gemaakt. | [B1], §2.2 |
| "In de zomer van 2031 worden de complexen overgedragen aan de gebruikers. De verhuizing terug naar het Binnenhof wordt door de gebruikers zelf en afzonderlijk uitgevoerd." De oplevering verschoof met 2,5 jaar, "van eind 2028 naar juli 2031". | [B1], §1 en bijlage |
| Het budget voor de tijdelijke huisvesting van onder meer de Eerste Kamer is verhoogd voor de periode 2029-2031. | [B1], bijlage |
| In het Kamerdebat van 3 juni 2026 noemen Kamerleden de zomer van 2031 als opleverdatum. | [B2] |
| De Algemene Politieke Beschouwingen van 6 oktober 2026 waren in de "Plenaire zaal Eerste Kamer aan de Kazernestraat". | [B12] |

**Conclusie:** in maart 2027 is de Kazernestraat de enige mogelijke zaal. Een vervroegde terugkeer van het plenaire werk is in 2023 wel onderzocht (secundair: [B13]), maar in de 15e voortgangsrapportage staat daar niets meer over. De gebouwen van de Eerste Kamer zijn dan ook nog in de ruwbouw [B1].

## 2. De tijdelijke zaal aan de Kazernestraat

### Ontwerp en maat

- Ontwerp: Happel Cornelisse Verhoeven Architecten [B14]. Het gebouw aan de Kazernestraat is nieuwbouw uit de jaren tachtig, eerder van de Hoge Raad [B10][B15].
- De zaal heeft dezelfde **lagerhuisopstelling** als op het Binnenhof. De senatoren kozen daar zelf voor, "zo kon de debatvorm doorgezet worden" [B3].
- De zaal is maar **70%** van de grootte van de zaal op het Binnenhof. De tafels en banken zijn daarom iets smaller gemaakt [B3].
- Daglicht lukte niet. In de buitenste ring van vakken van het **cassetteplafond** zit diffuus kunstlicht dat daglicht nabootst [B3].
- Meegekomen uit het Binnenhof: de tinnen inktpotjes en het messing lampje van de Voorzitter [B3]. Open Monumentendag noemt "de kenmerkende groene bankjes uit de plenaire vergaderzaal aan het Binnenhof" [B15]. Volgens [B3] zijn de banken voor deze zaal smaller gemaakt. Het lijken dus nieuwe banken in dezelfde vorm en kleur (**afgeleid**).
- Kunstwerk: een werk van Navid Nuur in acryl op aluminium, met goud, "twaalf vlakken die de provincies vertegenwoordigen, en uit 75 banen". Het vervangt het portret van koning Willem II [B6]. Op het Binnenhof zit de Voorzitter onder dat portret [B4], dus het kunstwerk hangt aan de kant van de Voorzitter (**afgeleid**, en de foto bij [B6] past daarbij).
- Publieke tribune: 24 plaatsen en één rolstoelplaats [B16].
- Afmetingen in meters: **niet gevonden** in een openbare primaire bron. Het persbericht van het Rijksvastgoedbedrijf toont alleen de maquette [B14].

### Uiterlijk (waargenomen op de foto bij [B6], © Hans Kouwenhoven/Eerste Kamer, niet in Git)

- Bureaus en fronten van wit-grijs geschilderd hout, de tafelbladen groen met een witte rand. Op elk blad staat een tinnen inktpot.
- Gestoffeerde banken in saliegroen, met ronde armleuningen, achter elk bureau voor twee.
- In de hoge wandvlakken groene, verticaal geplooide stof. Daaronder lichte panelen.
- Een wit cassetteplafond met lichtvlakken, spots en cilindervormige hanglampen.
- De tribune is een balkon met een witte latjesbalustrade langs een lange wand.
- Lichtbeige tapijt. Twee messing paddenstoellampen op de witte latjesbalie.
- Het totaalbeeld is licht en weinig contrastrijk, met wit, saliegroen en het kleurige kunstwerk als enige sterke vlek.

### Indeling volgens de officiële plattegrond

[eerstekamer.nl/wie_zit_waar](https://www.eerstekamer.nl/wie_zit_waar) [B5] toont de zaal als HTML-raster. Ik heb het raster met curl opgehaald en geteld. Headless Chromium werd door de firewall van de site geweigerd, dus de beeldoriëntatie is afgeleid uit de volgorde in de HTML en niet gezien.

```
         links (38 plekken)            midden                       rechts (36 plekken)
         wand ........ pad                                          pad ........ wand
pos  1   o  o  o  -               [regering]                        -  o  o  o
pos  2   o  o  o  -                                                 -  o  o  o
pos  3   o  o  o  o               [middentafel, 4 plekken `dvr`]    o  o  o  o
 ...     o  o  o  o                                                 o  o  o  o
pos  8   o  o  o  o                                                 o  o  o  o
pos  9   o  o  o  o                                                 -  o  o  o
pos 10   o  o  o  o               [griffie] [Voorzitter] [griffie]  -  o  o  o
```

(`o` is een zitplek met tafel, `-` een lege plek. De telling per fractie staat in [Bijlage A](#bijlage-a-telling-van-de-plattegrond).)

- Elk zijblok heeft **10 posities in de lengte** van de zaal en **4 rijen** van het middenpad naar de wand. In het HTML-raster staat bij elke plek een leeg vak, waarschijnlijk de tafel.
- Op 6 plekken in de rij aan het middenpad ontbreekt een zitplaats (`l-virt`): links bij de regering (pos 1-2) en rechts aan beide kopse kanten (pos 1-2 en 9-10).
- In het midden, van boven naar onder: **regering** (een chevronvorm), een **middentafel met vier plekken** (`dvr-p1` tot `dvr-p4`, op de pagina niet benoemd) en **Voorzitter met griffie**.
- Fracties zitten als blok bij elkaar, maar niet van voor tot achter. PRO vult bijvoorbeeld rechts posities 6-10 en BBB links 6-9 [B5]. Een Kamerlid heeft een vaste plek, ook "zetel" genoemd [B5].

### Tv en camera's

- Het plenaire debat is openbaar en gaat live via een livestream op eerstekamer.nl [B17].
- Fotografen en cameraploegen filmen "vanachter de bankjes van de Kamerleden". Vanaf de tribunes mag dat in principe niet [B17].
- Hoe de vaste camera's van de livestream hangen, staat op geen openbare pagina.

## 3. De historische zaal aan het Binnenhof (ter vergelijking, vanaf zomer 2031)

- Gebouwd in opdracht van de Staten van Holland en West-Friesland door Pieter Post (opdracht 1650). Sinds 1849 vergadert de Eerste Kamer er. Gerestaureerd in 1994-1995 [B4].
- "De 75 leden van de Eerste Kamer zitten in groepjes verdeeld over de banken." Onder het portret van koning Willem II zitten de Voorzitter en de griffiers, en "daar recht tegenover is de ministerstafel" [B4].
- Tribunes uit 1870 [B4]. Een rijk beschilderd plafond met volkeren waarmee Holland handel dreef. Wanden met kleden bekleed [B4].
- Uiterlijk (**waargenomen** op de CC0-foto van het Rijksvastgoedbedrijf uit 2015 [B7]): geknoopte groene leren banken voor twee, groene tafels met een groene rok, rood tapijt, donkere houten lambrisering, een goudkleurig beschilderd gewelf, zwarte kroonluchters met kegelvormige kappen, hoge ramen aan één lange kant en een tribune op balkonhoogte aan de kopse wand. Aan het middenpad staan twee houten tafels.
- Beeldbronnen met een vrije licentie: [B7] (CC0) en tientallen foto's van de Rijksdienst voor het Cultureel Erfgoed op Commons, meestal **tijdens de restauratie** (CC BY-SA 4.0) [B8].

## 4. Wat dit betekent voor het kleuren van losse Zetels

- **Eenheid.** In beide zalen staat een bank voor twee leden [B3]. Een Stoel in het model wordt dus **een halve bank**: de stof van elke zitplek een eigen mesh-kopie met eigen materiaal, net als `Stoel_<vak>_<rij>_<nummer>` nu (**afgeleid**).
- **75 of 74 + 1.** Fysiek zijn er 74 plekken in de banken en één voor de Voorzitter [B5]. Een Uitslagindeling van 75 Zetels kan op twee manieren (een besluit voor een later ticket):
  1. 75 Stoelen, waarvan één de stoel van de Voorzitter, alleen gekleurd als die Partij een Zetel overhoudt.
  2. Een model met 75 gelijke bankplekken, door één van de 6 lege `l-virt`-plekken als zitplek te modelleren. Dat wijkt af van de echte zaal.
- **Blokvorm.** De Uitslagindeling "elke Partij één blok van voor tot achter, van links naar rechts" (GLOSSARY) past slecht op twee blokken tegenover elkaar. Een logische vertaling is per positie in de lengte 4 rijen diep vullen, links van de regering naar de Voorzitter en dan rechts terug (**afgeleid**). Een camera vanaf de Voorzitter ziet de twee blokken dan als een U.
- **Meerderheid.** De Coalitiebouwer en de lijn bij Zetel 76 worden 38 van 75 (de helft plus één, **afgeleid**).
- **Kleurkracht.** In de lichte Kazernestraat vallen pastelkleurige partijen weg tegen wit en saliegroen. Rood en oranje vallen weg tegen het rode tapijt en het goud van het Binnenhof (**afgeleid**). In beide zalen is het "eigen leer" groen in plaats van koningsblauw, ook voor Kleur uit.

## Wat het exportcontract nu vastlegt

Gelezen in deze repo op `main` 70433e6, en alleen-lezen in `~/blender-kit` op 45ad41b (2026-11-30, niet opnieuw gepulld).

### `zaal/maak.sh` en de modelmap

`zaal/maak.sh:19-21` verwacht in `ZAAL_MODEL` een `build.py` (of `blend/zaal.blend`), `webexport.py` met `maak_materialen()` en `maak_uvs()` (gebruikt in `zaal/export.py:867-870`), en `tools/fetch_polyhaven.py`. Dat is precies de vorm van `~/blender-kit/3d/tweede-kamer`. Daar staan ook `maten.json` (elke maat met bron, methode en onzekerheid), `zaalgeo.py`, `cameras/*.json` (camera matching op referentiefoto's) en `bronnen.md` (licenties per beeld). `3d/eerste-kamer` kan diezelfde vorm volgen.

### Specifiek voor de Tweede Kamer

| Plek | Aanname | Wat een tweede Zaal nodig heeft |
|---|---|---|
| `zaal/export.py:68` | Stoelen heten `Stoel_<vak>_<rij>_<nummer>`. | Mag zo blijven. Het EK-model kiest een eigen betekenis voor vak, rij en nummer, bijvoorbeeld kant, positie en rij. |
| `zaal/export.py:64`, `:548` | Het leer van de Stoelen heet `stoel_leer` en is tijdens de bak grijs. | Het EK-model noemt de stof van een zitplek ook `stoel_leer`, of de naam wordt instelbaar. |
| `zaal/export.py:315-350` | Lichtnamen `LichtPlafond`, `LichtDak`, `LichtSpotTribune`, `Spot\d+`, `Hanglamp_\d+` en het materiaal `daklicht_hemel`. | Een EK-model zonder daklicht (Kazernestraat) heeft eigen lampen. Ontbrekende namen slaat de code stil over. |
| `zaal/export.py:78` | `MIDDEN` (0, 2, 2.5) als middelpunt van de zaal. | Per zaal, of uit de bounding box. |
| `zaal/export.py:657`, `:885` | Logboek over `middenvak_*` (de interruptiebalk). | Onschuldig. |
| `zaal/zaalkaart.py:29-44` | `STOELEN_PER_RIJ = [2, 3, 4, 5, 5, 6]`, 6 vakken, `assert` op 150 Stoelen en 18 hanglampen. | Stoelen uit de namen in het model halen. Hanglampen optioneel. |
| `zaal/ruimte.py:82-102`, `:205` | De vliegruimte is een **halve cirkel** om het midden plus een rechthoek voor de Voorzitter. `KATHEDER` staat op vaste coördinaten (`:48`). | Een rechthoekige zaal vraagt een rechthoekige (of algemene) vliegruimte, en `crates/server/src/camera.rs` (`Ruimte`, studio) moet die vorm kennen. |
| `crates/gedeeld/src/lib.rs:174-180` | `AANTAL_STOELEN = 150`, `STOELEN_PER_RIJ`, `Stoel::alle()` voor 6 vakken. | Een indeling per Zaal: lijst van Stoelen uit het model of uit een zaalprofiel. |
| `crates/gedeeld/src/cijfers.rs:13`, `coalitie.rs:11` | `ZETELS = 150`, `MEERDERHEID = 76`. | 75 en 38 voor de Eerste Kamer. Ook het dashboard noemt 150 op veel plekken. |
| `crates/gedeeld/src/zaalkaart.rs` | Gegenereerde `[[f32; 3]; 150]` en `[Hanglamp; 18]`. | Een zaalkaart per Zaal. |
| `crates/renderer/src/zaal.rs:2225-2257` | Perenhout `#D48E3E` voor 15 houtmaterialen, koningsblauw leer `#223A9A`. | Kazernestraat: wit-grijs geschilderd hout, saliegroene stof en groene bladen. Kleuren per Zaal. |
| `crates/renderer/src/zaal.rs:1234-1240`, `:1449` | Close-uplicht en titelplek: `NIS_Z` 4,6, `TRIBUNE_STRAAL` 12,9, `VOORWAND_Z` 6,3, `WAND_STRAAL` 14,3, `TITELPLEK` (0, 0,3, -5,2). | Maten per Zaal. |
| `crates/renderer/src/zaal.rs:1558-1572`, `:1684` | Kabinetsbank en `balies_leer`, `hout_donker`, `lamellen_breed` als Tweede Kamer-materialen. | Materiaallijst per Zaal. |
| `crates/renderer/src/afwerking.rs:138-152` | Afwerking per Tweede Kamer-materiaalnaam (`perenhout`, `balies_*`, `tribune_*`, `daklicht_*`, `tapijt`, `wand`). | Onbekende namen krijgen geen afwerking. Een tabel per Zaal. |
| `crates/renderer/src/schil.rs:27-31` | Schil boven `PLAFOND_Y` 5,0 m en achter `VOOR_Z` 4,55 m (nis achter de Voorzitter). | Plafondhoogte en voorwand van de Kazernestraat zijn **niet bekend**. Het EK-model moet ze leveren. |
| `crates/renderer/src/studio.rs`, `crates/server/src/camera.rs` | Totaal vanaf voorzitter staat op 13 m hoogte en 11 m achter het midden, en ziet het halfrond. | Een nieuw Totaal voor een U-vormige zaal. Bij een kleinere zaal (70% van het Binnenhof [B3]) kan de camera lager staan. |

### Wat `3d/eerste-kamer` minimaal moet leveren (afgeleid uit het contract)

1. `build.py`, `webexport.py` en `tools/fetch_polyhaven.py` in de vorm van `3d/tweede-kamer`.
2. 74 of 75 zitplekken als kopieën van één mesh, met namen `Stoel_<a>_<b>_<c>` en materiaal `stoel_leer`. De volgorde in het model hoort te passen bij de plattegrond van [B5].
3. Camera's in het model voor de Standpunten (`Cam_*`), met een hoofdcamera achter de Voorzitter.
4. Een `maten.json` met bron per maat. Een omtrek uit de BAG van het pand aan de Kazernestraat en camera matching zijn dezelfde aanpak als bij de Tweede Kamer.
5. Licht in het model dat bij de zaal past: een cassetteplafond met kunstlicht, geen daglicht [B3].

## Niet gevonden of open

- **Afmetingen en plafondhoogte** van de zaal aan de Kazernestraat: geen openbare tekening of maatvoering gevonden. Mogelijke wegen: de BAG-omtrek van het pand, de maquettefoto's van het Rijksvastgoedbedrijf [B14] en camera matching op foto's.
- **Vrij te gebruiken foto's van de Kazernestraat-zaal:** niet op Commons gevonden. De foto's op eerstekamer.nl staan onder © (Hans Kouwenhoven/Eerste Kamer, Robin Utrecht/Eerste Kamer), zonder algemene licentie. Toestemming vragen bij de persvoorlichting is een taak voor William.
- **Functie van de middentafel** (`dvr-p1` tot `dvr-p4`) op de plattegrond: niet benoemd. Waarschijnlijk zitten daar sprekers of ondersteuning.
- **Oriëntatie van de plattegrond:** afgeleid uit de HTML. Een screenshot van de pagina zelf werd door de firewall van eerstekamer.nl geweigerd.
- **Zitplaatsen na de Eerste Kamerverkiezing van 2027:** de plattegrond [B5] toont de huidige Kamer. Een nieuwe Kamer krijgt een nieuwe verdeling. Op de avond van de Statenverkiezing zelf zit nog de huidige Kamer (**afgeleid**: de Staten kiezen de Eerste Kamer pas daarna).

## Bijlage A: telling van de plattegrond

Opgehaald van [B5] op 2026-12-07 met curl. Per positie in de lengte van de zaal, van de regering (pos 1) naar de Voorzitter (pos 10). In elk blok van de wand naar het middenpad: `-` is een lege plek (`l-virt`).

| pos | links (wand → midden) | rechts (midden → wand) |
|---|---|---|
| 1 | SP, SP, SP, - | -, FVD, FVD, FVD |
| 2 | VVD, PvdD, PvdD, - | -, D66, D66, D66 |
| 3 | VVD ×4 | D66 ×4 |
| 4 | VVD ×4 | SGP, SGP, CDA, CDA |
| 5 | PVV ×4 | CDA ×4 |
| 6 | BBB, BBB, JA21, JA21 | CU, CU, CU, PRO |
| 7 | BBB ×4 | PRO ×4 |
| 8 | BBB ×4 | PRO ×4 |
| 9 | BBB, Fractie-Van de Sanden, Fractie-Visseren-Hamakers, 50PLUS | -, Volt, Volt, PRO |
| 10 | Fractie-Van Gasteren, Fractie-Beukering, Fractie-Walenkamp, OPNL | -, PRO, PRO, PRO |
| | **38** | **36** |

Plus de Voorzitter (PRO) tussen twee plekken van de griffie. Totaal 75. Per fractie: PRO 14 (13 + Voorzitter), BBB 11, VVD 9, D66 7, CDA 6, PVV 4, SP 3, FVD 3, CU 3, PvdD 2, JA21 2, SGP 2, Volt 2, en zes fracties met 1.

## Bronnen

- [B1] Rijksvastgoedbedrijf, *15e Voortgangsrapportage Binnenhof*, 24 april 2026 (Kamerstuk 34293, nr. 150): https://www.tweedekamer.nl/downloads/document?id=2026D20133
- [B2] Tweede Kamer, stenogram tweeminutendebat *Rijksvastgoed en renovatie Binnenhof*, 3 juni 2026: https://www.tweedekamer.nl/kamerstukken/detail?id=2026D37732&did=2026D37732
- [B3] Architectenweb, *Happel Cornelisse Verhoeven ontwerpt 'stijlkamers' voor tijdelijke huisvesting Eerste Kamer* (2022, met uitspraken van architect Floris Cornelisse): https://architectenweb.nl/nieuws/artikel.aspx?id=51607 (secundair, maar de enige gevonden bron over maat en opstelling)
- [B4] Staten-Generaal, *De plenaire zalen*: https://www.staten-generaal.nl/begrip/de_plenaire_zalen
- [B5] Eerste Kamer, *Wie zit waar* (interactieve plattegrond): https://www.eerstekamer.nl/wie_zit_waar
- [B6] Eerste Kamer, *Kunstwerk plenaire zaal Eerste Kamer onthuld*, 14 september 2021, met foto "Plenaire zaal tijdelijke huisvesting" (© Hans Kouwenhoven): https://www.eerstekamer.nl/nieuws/20210914/kunstwerk_plenaire_zaal_eerste
- [B7] Rijksvastgoedbedrijf / Corné Bastiaansen, *Plenaire zaal Eerste Kamer*, 18 februari 2015, CC0: https://commons.wikimedia.org/wiki/File:Plenaire_zaal_Eerste_Kamer.jpg
- [B8] Rijksdienst voor het Cultureel Erfgoed op Wikimedia Commons, onder meer *Interieur, vergaderzaal van de Eerste kamer met gewelfde zoldering* (Gerard Dukker, CC BY-SA 4.0): https://commons.wikimedia.org/wiki/File:Interieur,_vergaderzaal_van_de_Eerste_kamer_met_gewelfde_zoldering_-_%27s-Gravenhage_-_20358372_-_RCE.jpg
- [B9] Eerste Kamer, *Renovatie Binnenhof en de tijdelijke verhuizing*: https://www.eerstekamer.nl/begrip/renovatie_binnenhof_en_de
- [B10] Eerste Kamer, *Eerste Kamer tijdelijk verhuisd vanwege renovatie*, 19 augustus 2021: https://www.eerstekamer.nl/nieuws/20210819/eerste_kamer_tijdelijk_verhuisd
- [B11] Eerste Kamer, *Eerste Kamer begint 2022 in nieuwe plenaire zaal*, 17 januari 2022: https://www.eerstekamer.nl/nieuws/20220117/eerste_kamer_begint_2022_in_nieuwe
- [B12] Eerste Kamer, *Dinsdag 6 oktober: Algemene Politieke Beschouwingen in de Eerste Kamer*, 2 oktober 2026: https://www.eerstekamer.nl/nieuws/20261002/dinsdag_6_oktober_algemene
- [B13] Parlement.com, *Renovatie Binnenhof op zijn vroegst pas in 2028 klaar*, april 2023 (secundair): https://www.parlement.com/nieuws/202304/renovatie-binnenhof-op-zijn-vroegst-pas-2028-klaar
- [B14] Rijksvastgoedbedrijf, *Ontwerp tijdelijke plenaire zaal Eerste Kamer*, 19 december 2018: https://www.rijksvastgoedbedrijf.nl/actueel/nieuws/2018/12/19/ontwerp-tijdelijke-plenaire-zaal-eerste-kamer
- [B15] Eerste Kamer, *Open Monumentendag: tijdelijk Eerste Kamergebouw opent deuren*, 6 september 2022: https://www.eerstekamer.nl/nieuws/20220906/open_monumentendag_tijdelijk, en Open Monumentendag, *Huis Huguetan, tijdelijk onderkomen Eerste Kamer*: https://www.openmonumentendag.nl/monument/huis-huguetan-tijdelijk-onderkomen-eerste-kamer-der-staten-generaal/
- [B16] Eerste Kamer, *Bezoekinformatie*: https://www.eerstekamer.nl/begrip/bezoekinformatie
- [B17] Eerste Kamer, *Pers*: https://www.eerstekamer.nl/begrip/pers_2
