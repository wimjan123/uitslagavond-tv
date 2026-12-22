# Tracking op beeld, in de Renderer zelf

Bij een camera met bewegend beeld rekent de Renderer uit het beeld zelf uit waar de camera staat. De studio hoeft daar niets voor aan te sluiten: één schoon camerabeeld is genoeg. De tracker (`crates/tracking`) vergelijkt elk beeld met één referentie van de studio, zoekt een paar honderd herkenbare punten terug en lost daaruit draaiing, zoom en eventueel plaats op.

Dit is een uitzondering op [ADR 0002](0002-server-rekent-de-camera-uit.md). Een echte camera wordt niet door de server gestuurd, en de stand moet bij precies hetzelfde beeld horen als de AR erop. Daarom gaan beeld en stand samen door de Renderer. De server krijgt alleen de status, voor het dashboard.

## Considered Options

- **Sensoren op de camera of het statief** (zoals FreeD). Nauwkeurig en ongevoelig voor wat er in beeld gebeurt, maar de studio moet ze hebben, aansluiten en ijken. Blijft mogelijk: het levert dezelfde stand op een andere manier.
- **Een gekocht pakket voor tracking op beeld.** Het vangnet als dit in de echte studio niet goed genoeg blijkt.
- **Van beeld naar beeld volgen.** Afgewezen: elke kleine fout telt op en het paneel drijft weg. Vergelijken met een vaste referentie doet dat niet.
- **De OpenCV-bibliotheek.** Afgewezen: een zware afhankelijkheid voor twee stappen die in Rust een paar honderd regels zijn.

## Consequences

- **Liever geen AR dan verkeerde AR.** Na een knip of als er te weinig punten passen, is het paneel meteen weg. Bij een paar slechte beelden (tot 8) gaat het door op de laatste beweging.
- Punten die op meer plekken lijken, zoals rijen lampjes, tellen niet mee als de tracker de camera nog moet vinden.
- Elke echte camera heeft een referentie nodig: één beeld, met een model van het decor eronder. Verandert het decor, dan moet die opnieuw.
- Een video heeft geen diepte. Het paneel staat daar altijd vóór de mensen; zet het dus op een vrije plek. Mensen live uitknippen kan later.
- Lensvervorming en bewegingsonscherpte zitten nog niet in het model.
- Een camera die klaarstaat draait in de Ether al mee, zodat hij er bij Take meteen is.
