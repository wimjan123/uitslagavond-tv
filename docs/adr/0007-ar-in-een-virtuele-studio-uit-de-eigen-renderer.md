# AR in een virtuele studio uit de eigen Renderer

De AR-beelden tekent de Renderer zelf, in een derde wereld naast de Zaal en de Kaart: de Studio. Een Studiopakket levert die als vaste camerastanden met elk een beeld en een dieptekaart. De shader zet elk punt van dat beeld op zijn echte afstand, zodat mensen en glazen het AR-paneel vanzelf afdekken. De camerastanden zijn gewone Standpunten en het paneel is een eigen laag, dus Zet klaar, Take, Fade, Knippen en Uit beeld werken zoals overal.

## Considered Options

- **Unreal Engine live laten meelopen met de server.** Afgewezen voor nu: de Renderer heeft de Kaart, de cijfers en de Stijl al. Een tweede engine moet die allemaal volgen, vraagt 5 tot 8 GB geheugen extra en had uitschieters boven 20 ms per beeld.
- **De studio als 3D-model in de Renderer.** Afgewezen voor nu: dan kan de camera ook rijden, maar het licht moet gebakken worden en het beeld wordt minder echt dan een render vooraf.
- **De AR over een plat beeld leggen met een masker per camera.** Afgewezen: een masker geldt voor één plek van het paneel, een dieptekaart voor elke plek.

## Consequences

- De camera kan in de Studio draaien en zoomen, maar niet van zijn plek. De server bewaakt dat (`ar::op_statief`), ook met de gamepad.
- Voor een echte uitzending moet er nog bij: de stand van de echte camera uit een trackingsysteem in plaats van een Standpunt, en het paneel met transparantie naar de mixer in plaats van over een studiobeeld.
- Zonder Studiopakket is er geen Studio en verandert er niets.
