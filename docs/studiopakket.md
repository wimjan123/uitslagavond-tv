# Studiopakket

Een Studiopakket is een map met een virtuele studio waarin de Renderer AR-beelden zet. De server leest er de camerastanden uit, de Renderer ook de beelden. Geef beide dezelfde map: `--studio <map>` of `UITSLAGAVOND_STUDIO`.

De map bevat `studio.json` en per camerastand twee bestanden:

- **Beeld**: JPEG of PNG in 16:9, zoals de camera het ziet.
- **Diepte**: PNG met 16 bits grijs en dezelfde verhouding. Elke waarde maal `diepte_stap_m` is de afstand in meter langs de kijkrichting (dus niet langs de straal). 0 is achtergrond.

```json
{
  "naam": "Virtuele studio",
  "diepte_stap_m": 0.00025,
  "plek": { "positie": [-0.44, 1.25, 0.1], "breedte": 0.8 },
  "standen": [
    {
      "nummer": 6,
      "naam": "Tafel rechts",
      "beeld": "06.jpg",
      "diepte": "06-diepte.png",
      "overscan": 1.15,
      "kanteling": 0.0,
      "plek": [0.22, 1.25, 0.1],
      "stand": { "positie": [2.1, 1.7, 6.5], "draai": 0.31, "helling": -0.007, "beeldhoek": 0.257 }
    }
  ]
}
```

- Maten zijn in meter, hoeken in radialen. X wijst naar rechts, Y omhoog en Z naar de zaal. Bij `draai` 0 kijkt de camera langs -Z; positief draait naar links. `beeldhoek` is verticaal.
- `plek` is het midden van de voet van het AR-paneel, en hoe breed het is. Een camerastand kan een eigen `plek` hebben, bijvoorbeeld omdat het paneel anders voor de presentator staat.
- `overscan` zegt hoeveel groter het beeld is dan wat de camera toont. Met 1,15 is het beeld 2208 bij 1242 pixels voor 1080p. Binnen die rand kan de camera draaien en zoomen; van zijn plek kan hij niet, want dan klopt het beeld niet meer.
- De eerste camerastand is de camera waarmee AR begint.
