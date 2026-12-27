# De Renderer op heaven-engine vervangt die op Bevy

De Renderer op heaven-engine (`crates/renderer-heaven`) komt in de plaats van de Renderer op Bevy (`crates/renderer`). Na de verkiezingen van 17 maart 2027 blijven ze niet naast elkaar bestaan. Tot de overstap draait de uitzending op Bevy. Besloten door William op 27 december 2026.

## Considered Options

- **Het rekenwerk van beide Renderers in één gedeelde module.** Op 27 december 2026 stonden 193 functies letterlijk in beide, zoals de Kleurgolf en het vrijstaand maken van portretten. Afgewezen: de dubbele code verdwijnt vanzelf met Bevy.

## Consequences

- Dubbele code in de twee Renderers is tijdelijk en geaccepteerd. Een wijziging aan het beeld die vóór de overstap in de uitzending moet, komt in beide.
- Een nieuwe module in `crates/gedeeld` hoeft alleen door de Renderer op heaven-engine gebruikt te worden.
- Wanneer Bevy precies weggaat, is nog niet afgesproken.
