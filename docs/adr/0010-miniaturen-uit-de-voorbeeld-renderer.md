# Miniaturen uit de Voorbeeld-renderer, met een sleutel uit de inhoud

Het dashboard toont bij elke keuze (een Preset, een Graphic, een Kaartbeeld, een AR-beeld of een camera) een echt beeld uit de Renderer. Dat is een Miniatuur. De Renderer met rol Voorbeeld tekent haar op de videokaart die hij al heeft, in de momenten dat zijn eigen beeld stilstaat. Er draait geen extra Renderer.

Een Werkplek meldt welke Opdrachten er achter haar keuzes zitten. De server voert zo'n Opdracht uit op een kopie van de Stand met een lege Ether (`Stand::miniatuur` in `crates/gedeeld/src/miniatuur.rs`) en maakt van alles wat dan te zien is een sleutel. Onder die sleutel staat het beeld op schijf, in `data/miniaturen/`. De Renderer rekent de sleutel na met zijn eigen Stand en tekent alleen als die klopt.

Zo kan een beeld met oude cijfers nooit bij de keuze van nu staan: andere cijfers geven een andere sleutel. Het dashboard maakt een oud beeld onleesbaar tot het nieuwe er is, en valt na twaalf seconden terug op een schets met de cijfers van nu.

## Considered Options

- **Het Voorbeeld fotograferen als de Regie iets klaarzet.** Kost niets extra, maar een keuze die nog nooit klaarstond heeft dan geen beeld, en na nieuwe cijfers kloppen alle foto's niet meer.
- **Een extra Renderer voor de Miniaturen.** Afgewezen: de Zaal staat dan nog een keer in het geheugen van de videokaart, voor werk van een paar seconden.
- **De Ether of het Voorbeeld van dat moment als ondergrond.** Afgewezen: elke Miniatuur zou dan bij elke Take veranderen.
- **Alleen schetsen, zoals eerst.** Blijven het vangnet zonder Renderer.

## Consequences

- Een Miniatuur van de Zaal kost ongeveer 0,35 seconde, een Filmstrook van een beweging ongeveer 2,4 seconden (RTX 3080). Beweegt het Voorbeeld, bijvoorbeeld omdat het een rit in de Ether volgt, dan wachten ze.
- De sleutel telt bij twijfel iets mee. Dan wordt een beeld een keer te veel getekend, nooit te weinig. Komt er een veld bij de Stand dat je in beeld ziet, laat het dan in `miniatuursleutel` staan.
- Een nieuwe versie van de software maakt alle Miniaturen opnieuw, want de vormgeving kan veranderd zijn.
- Een Bewegende camera heeft geen Miniatuur: dat beeld is elke keer anders.
- De server bewaart er 800. Wat op een dashboard staat, blijft altijd.
