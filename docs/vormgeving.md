# Vormgeving: de standaard-Stijl

De standaard-Stijl van de Renderer heet **Inkt**: vlak en modern, wit en amber op inktblauw, met Schibsted Grotesk. Geen kaders, panelen of naambalken over de Zaal: tekst en grafieken staan op een zachte waas, en waar een grafiek het hele beeld vult ligt de Zaal er donker en onscherp achter. Geen programmalogo in beeld. Dit document is de bron voor elk Sjabloon: bouw een nieuw Sjabloon met deze kleuren, letters, maten en Blokken, zodat alles er hetzelfde uitziet. Een omroep zet zijn eigen vormgeving in de Stijl en de Sjablonen (zie [De Stijl aanpassen](#de-stijl-aanpassen)); de software hoeft daarvoor niet te veranderen.

Tot 29 november 2026 was de standaard **Grafiet** (geel en framboos op grafiet, Nunito Sans, naambalken en panelen die openen vanuit een lijn). Een Stand die nog de standaard Grafiet had, krijgt bij het laden Inkt (`Stijl::na_laden`); een Stijl die de Regie zelf aanpaste, blijft. Nunito Sans blijft ingebouwd.

## Kleuren

Vijf Stijlkleuren. Een vast Sjabloon gebruikt alleen deze kleuren (`Kleurkeuze::Stijl`), zodat een andere Stijl alles meekleurt.

| Stijlkleur | Hex | Waarvoor |
|---|---|---|
| Hoofd | `#FFFFFF` wit | koppen, getallen in de grote grafieken, korte namen in de Zetelbalk |
| Accent | `#FFC94D` amber | alleen als markering: de lijn bij 76, "1 tekort", het streepje voor de vrije regel |
| Tekst | `#C9D2E0` koel lichtgrijs | regels onder een kop, partijnamen in grafieken |
| Vlak | `#070B14` inkt | de waas, het zijpaneel van de Persoonskaart, het label boven de Zetelstrook |
| Achtergrond | `#141C2E` lichtere inkt | voor eigen Sjablonen (de bovenkant van `paneel`) |

Vaste afgeleide waarden: een leeg vakje van de Zetelstrook in Hoofd op 16 procent, de basislijn van de Kolommengrafiek wit op 35 procent, de rest van een Zetelbalk in Tekst op 14 procent. Stemkleuren (geen Stijlkleur, gelijk aan de Stoelen): voor `#29B894` licht blauwgroen, tegen `#C0283A` donkerrood. Ze verschillen ook in helderheid, zodat wie rood en groen slecht onderscheidt ze uit elkaar houdt; op voor staat donkere tekst, op tegen witte. Partijkleuren komen uit de partijlijst en zijn in de mockups voorbeeldkleuren.

## Lettertypes

Drie Stijlletters, ingebouwd in elke Renderer (SIL Open Font License, licenties in `crates/renderer/assets/fonts/`):

| Stijlletter | Bestand | Waarvoor |
|---|---|---|
| Kop | `SchibstedGrotesk-ExtraBold.ttf` | koppen 60 tot 92 px, namen 72 px; altijd in Hoofd |
| Tekst | `SchibstedGrotesk-SemiBold.ttf` | regels 30 tot 40 px, partijnamen 28 tot 32 px |
| Cijfers | `SchibstedGrotesk-ExtraBold-Cijfers.ttf` | getallen 26 tot 116 px, "Aangenomen" |

De cijferletter is Schibsted Grotesk ExtraBold met de tabelcijfers (`tnum`) op de plaats van de gewone, gemaakt met `pyftfeatfreeze`: de Renderer kent geen OpenType-features, en zo schuift een getal dat telt niet heen en weer. Een eigen lettertype (TTF of OTF) plaatst de Regie onder Vormgeving > Stijl.

## Maten

- Beeld 1920 bij 1080. Tekst blijft binnen title safe: x 96 tot 1824, y 54 tot 1026. Een waas mag tot de rand van het beeld.
- **Geen ronding**, nergens (`hoek: 0`). Geen kaders om tekst.
- Titel linksboven (`titel`): kop 60 px op x 96, y 54 (Plek 80 hoog), daaronder een regel van 30 px in Tekst op y 132. Onderin (`titel_op`) dezelfde twee regels op een andere hoogte.
- Waas (`waas_boven`, `waas_onder`): Vlak over de volle breedte, van 72 tot 94 procent aan de rand van het beeld naar doorzichtig.
- Grafieken over de hele breedte binnen title safe (x 96 tot 1824).

## Animatie

De tijden en maten van de animaties staan in de **Beweging** van de Stijl (`Stijl::beweging`), dus een omroep kan ze aanpassen zonder de software te veranderen. In Inkt:

- **Kop: Onthullen** (`Erin::Onthullen`). De kop schuift van onder zijn eigen Plek omhoog, alsof hij achter een rand vandaan komt: snel uit en zacht tot stilstand (expo). Wat onder de Plek valt, is niet te zien.
- **Regel**: vervaagt erin, 180 ms na de kop.
- **Weg: Vervagen**, voor alles.
- De Zetelbalk Bouwt op van links naar rechts; de kolommen van de Kolommengrafiek groeien na elkaar vanaf de basislijn (de eerste na 0,35 s, elke volgende 0,06 s later, elk in 1,1 s) en hun getal telt mee.
- Rustig en zakelijk, geen stuiter, geen gloed, geen pulserende stippen. Alle tijden zijn bij snelheid 100 en schalen mee met de snelheid van Stijl en Sjabloon.

## Bouwstenen in het model

Alles staat in `crates/gedeeld/src/sjabloon.rs`. Een Vlak heeft naast kleur en dekking:

- `verloop`: een kleurverloop naar een tweede (Stijl)kleur met eigen dekking, met richting en begin en eind in procent, zoals `linear-gradient` in CSS. Dezelfde kleur met dekking 0 is een verloop naar doorzichtig.
- `draaiing`: graden met de klok mee, om het midden.
- `rand`: een rand binnen het vlak, met kleur, dekking en dikte.
- `om_tekst`: het vlak is zo breed als de langste tekst van de genoemde Blokken plus een marge, en nooit breder dan zijn Plek. Een Tekst in zo'n vlak blijft op één regel; past hij niet in zijn eigen Plek, dan wordt de letter kleiner.

`Glasplaten` zijn een eigen Blok: vijftien glazen plaatjes die in 1,6 seconde tuimelend de diepte in komen en daarna langzaam doordraaien, op de cameraklok. Hun kleur is die van het Blok, `dekking` zegt hoe sterk ze zijn (onder 60 ook onscherper, voor achter cijfers) en `vervaag_rechts` laat ze naar rechts verdwijnen. Ze tellen niet mee als zichtbaar Blok, dus de Kaart wijkt er niet voor uit.

Een Lijn en het Programmalogo hebben een dekking. Partijlabels tonen de Zetels in de cijferletter en Tekst, en de korte naam in een tweede letter (`naamletter`) en Hoofd; met `kaartjes` krijgt elke Partij een eigen kaartje. Het Opbouwlabel toont tijdens een Opbouw de Partij die in de Zaal oplicht. De vaste Sjablonen gebruiken die twee sinds Inkt niet meer: de Zetelstrook doet beide.

Hulpfuncties voor Sjablonen in deze stijl, gebruik ze in plaats van losse getallen:

| Functie | Wat |
|---|---|
| `titel(kop, regel)` | kop (60 px, Onthullen) en regel (30 px in Tekst) linksboven; twee Blokken |
| `titel_op(y, kop, regel)` | dezelfde titel op hoogte `y` |
| `kop(plek, bron, grootte)` | een kop in de kopletter en Hoofd, op één regel, die Onthult |
| `regel(plek, bron, grootte, kleur, uitlijning)` | een regel in de tekstletter op één regel, die na de kop erin vervaagt |
| `waas_boven(hoogte, dekking)`, `waas_onder(y, dekking)` | een waas in Vlak over de volle breedte, naar doorzichtig |
| `naambalk(plek, blokken)`, `paneel(plek)` | de vlakken van Grafiet, voor eigen Sjablonen |

## De Sjablonen

Geen vast Sjabloon toont het programmalogo. Over de Zaal staat alles op een waas; een grafiek die het hele beeld vult, staat op de Zaal donker en onscherp (`Achtergrond::ZaalDonker`) zonder paneel.

### Titelkaart (gebouwd)

`waas_onder` vanaf y 560 (88 procent), de kop van 92 px linksonder (x 96, y 808) en de regel van 40 px in Tekst eronder.

### Zetelverdeling in de Zaal (gebouwd)

Geen tekst bovenin: de Zaal en de strook zeggen het al, en zo heeft het halfrond de ruimte. Onderin een `waas_onder` vanaf y 690 (90 procent) en het grote Blok **Zetelstrook** (x 96, y 762, 1728 bij 264):

- een strook van 150 vakjes van 16 px hoog (y 96 in het Blok), één per Zetel, met 2 px ertussen, in de partijkleuren en de volgorde van de Uitslagindeling (de grootste links). Een leeg vakje is Hoofd op 16 procent. De streep bij 76 is 2 px in Hoofd, 12 px boven en onder de strook uit, met "76" erboven (cijferletter 26 px).
- Tijdens de Opbouw vult elk vakje van onder op hetzelfde moment als zijn Stoel in de Zaal zijn kleur krijgt: de Renderer leest de tijden van de Opbouw (`crate::zaal::Opbouwstand`, `Opbouw::vak`). Zo loopt de strook van links naar rechts gelijk met het halfrond.
- Boven de strook rijdt een label mee met de Partij die aan de beurt is: een vlak in Vlak op 90 procent van 58 px hoog met links een streep van 8 px in de partijkleur, de korte naam (Tekst 32 px) en haar Zetels (cijferletter 40 px), en een streepje van 2 bij 12 px naar de strook. Het glijdt zacht naar het midden van haar deel van de strook, schuift van onder in beeld als de eerste Partij begint en zakt weer weg na de laatste.
- Onder de strook (y 142) het scorebord: per Partij een kolom op gelijke afstand met een streep van 5 px in de partijkleur, haar Zetels (cijferletter 46 px, Hoofd) en de korte naam (Tekst 28 px, Tekst). Een Partij komt van links naar rechts in beeld als ze aan de beurt komt en haar getal telt mee met haar vakjes.
- Naam en Zetels volgen de invulvelden: beide uit geeft alleen de strook. In het Voorbeeld en na de Opbouw staat alles er meteen.

De Stoelen komen als Opbouw (1,5 seconde per Partij). Hoe de Stoelen van één Partij hun kleur krijgen, kies je per Sjabloon (Vormgeving > Sjablonen, "Stoelen per Partij", veld `kleurovergang.opbouw`):

- **Per Partij samen** (`Samen`, de standaard): alle Stoelen van de Partij vervagen tegelijk naar haar kleur, in 0,9 seconde. Een Partij is 1,2 seconde plus 0,03 seconde per Zetel aan de beurt.
- **Van links naar rechts** (`Vullen`): de Partij vult haar blok van links naar rechts in 70 procent van haar beurt (0,9 seconde plus 0,06 seconde per Zetel).
- **Stoel voor Stoel** (`Vloeiend`): elke Stoel vloeit in 1,5 seconde over, op gelijke afstand na elkaar en zonder pauze tussen de Partijen, zodat er steeds een stuk of tien tegelijk onderweg zijn (ongeveer 0,4 seconde plus 0,1 seconde per Zetel).

De tijden staan in `gedeeld::opbouw::tempo`; de camera en de Zetelstrook lopen er gelijk mee. Met vijftien Partijen duurt de Opbouw bij alle drie 22 tot 24 seconden.

 Tijdens de Opbouw staan de Stoelen op drie lichtheden: de Partij van het label het lichtst en vol in haar kleur (een donkere partijkleur als JA21 of PVV wordt zolang lichter in haar eigen tint), "al geweest" grijs op ongeveer 75 procent van die lichtheid (voor elke Partij even licht, met een spoor van haar eigen kleur, zodat het na compressie niet op leeg lijkt maar ook niet leest als een pastelkleur), en leeg (nog niet aan de beurt) het donkerst, in blauwgrijs. De Partij van het label flitst kort op als ze haar kleur krijgt en gloeit daarna zacht na tot haar stap voorbij is. Rond de voeten van haar Stoelen ligt licht op de vloer, met wat van haar kleur, dat met de flits opkomt en daarna blijft branden, zodat ook een klein blok achterin (BBB) meteen te vinden is. Het licht ligt als een zachte schijf rond elke Stoel (vol tot 35 cm, weg op 1 m) en volgt zo de vorm van het blok; het pad naast het blok blijft donker. Het is licht op de vloer zelf, geen spot: het maakt het tapijt en de treden lichter, niet de rugleuningen, zodat de partijkleur niet verbleekt. Geen labels in de Zaal. Na de laatste stap komen alle Partijen tegelijk terug.

De camera maakt een langzame push-in die zacht stopt als de Opbouw klaar is, op Standpunt A iets meer naar beneden gekanteld (helling −35,5 in plaats van −31,5 graden): het halfrond staat hoger in beeld, de lege tribune bovenin valt weg en de voorste Stoelen links en rechts blijven boven het label en de strook.

### Uitslag per Partij (#49, gebouwd)

Over de Zaal donker en onscherp, vanaf Standpunt G (Bovenaf), zoals de Stemmingen: vanaf A stonden naast de grafiek alleen studio en tribune, en die werden zwart. `titel` "Zetels per partij" met de naam van de set, en het grote Blok **Kolommengrafiek** (x 96, y 196, 1728 bij 830): per Partij een staande kolom in de partijkleur, van groot naar klein van links naar rechts, hooguit 74 px breed, op een basislijn van 2 px (wit op 35 procent) 104 px boven de onderkant van het Blok. Hooguit 18 px per Zetel, minder als de hoogste kolom of omtrek anders niet past. De Zetels staan boven de kolom (cijferletter 46 px, Hoofd), de korte naam eronder (Tekst 28 px, Tekst). Met een vergelijkingsset (de `vergelijk_met` van de cijfers) staan haar Zetels daarin als gestippelde omtrek (2 px, stippen van 8 met 6 px ertussen, in de partijkleur op 90 procent) om de kolom, iets breder dan de kolom, en onder de naam het verschil ("+8" in Hoofd, "−5" en "0" in Tekst, "nieuw" voor een nieuwe Partij); rechtsboven legt een klein gestippeld teken met de naam van de vergelijkingsset uit wat de omtrek is. Bij de grootste N staat "overig" achteraan, zonder omtrek. De kolommen groeien na elkaar en hun getal telt mee (zie Animatie).

### Zetelbalk (#49, gebouwd) en Coalitie (#51, gebouwd)

`waas_onder` vanaf y 540 (92 procent). Bij de Zetelbalk: `titel_op(672)` met "Zetelverdeling" en de naam van de set, rechts op de hoogte van de regel "150 zetels · meerderheid 76" (Tekst 30 px), en de Zetelbalk op x 96, y 838 over de hele breedte. Bij de Coalitiebalk: `titel_op(704)` met "Coalitie" en de Partijen als regel, en rechts de teller: het totaal (cijferletter 112 px, Hoofd) met links ervan "zetels samen" (Tekst 30 px) en "1 tekort voor 76" in Accent (cijferletter 30 px).

Het Blok Zetelbalk (`zetelbalk_blok`) is 52 px hoog: de Partijen in partijkleuren met 3 px tussenruimte, "overig" in Hoofd op 45 procent, Zetels die nog bij niemand horen in Tekst op 14 procent; de lijn bij 76 in Accent (8 px breed) met "76" erboven. Labels onder de balk aan het begin van elk deel: Zetels in wit (cijferletter) en de korte naam in Hoofd, 30 px. In de losse Zetelbalk staat een label in zijn deel (in een tekstkleur die leesbaar is op de partijkleur) als het erin past; anders onder de balk op een van twee rijen, onder het midden van zijn deel, met een blokje van 18 px in de partijkleur ervoor. Een label op de tweede rij begint recht onder het label erboven als dat hooguit 72 px van zijn eigen plek is en het nog onder zijn deel staat, zodat de labels in kolommen staan en niet trapsgewijs. Bij Twee sets en de Coalitiebalk staat een label onder de balk aan het begin van zijn deel en blijft het weg als het niet past (met 10 px ruimte). De balk Bouwt op van links naar rechts.

De Coalitiebalk heeft de coalitie vooraan in partijkleuren en elke andere Partij als eigen deel in Tekst op 14 procent, zonder label; een label mag doorlopen over die delen tot het volgende label ("9 JA21"). Het totaal krimpt als 100 of meer niet past. Coalitie in de Zaal heeft linksboven op een `waas_boven` de titel "Coalitie" met de Partijen als regel, en rechtsboven dezelfde teller. De Zaal toont de coalitie als één blok links, de rest gedimd, en bij Zetel 76 een lijn van licht op de vloer van het middenpad die van voor naar achter groeit: een smalle kern in een brede zachte gloed in de tint van Accent. Het licht valt op de treden en op de stootborden ertussen, zodat de lijn één doorlopende gloed is. Het getal 76 is ook licht op de vloer (in de cijferletter): een zachte projectie op het open tapijt tussen de katheder en de voorzittersbank, in de richting van de lijn (de cijfers 1,65 m lang in de diepte, vanaf Standpunt A ongeveer 70 px hoog), in de tint en kleurigheid van Accent, zonder rand, met een zachte gloed eromheen en het tapijt zichtbaar eronder, minstens 3:1 tegen het tapijt. Alleen bij Coalitie in de Zaal: bij de Coalitiebalk staat 76 al in de balk. Haalt de coalitie bij een Partij erbij de 76, dan telt het totaal op en groeit het daarna even tot 1,2 keer zijn maat (0,6 s), en de regel wordt "meerderheid".

### Twee sets naast elkaar (#49, gebouwd)

`waas_onder` vanaf y 300 (94 procent), `titel_op(440)` met "Vergelijking" en de naam van de nieuwste set, rechts "150 zetels · meerderheid 76". Twee Zetelbalken over de hele breedte (y 646 en 836), boven elke balk de naam van de set (Tekst 30 px, Hoofd): de oudste set boven, de nieuwste onder. Onder de nieuwste balk staat onder elk label een pijltje in Hoofd met het verschil ("▲3", "▼2", "=").

### Winst en verlies (#50, gebouwd)

Over de Zaal donker en onscherp, vanaf Standpunt G. `titel` "Winst en verlies" met de naam van de set, rechts op de hoogte van de regel "zetels tegenover" en de naam van de vergelijkingsset (Tekst 30 px). Het Blok Winst-en-verliesgrafiek (x 96, y 222, 1728 bij 790), met de as in het midden: winst naar rechts, verlies naar links, "+17" en "−20" (een echt minteken) in de cijferletter, 0 in Hoofd. Een Partij die verdwijnt krijgt "nu 0" in Hoofd en een balk in Hoofd op 60 procent; een nieuwe Partij "nieuw" in Hoofd achter het getal (Tekst, 30 px). De rijen staan van de grootste winst naar het grootste verlies, bij een gelijk verschil op de Uitslagindeling. Winst en verlies rekent tegen de som van de Voorgangers en zegt dat niet in beeld. De grafiek tekent met dezelfde code als de oude Uitslaggrafiek: rijen van hooguit 45 px, een balk van 32 px, verticale rasterlijnen van 2 px in Hoofd op 22 procent (`as_van` van het grootste verschil, naar beide kanten). De korte namen staan rechts uitgelijnd voor x 200 in het Blok; de baan heeft aan beide kanten 110 px voor het getal naast de langste balk. De as zelf is wit op 70 procent.

Bij Bijwerken schuiven de balken (ook van winst naar verlies: de ene krimpt, de andere groeit), tellen de getallen, en schuift een rij die van plek wisselt naar zijn nieuwe plek.

### Partij uitgelicht (#50, gebouwd)

De Zaal kleurt de Stoelen van de gekozen Partij in haar kleur, op haar plek in de Uitslagindeling, en alle andere Stoelen grijs (`#6B7280`, net als Zetels zonder Partij); de kleurgolf loopt mee. Linksboven op een `waas_boven` (380 px, 76 procent) haar Zetels groot (cijferletter 116 px, Hoofd, rechts uitgelijnd tot x 292, Optellen) met "zetels" eronder (Tekst 30 px), en rechts daarvan de naam van de Partij als kop (72 px) met de naam van de set eronder.

Linksonder staat de **Verloopgrafiek** (#70, `verloopgrafiek_blok`, x 96, y 724, 520 bij 292): een vlak in Vlak op 82 procent zonder ronding, linksboven "Zetels per verkiezing" (Tekst 22 px), en per verkiezing een compacte kolom (hooguit 64 px breed) op een basislijn in de kleur van het Blok (35 procent): de laatste drie historische uitslagen van het onderdeel van de set, met de Zetels van haar Voorgangers erbij, in de partijkleur op 50 procent, en rechts de gekozen set vol. Boven elke kolom de Zetels (cijferletter 34 px; Tekst bij de historische, Hoofd bij de gekozen set), eronder het jaartal (Tekst 24 px, de gekozen set in Hoofd). De kolommen groeien na elkaar (0,9 s, 80 ms ertussen). Zonder historische sets of zonder Partij is het Blok helemaal weg, ook het vlak. De Regie zet hem per Graphic uit; in Studio is hij een gewoon Blok met de dekking van zijn vlak als instelling.

### De Sjablonen over de Kaart (#70)

Met een set van een Provincie staan Zetelbalk, Twee sets naast elkaar, Uitslag per Partij, Winst en verlies en Partij uitgelicht over de Kaart, ingezoomd op die Provincie (`kaart-PV..`, de Provincie in de bovenste 60 procent, het paneel eronder); het Standpunt van het Sjabloon (in de Zaal) geldt dan niet. "49 zetels · meerderheid 25" en de streep in de Zetelbalk volgen het zetelaantal van de Provincie. De Stoelen van de Zaal houden hun kleur. Zaal donker maakt dan de Kaart donker (het zwarte vlak) en onscherp (tot 40 px). Partij uitgelicht kleurt de Kaart op de sterkte van die Partij (Partijsterkte, met gemeenten zodra die cijfers er zijn); een los klaargezet Kaartbeeld gaat voor.

In **Nederland totaal** staat de kaart rechts. Links staan de twaalf provincies in vaste volgorde. Bij Grootste partij vormen de legenda en de labels samen één overzicht. Het kleurvlak, de partijnaam en het aantal zetels verschijnen tegelijk met de kleur van de provincie. Zonder cijfers staat alleen de provincienaam in beeld. De eerste uitslagen komen per partij in beeld, ook bij overvloeien vanuit de Zaal. Een correctie laat de geplande volgorde intact. Nieuwe provincies sluiten achteraan aan. Een knip en het Voorbeeld tonen de eindstand direct. Te lange partijnamen krijgen een weglatingsteken zodat het zetelaantal vrij blijft. Bij een vrije camerabeweging komen de labels op het land zodra het overzicht ernaast niet meer past.

Tijdens de rit verdwijnt het overzicht. Onder een opgetilde provincie staan bij Grootste partij de partijen van groot naar klein, met één stip per zetel. De legenda geeft aan welke partij per gemeente de grootste is als er gemeentecijfers zijn. Als de hele zetelverdeling niet past, toont het label alleen de winnaar met het zetelaantal. Met een Graphic, in het paneelbeeld en op de Videowand blijven de labels bij hun provincie. Op het land en tegen een lichte zee staat de tekst op een vlak in de kleur Vlak op 92 procent.

Elke provincie is een los blok met afgeronde hoeken en een naad eromheen. Een schuine rand vangt het licht van linksboven: de partijkleur met iets van de grenskleur erin. De zijwand loopt naar de voet donker weg. Het bovenvlak houdt precies de ingestelde kleur. Bij het inzoomen komt de provincie omhoog, verschijnen haar gemeentegrenzen en de buurlanden, en worden de andere provincies neutraal, zonder kleur van de uitslag. De rand en de zijwand hebben ook bij gemeentecijfers de kleur van de provincie. De vormen komen uit [kaartvorm-2027.bin](../scripts/kaartbestand.md#de-3d-vormen).

De achtergrond is de zee met twee zachte gloeden, en als de Stijl dat wil met onscherpe glasscherven die traag bewegen, in een lus van 24 seconden op de cameraklok. Zonder nieuwe camerabeelden blijven de achtergrond, de overgang en de opbouw van de uitslag staan op de laatste ontvangen tik. Bij herstel loopt de opbouw verder. De Renderer maakt de schaduwen eenmalig uit de provinciegrenzen. Bij het optillen verschuift de schaduw met de hoogte van de provincie. De camera legt bij inzoomen het grootste deel van de zijwaartse beweging af in het wijde shot.

De kleuren van de Kaart staan in de Stijl (`Stijl::kaart`): zee, grens (kleurt de rand van elke provincie), neutraal (geen cijfers), gloed (het licht in de achtergrond), `scherven` (hoe sterk de glasscherven zijn, van 0 tot 100, standaard 0), binnen (ook het lichte begin van de schalen), winst en verlies, en `sterkte_vanaf`, hoeveel procent partijkleur een aandeel van nul bij Partijsterkte al krijgt (12). Winst en verlies schrijft een echt minteken. Bij een Graphic staat de legenda bovenin het midden en wijkt hij uit voor de zichtbare Blokken in hetzelfde beeld (niet voor een Kabinetsteller die uit staat). Bij een opgetilde Provincie schuift hij niet omlaag over de Provincie, maar gaat hij naar rechtsonder of linksonder; is daar ook geen plek, dan blijft hij weg. Legenda en labels vloeien mee met de Kaart bij een overvloeier tussen Zaal en Kaart. Kleuren en lift van de Kaart schalen mee met de snelheid van de Stijl.

### Stemmingen (gebouwd, #56)

Drie Sjablonen met dezelfde uitslag; de Regie wisselt ertussen in het scherm Stemmingen. De bovenkant is bij alle drie gelijk: de titel van de Stemming als kop (60 px, op één regel: een lange titel krijgt een kleinere letter; "Motie van het lid X over Y" wordt "Motie over Y"), een regel eronder ("Stemming" of "Hoofdelijke stemming") en rechts op dezelfde hoogte het Blok Uitkomst ("AANGENOMEN" of "VERWORPEN", cijferletter 40 px, kapitalen) op een vlak in de stemkleur. De Zaal kleurt elke Stoel in de stem van wie er zit, in de stemkleur.

- **Uitslag van een Stemming**: `waas_onder` vanaf y 430 (92 procent), de kop op y 552. Het Blok Stemmingsbalk van 72 px over de hele breedte (y 702): voor in groen, tegen in rood, met "101 voor" en "49 tegen" erin (cijferletter 50 px, Tekst 40 px) en de drempel in Accent: een streep bij een meerderheid van de uitgebrachte stemmen (de helft plus een; bij 150 stemmen 76), op dezelfde schaal als de balk, met het getal erboven (cijferletter 30 px), zoals bij de Zetelbalk. Daaronder (y 800) het Blok Fractielijst als labels (cijferletter 30 px, wit) op een neutraal vlak (wit op 7 procent) met links een streep van 10 px in de partijkleur; voor links en tegen rechts van waar de balk wisselt. Een verdeelde Fractie staat aan beide kanten, met achter haar naam het aantal Kamerleden dat zo stemde van haar Zetels ("D66 25 van 26"), zodat het aantal niet leest als haar Zetels. Een label staat nooit onder de andere kant van de balk; tegen staat rechts uitgelijnd. Past een kant niet in drie rijen, dan worden zijn labels kleiner.
- **Fracties voor en tegen**: over de Zaal donker en onscherp de kop linksboven en het grote Blok Fractielijst (x 96, y 214, 1728 bij 796): twee kolommen met een kop in de stemkleur ("101 voor"), zo breed als zijn aandeel, en daaronder per Fractie een tegel van 112 px hoog, drie naast elkaar: het partijlogo of de korte naam in wit op een neutraal vlak met links een streep in de partijkleur, met eronder het aantal stemmen. Alle tegels aan beide kanten hebben één letter (40 px, of kleiner zodat de langste naam past: met een spatie over twee regels van hooguit 30 px, anders op één regel), en de naam staat in een vak zo hoog als de langste naam nodig heeft, zodat de aantallen in alle tegels op één lijn staan. Zo trekt een Fractie met één stem niet evenveel kleur als een met 26.
- **Hoofdelijke stemming**: zoals Fracties voor en tegen, met het grote Blok Namenlijst als tabel in twee kolommen, voor links en tegen rechts, elk met een kop in de stemkleur zo breed als zijn aandeel; per Fractie een regel zo breed als de kolom (neutraal vlak met een streep in de partijkleur): de korte naam in een vak dat in beide kolommen even breed is, daarachter alleen bij wie anders stemde dan de eigen Fractie de achternamen (Tekst 40 px), en rechts het aantal Kamerleden dat zo stemde. Staan er namen, dan zegt een regel onder de kortste kolom "Met naam: stemde anders dan de eigen fractie". Een verdeelde Fractie staat zo aan beide kanten. Alle 150 namen passen niet leesbaar in beeld; de Zaal toont elke stem op de Stoel. Past de lijst niet, dan wordt de letter kleiner. Standpunt G (Bovenaf).

De tekstkleur op een partijkleur of stemkleur is Tekst of Vlak, op de helderheid van die kleur (`tekst_op`): wit zolang wit minstens 3,5 keer zo licht is (relatieve luminantie tot 0,25), anders donker.

### Persoonskaart (gebouwd)

Een effen zijpaneel rechts tot de rand van het beeld (x 1166, 754 breed) in Vlak op 97 procent, met langs de linkerrand een streep van 6 px in Accent; beide vliegen van rechts in. Het fotovlak (x 1214, y 130, 610 bij 510, zo breed als de tekst): de Renderer maakt een portretfoto vrijstaand (de witte studio-achtergrond van de Kamerfoto's wordt doorzichtig, `crates/renderer/src/vrijstaand.rs`), zodat het paneel achter het hoofd doorloopt, en zet hem in het midden, even hoog als het vlak tot driekwart van de foto. De lichte zoom om haar en schouders gaat mee weg, net als kleine witte zakjes tussen losse haren, en de zijkanten lopen zacht weg; onderaan zakt de foto in de laatste 36 px zacht in het paneel (y 640); zonder foto de voorletters in de kopletter op de partijkleur. Daaronder het Partijlogo of de korte naam (cijferletter 30 px op de partijkleur), de functie (Tekst 32 px), de naam (kopletter 72 px, Hoofd, Onthullen), een regel in Tekst (32 px) en de vrije regel (Tekst 34 px, Hoofd) met een streepje in Accent ervoor.

Gebouwd met het Blok **Partijregel** (het Partijlogo of de korte naam op een vlak in de partijkleur dat om de naam past, met de functie erachter op één regel). De naam en de regel met extra gegevens blijven op één regel (`een_regel` op een Tekst) en krijgen een kleinere letter als ze niet passen; de vrije regel mag over twee regels lopen. Het streepje voor de vrije regel verdwijnt als die leeg is (`bij_tekst` op een Vlak). Op een donkere partijkleur staan de voorletters in wit.

### Kabinetsteller en Kabinetsstand (#71, gebouwd)

Alleen de Eerste Kamer (Uitzendmodus Provinciale Staten). Het Blok **Kabinetsteller** (`Bloksoort::Kabinetsteller`) telt de Zetels van het vastgelegde Kabinet in de gekozen Eerste Kamer-set (of de Doorrekening) richting de Meerderheid (38), en in de zittende Tweede Kamer (`huidige-kamer`) richting 76. Een Partij telt via haar Voorganger ook bij een andere naam in de andere Kamer; een onbesliste 75e Zetel telt niet mee. De Graphic houdt het Kabinet en de Tweede Kamer van haar klaarzetten vast; een ander Kabinet geldt in de Ether pas na Bijwerken. Het getal staat in de cijferletter en de kleur van het Blok (Hoofd), namen en regels in de tekstletter en Tekst, de streep bij de Meerderheid in Accent. Elke Kamer heeft een balk: gevuld in Hoofd op 92 procent, de rest in Tekst op 14 procent. Het getal telt op (Erin Optellen).

- **Klein** (`KABINETSTELLER_KLEIN`: x 1404, y 54, 420 bij 132): "Kabinet" (Tekst 24 px, Hoofd), en per Kamer een regel met de naam (Tekst 24 px) links en rechts het getal (cijferletter 38 px) met "/ 38" (cijferletter 22 px, Tekst), daaronder een balk van 4 px met een streep van 3 px. Op een subtiele `waas_boven(260, 66)` die alleen te zien is als de teller iets toont (`bij_tekst` op de teller). In de vaste Zetelverdeling en Zetelbalk zit hij als laatste twee Blokken; de Regie zet hem per Graphic aan (`kabinetsteller: true`, alleen met een Eerste Kamer-set). De meldingen van de Doorrekening rechtsboven schuiven onder alles wat daar zichtbaar staat (de teller, een logo of naambalk van de omroep), niet onder een waas.
- **Groot** (`KABINETSTELLER_GROOT`: x 96, y 800, 1728 bij 226): twee kolommen met 96 px ertussen. Per Kamer de naam (Tekst 30 px), het getal (cijferletter 112 px), rechts daarvan het tekort ("11 tekort voor 38" of "meerderheid", cijferletter 30 px, Accent) en het verschil met de vergelijkingsset ("+6 tegenover 2023", echt minteken, Tekst 28 px; bij de Tweede Kamer "van de 150 zetels"), en onderin een balk van 10 px met een streep van 4 px en het getal van de Meerderheid erboven (cijferletter 24 px, Accent).

Het Blok staat ook los in Vormgeving > Sjablonen (Blok toevoegen), met formaat, Tweede Kamer aan of uit en het verschil aan of uit.

De maten hierboven horen bij de kleinste letter van Inkt (22 px). Een omroep die grotere kleine tekst wil, zet `Stijl::kleinste_letter` (bijvoorbeeld 30): in de kleine teller groeien letters en opbouw naar verhouding mee (maak de Plek dan ook groter), in de grote teller krijgt elke kleinere tekst die letter. Hetzelfde geldt voor de Verloopgrafiek.

De **Kabinetsstand** (`kabinetsstand`, groep Coalitiebouwer) toont het Kabinet als één blok links in de Zaal, de rest grijs, met de lijn bij 38 op de vloer, zoals Coalitie in de Zaal (Standpunt Coalitie richting de grens). Onderin op `waas_onder(520, 92)` `titel_op(640)` met "Kabinet" en de Partijen, en de grote Kabinetsteller met het verschil tegen de vergelijkingsset (standaard 2023). Zonder Kabinet weigert de server haar.

### Duidingen bij de Eerste Kamer (gebouwd)

Vier Sjablonen die de Doorrekening uitleggen (`crates/gedeeld/src/duiding.rs`), over de Zaal donker en onscherp vanaf Standpunt G. `titel` met een regel die de server invult (`Tekstbron::Duidingsregel`) en het grote Blok **Duidingsgrafiek** (x 96, y 232, 1728 bij 780): per rij de naam (Tekst 34 px, Hoofd), een balk op een baan van Tekst op 14 procent en rechts het getal (40 px, Hoofd; in Accent bij een Partij die het haalt) met een noot eronder (Tekst 24 px). Hele getallen staan in de cijferletter, de rest in de tekstletter: daar is een komma niet zo breed als een cijfer. Boven acht rijen komen er twee kolommen. Een Duiding kleurt geen Stoelen.

- **De laatste zetel** (`laatste-zetel`): de vijf Partijen die het dichtst bij de laatste restzetel zitten. Hun gemiddelden schelen soms een half procent, dus de balk toont alleen het laatste stuk (5 procent of meer) en de regel zegt dat.
- **Kabinet plus één partij** (`kabinet-plus-een`): het Kabinet in neutraal grijs met telkens één Partij erbij, en een streep in Accent bij de Meerderheid.
- **Zo zwaar telt elke provincie** (`provinciegewicht`): zetels maal Stemwaarde, als aandeel in het totaal van de Provincies.
- **Waar de prognose op steunt** (`zekerheid`): per Provincie exitpoll, tussenstand of uitslag, in drie stappen.

### Beelden op het AR-paneel

Alle negen AR-beelden gebruiken dezelfde glazen plaat (`crates/renderer/src/ar.rs`). Zes ervan tonen het land, met de kleuring van het Kaartbeeld. De Eerste Kamer in het klein, de Eerste Kamer in staven en het Kabinet hebben geen land maar blokken (`crates/renderer/src/ar/vormen.rs`); de maten daarvan staan in pixels van het tekstbeeld, zodat tekst en blokken bij elkaar passen. Die drie kunnen niet naar volledig beeld vliegen.

### Het Podiumbeeld

Op een podiumcamera ([studiopakket.md](studiopakket.md#podiumbeeld)) heeft een kijker één seconde. Daarom:

- **Eén boodschap per beeld.** De titel op de ledwand spreekt die uit in een paar gewone woorden; het glas laat haar zien. `Stand::podiumbeeld` (`crates/gedeeld/src/podiumbeeld.rs`) maakt de titel uit de cijfers en houdt rekening met een gelijke stand.
- **Elk getal heeft zijn betekenis erbij**: een woord, een logo of een plek op de kaart. Geen losse vormpjes of bolletjes om te tellen.
- **Bij een gelijke stand is niemand de grootste.** De titel zegt "Nek aan nek", de poster is verdeeld tussen iedereen die bovenaan staat, en zo'n Provincie telt op de kaart als "gelijk".
- **"Groeit" en niet "wint"** bij meer Zetels, want "wint in 7 provincies" leest als "is daar de grootste".

| Beeld | Glas | Titel, bijvoorbeeld |
| --- | --- | --- |
| Uitslag van een Provincie | De grootste vier tot zes Partijen als staven, de andere als logo met getal | PRO grootste in Noord-Holland |
| Winst en verlies in een Provincie | Links "Verlies", rechts "Winst", met logo en getal | BBB verliest het meest |
| Eerste Kamer | Een halve cirkel met de Partijen vanaf 5 Zetels, de rest is "Overig" | PRO grootste in Eerste Kamer |
| Eerste Kamer in staven | Alle Partijen als staven | dezelfde |
| Kabinet | Een balk die vult tot de streep bij 38; wat ontbreekt is gestreept | Kabinet mist 17 zetels |
| Grootste partij | De kaart met per Partij een tegel | BBB het vaakst de grootste, of Grootste partij per provincie |
| Binnen | De kaart met de namen van de kortste groep | 8 van 12 provincies binnen |
| Partijsterkte | De kaart met een lijn naar de sterkste Provincies | Hier is BBB het sterkst |
| Partijverschil | De kaart met één groot getal | BBB verliest overal |

De vormen en kleuren komen uit de grafieken van het programma: glas met een lichte bovenrand, partijkleuren, ronde logo's, wit op indigo. Oranje (Accent) is alleen voor de Meerderheid. De kaart op de ledwand heeft zee `#234368`, land `#B0BECB`, buurlanden `#CEDAE5` en witte grenzen. Bij de Eerste Kamer staat haar zaal op alle wanden, in het indigo van het programma en onscherp.

De maten staan in pixels van het tekstbeeld: 720 per meter glas (`crates/renderer/src/ar/podium.rs`), zodat de vormen en de tekst (`bord.rs`) op dezelfde plek staan.

## Stoelen in de Zaal

De **Kleurovergang** en de **Kleurkracht** staan in de Stijl (`Stijl::kleurovergang`, `Stijl::kleurkracht`). De standaard: een Golf van links naar rechts van 1 seconde (Vervagen: 1,5 seconde) en Kleurkracht 50. Bij Kleurkracht 50 houdt de rest van de Zaal ongeveer 40 procent van zijn licht over zolang er Stoelen gekleurd zijn, bij 100 16 procent, zodat tapijt en banken in een wijd shot ook na compressie blijven staan. In een wijd shot straalt het leer zacht in zijn eigen kleur, zodat de kleur ook vol blijft waar de bak donker is, en is de kleur ruim een derde minder vol dan de partijkleur (niet snoepkleurig tegen de donkere Zaal). Van dichtbij (Partij uitgelicht, Persoonskaart) straalt het leer niet: daar valt een zachte spot schuin van boven en opzij op de Stoelen waar de lens op scherp staat, met schaduw, en houdt de rest van de Zaal 30 procent van zijn gebakken licht. Zo loopt een Stoel van licht naar schaduw en loopt de muur erachter naar donker. Het leer heeft daar meer nerf en een zachte glans, het wapen leest als reliëf in de kleur van het leer, niet als wit plaatje, en de bies en de naad zijn een donkere tint van de stoelkleur (in het model zijn ze blauw). Aanschuiven (Partij uitgelicht) kijkt schuin op het blok, zodat de rijen in de diepte aflopen. Bij de Persoonskaart is de spot zwakker, de Zaal onscherper en is wat voor de Stoel staat (het bureau vooraan) donkerder: daar is de Zaal achtergrond voor het gezicht. De camera kijkt dan met een krappe lens (22 graden) op de rugleuning met het wapen, die laag en links in beeld staat, zodat het bureaublad ervoor grotendeels onderuit valt, en het leer van de Stoel is een vijfde minder licht en een derde minder kleurig dan de partijkleur, zodat het portret het eerste leespunt blijft. Achter een Sjabloon met de achtergrond Zaal donker (de Stemmingen, Uitslag per Partij, Winst en verlies) ligt een zwart vlak op 88 procent, is de Zaal tot 40 px onscherp en verliest hij zijn kleur en 3,5 stop licht, zodat de gekleurde Stoelen geen groene en rode vlekken achter de tabel zijn. Bij de Titelkaart houdt de Zaal de helft van zijn licht en het leer 35 procent, en valt een lamp van boven op de middelste Stoelen, met een zachte lichtplek op de vloer eromheen. Een Sjabloon kan een eigen Kleurovergang hebben (`Sjabloon::kleurovergang`).

## Programmalogo

Het programmalogo is merkmateriaal en zit daarom niet in de software. De standaard-Stijl noemt het bestand `programmalogo.png` in de map `bestanden` van de server (`data/bestanden/programmalogo.png`): leg daar het logo neer, wit op doorzichtig, als PNG. Een eigen Sjabloon kan het tonen met het Blok Programmalogo; zonder dat bestand staat daar de tekst "Uitslagavond" in de kopletter. Geen vast Sjabloon toont het: de bug rechtsboven is sinds Inkt weg. In het dashboard kan de Regie onder Vormgeving > Stijl ook een ander logo plaatsen; dat krijgt een eigen naam bij zijn inhoud.

## De Stijl aanpassen

Onder **Vormgeving > Stijl** in het dashboard. Een wijziging geldt pas na Opslaan (Opdracht `ZetStijl`) en dan pas bij de volgende Toon: de Graphic in de Ether bewaart de Stijl van haar Toon (`GraphicInBeeld::stijl`), ook bij Bijwerken en in een Renderer die halverwege start. De klaargezette Graphic krijgt de nieuwe vorm als nieuwe versie. **Standaard-Stijl** zet de waarden uit deze pagina terug in het formulier; het dashboard haalt ze uit `dashboard/src/typen/standaardStijl.ts`, dat `cargo test -p gedeeld` schrijft.

## Sjablonen bewerken

Onder **Vormgeving > Sjablonen** in het dashboard (#62). Eén blokkeneditor voor vaste en eigen Sjablonen (ADR 0003), zonder tijdlijn:

- **Links** de lijst: eerst de vaste Sjablonen (met de stempel Aangepast als de omroep er een aanpaste, en Nieuwe standaard als de software sindsdien met een andere standaard kwam), dan de eigen Sjablonen en de knop Nieuw Sjabloon.
- **In het midden** een schets van het beeld (1920 bij 1080) met de Blokken in de kleuren van de Stijl. Klik kiest een Blok, slepen verplaatst het, het hoekje rechtsonder maakt het groter of kleiner. Daaronder de Blokken op volgorde (het eerste ligt achteraan), met Blok toevoegen (de acht gewone Blokken), Naar voren, Naar achteren, Kopie en Wis Blok. Een naambalk die om de tekst van andere Blokken past, schuift mee.
- **Rechts** de instellingen van het gekozen Blok (plek en grootte in pixels, kleur uit de Stijl of eigen, lettertype en grootte, de inhoud, animatie in en uit en "start na" in seconden) of van **heel het Sjabloon**: naam, achtergrond, wat de Stoelen doen (kleuren volgens de gegevens, gekozen Partij uitgelicht, houden of uit), een eigen Kleurovergang of die van de Stijl, het standaard Standpunt of de standaard Camerarit, en de snelheid bovenop die van de Stijl.

De achtergrond is de Zaal, de Zaal donker en onscherp (een zwart vlak op 88 procent, dus ongeveer een derde zo licht, en vaag met scherptediepte op de camera tot 40 px; de Graphic zelf blijft scherp), een eigen kleur of een eigen afbeelding (PNG of JPEG, geplaatst via `POST /api/bestand`). De Renderer tekent hem als eerste Blok, dat vervaagt (`Sjabloon::met_achtergrond`). De Regie kan de achtergrond niet per Graphic veranderen.

De Stoelen kleuren volgens de gegevens (de set, de Stemming of de coalitie; zonder gegevens houden ze hun kleur), lichten op voor de gekozen Partij (de rest grijs), of houden hun kleur.

Een wijziging geldt pas na **Opslaan** (Opdracht `ZetSjabloon`) en in de Ether pas bij de volgende Toon: de Graphic in de Ether bewaart een kopie van haar Sjabloon (`GraphicInBeeld::sjabloon`), net als van haar Stijl. Een klaargezette Graphic van dat Sjabloon krijgt de nieuwe vorm als nieuwe versie (gewijzigd door de Werkplek die opsloeg), dus Toon van een scherm dat nog de oude vorm liet zien, weigert even.

De bewerkte Sjablonen staan in de Stand (`Stand::sjablonen`). Bij een aangepast vast Sjabloon bewaart de server de vingerafdruk van de standaard waar het op gebaseerd is (`sjabloon::vingerafdruk`). Komt een nieuwe versie van de software met een andere standaard, dan blijft de aanpassing, en meldt de tab dat er een nieuwe standaard is, met **Nieuwe standaard overnemen** (`WisSjabloon`, gelijk aan **Terug naar standaard**) en **Mijn versie houden** (`HoudSjabloon`). Opslaan wat gelijk is aan de standaard, telt niet als aangepast. Het dashboard haalt de standaarden en hun vingerafdruk uit `dashboard/src/typen/standaardSjablonen.ts`, dat `cargo test -p gedeeld` schrijft.

Een **eigen Sjabloon** heeft een `id` dat met `eigen-` begint. Onder **Maken > Eigen Sjablonen** zet de Regie er een Graphic van klaar (`Graphic::Eigen`): met de invulvelden die het Sjabloon vraagt (elke Tekst of Getal met als bron een invulveld), en een set en een Partij als een Blok die nodig heeft (Zetelbalk, Zetels, Partijlogo, partijnaam). Een eigen Sjabloon dat klaarstaat of in een Preset zit, mag niet weg.
