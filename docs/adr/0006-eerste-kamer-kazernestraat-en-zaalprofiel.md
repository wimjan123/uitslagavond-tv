# Eerste Kamerzaal aan de Kazernestraat met 74 bankplekken plus voorzittersstoel en een zaalprofiel per Zaal

Het 3D-model van de Eerste Kamer (`3d/eerste-kamer` in de privé-repo `wimjan123/blender-kit`) toont de tijdelijke plenaire zaal aan de Kazernestraat 52, omdat de Eerste Kamer daar in maart 2027 vergadert en het Binnenhof pas in de zomer van 2031 wordt opgeleverd. Het model blijft fysiek getrouw met 74 halve banken (38 links, 36 rechts) plus de voorzittersstoel als 75e Stoel, zodat alle 75 Zetels zichtbaar kleuren en de Meerderheid van 38 exact klopt. Alle zaalspecifieke gegevens verhuizen uit de Rust-code en exportscripts naar een generiek zaalprofiel (`zaal.json`) naast `zaal.glb`, zodat zowel de Tweede als de Eerste Kamer uit dezelfde software draait.

## Considered Options

- **Historische zaal aan het Binnenhof.** Afgewezen: visueel herkenbaarder en vrijer gedocumenteerd met CC0-foto's, maar in maart 2027 niet de echte vergaderzaal van de Eerste Kamer.
- **75 gelijke bankplekken met een neutrale voorzittersstoel.** Afgewezen: voorkomt dat een partij op de voorzittersstoel valt, maar vereist een niet-bestaande extra bankplek aan de rechterkant en wijkt daarmee af van de werkelijke opstelling van de Eerste Kamer.
- **Standpunt A vanaf achter de regering richting Voorzitter.** Afgewezen: toont de voorzittersstoel frontaal, maar plaatst het kleurige kunstwerk van Navid Nuur achter de Voorzitter direct achter de gekleurde Stoelen, wat concurreert met de partijkleuren.
- **Vaste Tweede Kamer- en Eerste Kamer-constanten in de code.** Afgewezen: aantallen Stoelen (150 vs 75), Meerderheid (76 vs 38), stoelvolgorde, basiskleuren, schilgrenzen, vliegruimte en standaard-Standpunten verschillen per Zaal en horen bij het geëxporteerde zaalpakket in plaats van losse `if`-takken door server, Renderer en exportscripts.

## Consequences

- `zaal/maak.sh` genereert naast `zaal.glb` een `zaal.json` (zaalprofiel) met stoelaantal, Meerderheid, stoelvolgorde, materiaalkleuren en afwerking, schilgrenzen voor de virtuele studio ([ADR 0004](0004-totaal-vanaf-voorzitter-staat-in-een-studio-buiten-de-zaal.md)), vliegruimte en standaard-Standpunten en -Cameraritten.
- `zaal-model.sh` in `wimjan123/uitslagavond-stijl-nvdd` kiest per zaalnaam (`tweede-kamer` of `eerste-kamer`) de gepinde commit en map in `wimjan123/blender-kit`.
- Op de banken kleuren alleen de zitting en rugleuning van elke halve bank (tafels en armleuningen blijven neutraal; bij `Kleur uit` terug naar saliegroen); op de 75e Stoel kleurt de bekleding van de voorzittersstoel.
- De Uitslagindeling vult in een U-boog: links vanaf de Voorzitter naar de regering (38 Stoelen, gelijk aan de Meerderheid), overstekend en rechts terug naar de Voorzitter (36 Stoelen), met de voorzittersstoel als 75e Stoel. De meerderheidslijn in de Coalitiebouwer valt daarmee precies tussen de linker- en rechterbank.
- De Eerste Kamer krijgt dezelfde 6 vaste Standpunten (A, S, D, F, G, H) plus Totaal boven het paneel en dezelfde 6 vaste Cameraritten (Q, W, E, T, Y, U), aangepast aan de rechthoekige zaal. Standpunt A staat in de virtuele studio achter de Voorzitter, ver genoeg terug zodat de voorzittersstoel als 75e Stoel mee in beeld blijft.
- Omdat de Kazernestraat-zaal veel lichter is dan de Tweede Kamer, ondersteunt het zaalprofiel sterker dimmen van de omgeving bij hogere Kleurkracht, zodat ook lichte partijkleuren goed afsteken.
