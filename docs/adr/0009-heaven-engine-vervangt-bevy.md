# De Renderer op heaven-engine vervangt die op Bevy

De Renderer op heaven-engine komt in de plaats van de Renderer op Bevy. Na de verkiezingen van 17 maart 2027 blijven ze niet naast elkaar bestaan. Besloten door William op 27 december 2026.

De overstap is gedaan: `crates/renderer` is de Renderer op heaven-engine, en Bevy en het vooraf bakken van het licht in Blender zijn weg.

## Considered Options

- **Het rekenwerk van beide Renderers in één gedeelde module.** Op 27 december 2026 stonden 193 functies letterlijk in beide, zoals de Kleurgolf en het vrijstaand maken van portretten. Afgewezen: de dubbele code verdwijnt vanzelf met Bevy.

## Consequences

- De Renderer heeft een videokaart met Vulkan 1.3, ray queries en mesh shaders nodig. Software-Vulkan werkt niet meer, dus de beeldproeven draaien niet in CI maar op een eigen machine en vóór elk pakket.
- De Renderer leest zijn shaders van schijf en vertaalt ze met Slang. Het pakket voor de studio neemt de shaders, de kleurtabellen en de compiler mee.
- Een Zaal voor de oude Renderer werkt niet meer: maak hem opnieuw met `zaal/maak.sh`.
