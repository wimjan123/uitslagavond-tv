# RD-kaartbestand 2027

[assets/kaart-2027.json](../assets/kaart-2027.json) bevat 341 gemeenten en 12 Provincies voor de verkiezingen van 2027. De Renderer en Videowand gebruiken dezelfde detailgeometrie in RD. Het dashboard en de Presentator-tablet gebruiken de SVG-paden uit hetzelfde bestand.

## Opnieuw bouwen

```sh
uv run --script scripts/cbs-naar-kaart.py
uv run --script scripts/test-kaartbestand.py
```

`uv` gebruikt Python 3.13 en de pakketversies boven in de scripts. De eerste build haalt de bronnen op. De cache staat in `${XDG_CACHE_HOME:-$HOME/.cache}/uitslagavond-tv/kaart`. Met `--cache` kies je een andere map buiten de repository. Met `--uitvoer` schrijf je naar een andere locatie. CI test het ingecheckte bestand zonder CBS-download.

De geometrie komt uit de CBS-laag `gemeente_niet_gegeneraliseerd` van 2025 via PDOK. Dat is de meest recente jaargang waarvoor de API bij het bouwen niet-gegeneraliseerde gemeentegrenzen leverde. Het script verenigt `GM1696` met `GM0402` en controleert alle gemeentecodes tegen de officiële CBS-indeling van 2027. Daaruit komen ook de namen en de provinciecodes. Het script vergelijkt de gebruikte geometrie en tabelgegevens met vastgelegde SHA-256-waarden. [CBS Gebiedsindelingen](https://www.cbs.nl/nl-nl/dossier/nederland-regionaal/geografische-data/cbs-gebiedsindelingen) · [CBS-indeling 2027](https://www.cbs.nl/nl-nl/onze-diensten/methoden/classificaties/overig/gemeentelijke-indelingen-per-jaar/indeling-per-jaar/gemeentelijke-indeling-op-1-januari-2027)

Per detailniveau vereenvoudigt Shapely alle gemeenten als één dekking, met toleranties 25 voor detail en 250 voor SVG. Elke Provincie is de unie van haar gemeenten op hetzelfde detailniveau. De bouw bewaart de RD-precisie zodat gedeelde grenzen en kleine ringen intact blijven.

## JSON versie 1

| Veld | Betekenis |
| --- | --- |
| `versie`, `jaar`, `crs` | `1`, `2027` en `EPSG:28992`. RD-punten zijn `[x, y]` in meters, met x naar het oosten en y naar het noorden. |
| `bron` | Naam, jaargang van de geometrie, links naar de bronnen, licentie en bewerking. |
| `bbox` | Begrenzing van alle detailgeometrie als `[min_x, min_y, max_x, max_y]` in RD-meters. |
| `svg_view_box` | SVG-`viewBox` als `[min_x, -max_y, breedte, hoogte]` van alle lichte geometrie. |
| `gemeenten`, `provincies` | Gebieden op code gesorteerd. Elk gebied heeft `code`, `naam`, `bbox`, `labelpunt`, `polygonen` en `svg_pad`. Gemeenten hebben ook `provincie`, de bijbehorende `PV`-code. |

### Detailgeometrie

De `bbox` van een gebied heeft dezelfde volgorde als de landelijke `bbox`. Gebruik die voor de camerakadrering of om snel te bepalen welke gebieden een RD-punt kunnen bevatten. `labelpunt` ligt binnen het grootste vlak van het gebied.

Elk element van `polygonen` beschrijft één aaneengesloten vlak van een gebied. `ringen` bevat eerst de buitenring tegen de klok in en daarna de gaten met de klok mee, bekeken in het RD-vlak. Sluit een ring door van het laatste punt terug naar het eerste te gaan. Punt-in-veelhoek is een treffer als het punt in een buitenring valt en buiten de bijbehorende gaten ligt.

Een gemeentelijk vlak heeft daarnaast `driehoeken`. Dit is een vlakke lijst met indices vanaf nul, in groepen van drie. De index telt door over alle punten van `ringen` in de opgeslagen volgorde. De driehoeken lopen tegen de klok in in het RD-vlak. Gebruik ze voor de bovenvlakken van de Renderer. De ringen van een Provincie volgen de buiten- en binnengrenzen van de Provincie en leveren de segmenten voor zijwanden en omlijning. Voor een bovenvlak per Provincie kun je de gemeentelijke driehoeken samen gebruiken.

### SVG

Neem `svg_view_box` over als SVG-`viewBox` met de vier getallen gescheiden door spaties. Zet `svg_pad` in `d` van één `<path>` per gebied en gebruik `fill-rule="evenodd"` voor de gaten. De padcoördinaten zijn al `[x, -y]`. Koppel klik- en tikinteractie aan de `code` van het pad. Gebruik de detailgeometrie als je een RD-punt op de Videowand wilt opzoeken.

## De 3D-vormen

[assets/kaartvorm-2027.bin](../assets/kaartvorm-2027.bin) bevat de blokken die de Renderer tekent. Maak het opnieuw na een wijziging van het kaartbestand:

```sh
uv run --script scripts/kaart-naar-vorm.py
```

Het script trekt 260 meter naad van elke Provincie af, maakt de hoeken rond en laat eilanden en gaten kleiner dan 2,5 km² weg. De kleine Belgische enclaves in Baarle-Nassau zijn daardoor dicht. Daarna maakt het een ronde rand van 800 meter en snijdt het de gemeenten uit het bovenvlak. Dezelfde invoer geeft hetzelfde bestand.

Het bestand begint met `KV01` en het aantal vormen. Alle getallen zijn little-endian. Elke vorm heeft:

| Bytes | Betekenis |
| --- | --- |
| 7 | Code van de gemeente of Provincie, of `BUREN`, aangevuld met nullen |
| 1 | `0` bovenvlak, `1` rand, `2` zijwand, `3` gemeentegrenzen |
| 4 en 4 | Aantal punten en aantal indices |
| 10 per punt | x en y vanaf RD (155 000, 463 000) in stappen van 12,5 meter, hoogte in meters onder de bovenkant (`i16`), normaal (3 × `i8`) en een lege byte. Lager dan -1000 staat op de vloer. |
| 2 per index | Driehoeken, tegen de klok in van buiten gezien |

## Bronvermelding

Kaart © Kadaster / CBS, CBS Gebiedsindelingen. Vereenvoudigd, getrianguleerd en aangepast voor de herindeling van 2027. [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

Buurlanden: [Natural Earth](https://www.naturalearthdata.com/) 5.1.2, publiek domein.
