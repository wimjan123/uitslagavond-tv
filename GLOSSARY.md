# uitslagavond-tv

Live tv-graphics voor de Tweede Kamer, de Eerste Kamer en Provinciale Staten: een 3D-plenaire zaal en een kaart van Nederland, bediend door regie en presentator tijdens een uitzending.

## Zaal, kaart en zetels

**Zaal**:
De 3D-weergave van een plenaire zaal: de Tweede Kamer (150 Stoelen) of de Eerste Kamer (75 Stoelen). Provinciale Staten hebben geen eigen 3D-Zaal.
_Avoid_: Kamer (dubbelzinnig met het instituut), plenair model

**Kaart**:
De weergave van Nederland met de 12 Provincies en hun gemeenten, als tweede wereld naast de Zaal waar de camera op kan inzoomen.
_Avoid_: landkaart, map, Nederlandkaart

**Studio**:
De virtuele studio in Provinciale Staten, als derde wereld naast de Zaal en de Kaart: vaste camerastanden uit een Studiopakket, elk met een beeld en zijn diepte. Een oefenplek voor AR zonder echte studio.
_Avoid_: decor, set (dat zijn cijfers), virtuele zaal

**Bewegende camera**:
Een camera in de Studio met bewegend beeld: nu een opname uit het Studiopakket, later een echte camera. De Tracking bepaalt uit het beeld waar hij staat.
_Avoid_: feed (buiten de code), livecamera

**Tracking**:
Uit het beeld van een Bewegende camera uitrekenen waar hij staat, hoe hij kijkt en hoe ver hij inzoomt, door herkenbare punten van de Studio terug te zoeken. Ligt de Tracking niet vast, dan is het AR-paneel weg.
_Avoid_: volgen (dat is de Stand volgen), matchmoving

**Ledwand**:
De wand achter de Presentator in de Studio. Bij een Podiumbeeld zet de Renderer er de titel of de kaart op; de Regie kan er ook zelf de zetels van de Eerste Kamer op zetten. Iets anders dan de Videowand, die een eigen Renderer en aanraking heeft.
_Avoid_: scherm, videowand

**AR-paneel**:
De glazen plaat op de tafel in de Studio met de Kaart, één Provincie, de Eerste Kamer of het Kabinet, die met Take uit de tafel komt en met Uit beeld weer wegzakt. Wat ervoor staat, dekt het af. Volgt steeds de laatste cijfers.
_Avoid_: hologram, AR-graphic (het is geen Graphic)

**Podiumbeeld**:
Dezelfde inhoud als op het AR-paneel, maar dan met de hele Studio en één boodschap per beeld. De Ledwand spreekt die uit, het glas vóór de tafel laat haar zien, een poster op de zijpanelen of op het grote scherm vooraan toont de Partij waar het om gaat, en de klokstreepjes op de vloer tellen de Zetels of de Provincies. Wat voor de tafel staat, blijft onder het tafelblad, zodat iedereen aan tafel in beeld blijft. Welke camera's hem tonen, staat in het Studiopakket.

**Volledig beeld**:
Dezelfde inhoud als op het AR-paneel, maar dan beeldvullend op de Kaart. De Regie wisselt met één knop; het land vliegt dan van de tafel, of bij een Podiumbeeld van het glas of uit de Ledwand, naar zijn plek op de Kaart, of terug.
_Avoid_: fullscreen, uitvergroten

**Stoel**:
Eén fysieke zitplek in een Zaal (een losse stoel in de Tweede Kamer, of een halve bank dan wel de voorzittersstoel in de Eerste Kamer) met een vaste positie.
_Avoid_: zitplaats

**Zetel**:
Een politieke positie in de Tweede Kamer (150), de Eerste Kamer (75) of Provinciale Staten van een Provincie (39 tot en met 55), toegekend aan een Partij. In een Zaal staat een Zetel op een Stoel; bij Provinciale Staten wordt hij in 2D-graphics getoond.
_Avoid_: seat, stoel (als politieke eenheid)

**Meerderheid**:
Meer dan de helft van de Zetels (het kleinste gehele aantal Zetels boven de helft): 76 van 150 in de Tweede Kamer, 38 van 75 in de Eerste Kamer en 20 tot en met 28 per Provincie (bij 39 tot en met 55 Zetels).
_Avoid_: kiesdrempel, meerderheidsgrens (los)

**Kleurovergang**:
De manier waarop de Stoelen van kleur wisselen: als Golf, van links naar rechts, door Vervagen, alle Stoelen tegelijk, of als Opbouw.
_Avoid_: fade, animatie (voor de Stoelen)

**Opbouw**:
Een Kleurovergang die één Partij tegelijk haar kleur geeft, de grootste eerst, terwijl een groot label op de vloer haar Zetels en naam toont. Hoe de Stoelen van één Partij hun kleur krijgen, is de Opbouwwijze: samen, van links naar rechts (Vullen) of Stoel voor Stoel (Vloeiend). Elke Partij houdt daarna haar kleur, zodat de uitslag groeit; een Partij met meer Zetels krijgt meer tijd. Daarna staan alle Partijen als kaartjes op één rij, in dezelfde volgorde als hun Stoelen van links naar rechts. Alleen bij Toon van een Sjabloon dat hem kiest, zoals de Zetelverdeling; Bijwerken gaat als Golf. Opbouw overslaan kleurt de rest meteen.
_Avoid_: onthulling (dat is de vaste Camerarit), aftellen, Opbouwen (dat is een animatie van een Blok)

**Kleur uit**:
Een Opdracht die de Stoelen in de Ether direct hun eigen oorspronkelijke kleur teruggeeft, los van de Graphic. De volgende Graphic die de Stoelen kleurt, zet de kleuren weer aan.
_Avoid_: stoelen uit, reset

**Kleurkracht**:
Hoe sterk gekleurde Stoelen opvallen: hoe hoger, hoe voller de kleur van de Stoelen en hoe donkerder de rest van de Zaal eromheen.
_Avoid_: intensiteit, contrast

**Stoelbeeld**:
Een losse kleuring van de Stoelen in de Zaal — uit verkiezingscijfers, één of meer Partijen, een Coalitie, een Stemming of losse Stoelen — met eigen Kleurovergang en Kleurkracht, zonder 2D-Graphic eroverheen.
_Avoid_: stoelstand, stoelgraphic, zaalkleuring

**Kaartbeeld**:
Een losse kleuring van de Provincies en gemeenten op de Kaart (grootste Partij, sterkte van één Partij, winst en verlies, of binnen/nog niet binnen) inclusief kaartlegenda en labels, als tegenhanger van Stoelbeeld zonder 2D-Graphic eroverheen.
_Avoid_: kaartkleuring, kaartstand, kaartgraphic

**Stoelenplan**:
De koppeling van Kamerleden aan Stoelen zoals de Kamer zelf de plekken in de echte zaal toewijst. Een Stoel krijgt de kleur van de Fractie van het Kamerlid dat er zit. Toont alleen de Kamer die nu zit: na een verkiezing is dat de oude Kamer tot de nieuwe beëdigd is.
_Avoid_: Zaalindeling, plattegrond, zitplan

**Overig**:
Alle Zetels van een set die een Zetelbalk of Uitslag per Partij niet per Partij toont, samen in één deel achteraan. De Regie kiest of een Graphic alle Partijen toont of de grootste zoveel plus overig.
_Avoid_: rest, anderen

**Partij**:
Een politieke partij als één vaste identiteit (naam, kleur en logo) die kan meedoen in de Tweede Kamer, de Eerste Kamer en/of een of meer Provincies. Een regionale Partij doet alleen in haar eigen Provincie mee; OPNL is in de Eerste Kamer een eigen Partij, en een gezamenlijke provinciale lijst (zoals ChristenUnie-SGP) is ook een eigen Partij. Verkiezingscijfers gaan per Partij.
_Avoid_: lijst, Fractie (als het om de verkiezing gaat)

**Voorganger**:
Een Partij uit een eerdere verkiezing waarmee de winst en het verlies van een latere Partij worden vergeleken, zoals bij een nieuwe naam of een fusie. Een Voorganger telt alleen mee in een onderdeel (Tweede Kamer, Eerste Kamer of Provincie) waar de opvolger ook meedoet.
_Avoid_: oude partij, rechtsvoorganger

**Vergelijkingsset**:
De set verkiezingscijfers waartegen winst en verlies wordt berekend, ingesteld per onderdeel (Tweede Kamer, Eerste Kamer of één Provincie; standaard de vorige verkiezing). De Regie kan in een Graphic over winst en verlies een andere set van datzelfde onderdeel kiezen, waaronder optionele oudere historische uitslagen. Een Partij die in de vergelijkingsset Zetels had en nu niet meer, staat daar met "-N" en "nu 0"; in de Zaal en de zetelgraphics niet.
_Avoid_: referentieset, vorige uitslag

**Fractie**:
De groep leden van dezelfde Partij (of afsplitsing) in de Tweede Kamer, de Eerste Kamer of Provinciale Staten. In de Tweede Kamer stemt een Fractie bij een Stemming meestal als geheel. Een Fractie zonder lijst is afgesplitst en heeft geen eigen Partij.
_Avoid_: Partij (als het om de groep leden in de Kamer of Provinciale Staten gaat)

**Kamerlid**:
Een persoon die een Zetel in de Tweede Kamer bezet, met naam en foto.
_Avoid_: parlementariër, lid

**Uitslagindeling**:
De koppeling van Zetels aan Stoelen voor verkiezingscijfers en voor de Coalitiebouwer. De sorteervolgorde van de Partijen is instelbaar tussen één gedeelde vaste volgorde van links naar rechts en van groot naar klein (bij gelijke stand de vaste volgorde). In de Tweede Kamer vormt elke Partij één blok van voor tot achter; de Zetelverdeling zet de Partijen standaard van groot naar klein, zodat haar Opbouw van links naar rechts loopt. In de Eerste Kamer lopen de Partijen in een U-boog: per positie vier rijen diep van het middenpad naar de wand, links vanaf de Voorzitter naar de regering (38 Stoelen, gelijk aan de Meerderheid), overstekend en rechts terug naar de Voorzitter (36 Stoelen), met de voorzittersstoel als 75e Stoel; bij de Zetelverdeling staan de Partijen ook hier standaard van groot naar klein langs dezelfde boog. Tussen de beëdiging en een nieuw Stoelenplan geldt de Uitslagindeling in de Tweede Kamer ook voor de Stemmingen, met elke Fractie als één blok (bij een hoofdelijke stemming staan de Kamerleden voorlopig in hun blok op volgorde van de kieslijst).
_Avoid_: halfrond, hemicycle

## Provincies en Eerste Kamer

**Provincie**:
Een van de twaalf Nederlandse provincies, elk met eigen Provinciale Staten (39 tot en met 55 Zetels) en een eigen Stemwaarde.
_Avoid_: regio, gewest

**Provinciale Staten**:
De volksvertegenwoordiging van één Provincie, die samen met de Kiescolleges de Eerste Kamer kiest.
_Avoid_: Staten (los), Statenzaal, Statenzetel, Statenfractie

**Kiescollege**:
Een gekozen college dat naast Provinciale Staten meestemt voor de Eerste Kamer: de drie van Caribisch Nederland (Bonaire, Sint Eustatius, Saba) en het Kiescollege voor niet-ingezetenen.
_Avoid_: kieskring

**Stemwaarde**:
Het gewicht waarmee één stem van een lid van Provinciale Staten of een Kiescollege meetelt bij de verkiezing van de Eerste Kamer.
_Avoid_: weegfactor, stemgewicht

**Doorrekening**:
De schatting op de Uitslagavond van de Zetels per Partij in de Eerste Kamer, die het systeem zelf uitrekent uit de Zetels van Provinciale Staten in alle 12 Provincies en hun Stemwaarden. Aanname: elk lid stemt op de eigen Partij, een regionale Partij op OPNL. De Kiescolleges tellen niet mee, behalve het Kiescollege voor niet-ingezetenen zodra zijn uitslag er is. Zolang een Provincie geen cijfers heeft, is er geen Doorrekening. Staan twee Partijen gelijk om de laatste Zetel, dan blijft die Zetel onbeslist. Een exitpoll of prognose voor de Eerste Kamer van buiten is geen Doorrekening maar gewone verkiezingscijfers.
In beeld heet de Doorrekening Prognose Eerste Kamer; in de code en deze woordenlijst blijft het Doorrekening.
_Avoid_: omrekening, projectie

**Duiding**:
Een Graphic die de Doorrekening uitlegt met rijen en balken: wie de laatste zetel krijgt, met welke Partij het Kabinet een Meerderheid haalt, hoe zwaar elke Provincie telt, en op welke cijfers de Doorrekening steunt.
_Avoid_: analyse, uitlegkaart

## Uitzending

**Regie**:
De bedieners in de regiekamer die het beeld sturen en de cijfers invoeren.
_Avoid_: operator, control room

**Uitzending**, **AR**, **Redactie**, **Voorbereiden**:
De schermen van het dashboard: live werken in volledig beeld, live werken op de tafel in de Studio, cijfers invullen, en al het andere gereedschap. Redactie is ook de groep mensen die de cijfers invult.
_Avoid_: regiescherm, tab, rol

**Presentator**:
De persoon in beeld die tijdens de uitzending eenvoudige acties start.
_Avoid_: host, anchor

**Werkplek**:
Een apparaat met een eigen naam waarop iemand het systeem bedient: een laptop van de Regie of de tablet van de Presentator. Op een Werkplek van de Regie kan iemand alles; wie wat doet is een afspraak tussen de mensen.
_Avoid_: client, station, rol

**Uitzendmodus**:
De keuze die vóór de uitzending in het dashboard vastligt voor welke verkiezing het systeem draait: Tweede Kamer of Provinciale Staten (landelijke uitzending met de Eerste Kamer en live inzoomen op de 12 Provincies). Wisselen kan alleen als er niets in de Ether staat.
_Avoid_: verkiezingscontext, niveau, modus (los)

**Uitslagavond**:
Een uitzending rond een Tweede Kamer- of Provinciale Statenverkiezing (inclusief Eerste Kamer), van prognose tot uitslag.
_Avoid_: verkiezingsavond

**Stand**:
Alles wat op een moment vastligt over de uitzending: de cijfers, voor zowel het Voorbeeld als de Ether de drie lagen (camera met Standpunt, Camerarit of Vrije camera, Stoelbeeld of Kaartbeeld, en Graphic) plus de gekozen overgang, en een eigen onderdeel voor het beeld en de vergrendeling van de Videowand.
_Avoid_: status, state, toestand

**Overvloeien**:
Een overgang bij Toon of een camerawissel waarbij het huidige beeld in de Ether zacht vervaagt naar het nieuwe beeld, naast Bewegen (3D-vlucht) en Knippen (directe snede). In de UI heet dit Fade.
_Avoid_: crossfade, dissolve (buiten de UI)

**Opdracht**:
Eén handeling van de Regie, de Presentator, een knop of de Videowand die de Stand verandert, zoals een Graphic klaarzetten of tonen.
In de UI heet Toon Take (de vakterm); Bijwerken en Uit beeld heten daar ook zo. Klaarzetten heet overal Zet klaar.
_Avoid_: commando, actie, event

**Ether**:
Het beeld dat de uitzending in gaat.
In de UI van het dashboard en de tablet heet dit Live (de vakterm), en de Renderer ervan Live-renderer; in de code en deze woordenlijst blijft het Ether.
_Avoid_: program, PGM, uitvoer

**Reserve**:
Een tweede beeld dat precies de Stand van de Ether volgt, zodat de Regie bij een storing kan overschakelen.
In de UI heet de Renderer ervan Reserve-renderer.
_Avoid_: backup, fallback

**Renderer**:
Het programma dat één beeld tekent en daarbij de Stand volgt: de Ether, de Reserve, de Videowand of het Voorbeeld.
_Avoid_: renderprogramma, engine, beeldmotor

**Videowand**:
Een groot aanraakscherm in de studio met een eigen beeld, los van de Ether, waarop de Presentator direct Partijen, Kamerleden en Provincies aantikt. De Regie kan meekijken, beeld sturen en aanraking tijdelijk vergrendelen.
_Avoid_: touchscreen, touchwall

**Voorbeeld**:
Het gedeelde beeld in het regie-dashboard dat laat zien wat er klaarstaat (Graphic, Stoelbeeld en/of Standpunt of Camerarit), voordat het live gaat.
In het scherm Uitzending heet dit Volgende, in Voorbereiden en op de tablet Preview (de vakterm), en de Renderer ervan Preview-renderer; in de code en deze woordenlijst blijft het Voorbeeld.
_Avoid_: preview, PVW (buiten de UI)

**Conceptbeeld**:
Het persoonlijke proefbeeld van de Preview-renderer dat één Werkplek ziet tijdens het invullen van een Graphic of het bewerken van een Sjabloon, zonder het gedeelde Voorbeeld te overschrijven.
_Avoid_: draft, lokale preview, schets

**Miniatuur**:
Het kleine, echte beeld bij een keuze op het dashboard: wat er klaarstaat als je haar kiest, op een lege Zaal of Kaart. Getekend door de Renderer en altijd met de cijfers van nu. Zonder Renderer staat er een schets.
_Avoid_: thumbnail, icoon, voorbeeld

**Filmstrook**:
De Miniatuur van een camerabeweging: beelden langs de hele beweging, die het dashboard in vier seconden afspeelt.
_Avoid_: animatie, preview

**Inspectorconcept**:
Wat er bij één Werkplek in de Inspector van Voorbereiden openstaat: een Preset of een nieuwe Graphic met de wijzigingen die nog niet zijn bewaard of klaargezet. Het is de invoer, geen beeld: dat is het Conceptbeeld.
_Avoid_: concept (los gebruikt), draft

**Kabinet**:
De lijst Partijen die samen de zittende regering vormen, door de Regie vastgelegd voor de uitzending. Dient in de Uitzendmodus Provinciale Staten als startselectie in de Coalitiebouwer en om de kabinetsstand in de Eerste en Tweede Kamer samen te tonen.
_Avoid_: regeringspartijen, vaste coalitie

**Kabinetsteller**:
Een Blok dat de Zetels van het Kabinet telt in de Eerste Kamer richting 38 en in de zittende Tweede Kamer richting 76, in twee formaten: Klein (rechtsboven, aan te zetten op een Eerste Kamer-Zetelverdeling of -Zetelbalk) en Groot (onderin de Kabinetsstand, met het verschil tegen de vergelijkingsset). Telt anders dan de Coalitiebouwer altijd het vastgelegde Kabinet, niet de selectie van de Regie.
_Avoid_: kabinetsmeter, coalitieteller

**Kabinetsstand**:
Het vaste Sjabloon voor de Eerste Kamer dat het Kabinet als één blok links in de Zaal laat oplichten, met de lijn bij 38 op de vloer en onderin de grote Kabinetsteller.
_Avoid_: kabinetsgraphic

**Coalitiebouwer**:
Een onderdeel waarin Partijen worden samengevoegd tegen de Meerderheid: in de Tweede Kamer om een coalitie te vormen richting 76 Zetels, en in de Eerste Kamer om een meerderheid voor wetten op te tellen richting 38 Zetels (geen eigen coalitie). Niet gebruikt voor Provinciale Staten. In de Uitzendmodus Provinciale Staten start de selectie met het Kabinet (vrij aan en uit te vinken) en telt de zittende Tweede Kamer direct mee richting 76 naast 38 in de Eerste Kamer, met één keuze per Partij (via Voorganger ook bij een naamswijziging tussen beide Kamers). Twee Sjablonen: Coalitie in de Zaal (de gekozen Partijen als één blok links in de Uitslagindeling, de rest donker, met een lijn bij de Meerderheid; bij Provinciale Staten met een compacte Tweede Kamer-teller erbij) en de Coalitiebalk (een gestapelde balk met een streep bij de Meerderheid; bij Provinciale Staten twee balken boven elkaar voor Eerste en Tweede Kamer). Werkt met elke peiling, exitpoll, prognose, tussenstand, uitslag of Doorrekening, ook met de Zetels van de huidige Kamer. Uitzondering op Bijwerken: elke Partij die erbij komt of eraf gaat, werkt direct bij, ook in de Ether.
In de Uitzendmodus Provinciale Staten heet dit in beeld en in de UI Meerderheidsbouwer (met de kop Meerderheid); in de code en deze woordenlijst blijft het Coalitiebouwer.
_Avoid_: coalitietool, formatiespel, steunpartijen

**Sjabloon**:
Een vorm voor een graphic, opgebouwd uit Blokken, met invulvelden, zoals de Zetelbalk. Een vast Sjabloon komt mee met het systeem; een eigen Sjabloon maakt de omroep zelf in de vormgevingstab. Beide zijn op dezelfde manier aan te passen.
_Avoid_: template, layout

**Blok**:
Een onderdeel van een Sjabloon met een eigen plek, grootte, bron en kant-en-klare animatie, zoals Tekst, Getal, Partijlogo of Zetelbalk.
_Avoid_: element, laag, widget

**Glasplaten**:
Een Blok met glazen plaatjes die bij het begin tuimelend de diepte in komen en daarna langzaam doordraaien, achter de andere Blokken.
_Avoid_: scherven, blokjes, confetti

**Stijl**:
De kleuren, lettertypes, het programmalogo en de snelheid van het tv-programma. Blokken nemen die over, tenzij een Blok een eigen kleur of lettertype krijgt.
_Avoid_: thema, huisstijl, look

**Naambalk**:
Een Vlak dat zo breed is als de tekst erin, met een kop en een regel eronder, zoals de naam en functie van een gast in een nieuwsprogramma. De Titelkaart is een naambalk.
_Avoid_: lower third, ondertitel, banner

**Graphic**:
Een Sjabloon dat met gegevens is ingevuld en klaar is om te tonen.
_Avoid_: item, element

**Persoonskaart**:
Een Sjabloon dat één persoon toont: een Kamerlid, of iemand die de Regie zelf toevoegt, zoals een lijsttrekker die nog geen Kamerlid is. Alleen bij een Kamerlid met een Stoel licht die Stoel op.
_Avoid_: Kamerlid-kaart, naamkaart

**Preset**:
Een opgeslagen combinatie van een Graphic, een Stoelbeeld of Kaartbeeld en/of een Standpunt of Camerarit die de Regie met één klik klaarzet, met de gegevens zoals ze waren bij het opslaan.
_Avoid_: knop, favoriet (en nooit voor een camerapositie: dat is een Standpunt)

**Favoriet**:
Hoe een Preset heet op de schermen Uitzending en AR. Elk van die schermen heeft zijn eigen negen, op de cijfertoetsen. Een favoriet die met het sterretje is bewaard, krijgt bij elke klik de nieuwste cijfers; een Preset uit Voorbereiden houdt de cijfers van het bewaren.

**Provincierondje**:
De Provincies met hun uitslag één voor één vanzelf in de Ether, in een volgorde en een tempo die de Regie kiest, in volledig beeld of op het AR-paneel. Neemt de Regie het over, zoals met Toon, dan stopt het.
_Avoid_: carrousel, slideshow, autoplay

**Standpunt**:
Een vooraf vastgelegde camerapositie in de Zaal of boven de Kaart, waar de camera vloeiend naartoe beweegt.
_Avoid_: preset, shot

**Cameradoel**:
Waar een camera heen gaat: een Standpunt, een Camerarit, een beweging naar een Partij, een Stoel of door de Zaal, of Camera blijft staan. Overal waar je een camera kiest, kies je een Cameradoel. Een beweging naar een Partij of Stoel krijgt haar plek van een Graphic.
_Avoid_: camerasleutel (dat is alleen de tekst waarmee het doel reist)

**Totaal boven het paneel**:
Een vast shot van alle Stoelen van hoog achter de Voorzitter, zoals Standpunt A maar steiler, zodat de Stoelen boven een paneel onderin staan. Sjablonen met zo'n paneel kiezen het; je kiest het overal waar je een Standpunt kiest.
_Avoid_: paneelstandpunt

**Camerarit**:
Een opgenomen camerabeweging door de Zaal met een begin en een eind, die je overal kiest waar je ook een Standpunt kiest. Een vaste Camerarit komt mee met het systeem, net als de vaste Standpunten, en kan terug naar zijn standaard; een eigen Camerarit neemt de Regie zelf op.
_Avoid_: camerapad, animatie, move

**Aanschuiven**:
Een camerabeweging die langzaam naar het blok Stoelen van de gekozen Partij van de Graphic schuift. Anders dan een Camerarit is hij niet opgenomen: waar hij heen gaat, hangt af van de uitslag.
_Avoid_: inzoomen, push-in

**Vrije camera**:
Een camera die de Regie live met de hand door de Zaal stuurt.
_Avoid_: free cam, fly-through

**Oefenen**:
Een stand van de Vrije camera waarin de gamepad alleen de camera van het Voorbeeld stuurt en de Ether blijft staan.
_Avoid_: repetitie, rehearsal, proefmodus

**Stemming**:
Een stemming in de Tweede Kamer over een motie, amendement of wetsvoorstel, getoond als voor en tegen per Zetel.
_Avoid_: vote, verkiezing

**Stemmingslijst**:
De lijst van alle Stemmingen van één dag, die het systeem 's ochtends inleest. De Regie vinkt erin aan welke Stemmingen in de uitzending komen.
_Avoid_: agenda, draaiboek

**Afwijkende stem**:
De stem van een Kamerlid dat anders stemt dan zijn Fractie. Alleen de Stoel van dat Kamerlid krijgt de andere kleur.
_Avoid_: dissident, verdeelde fractie
