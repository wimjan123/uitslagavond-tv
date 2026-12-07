# Nederlandse kaartdata (provincies en gemeenten) voor Bevy-rendering

Onderzoek voor ticket [Nederlandse kaartdata (provincies en gemeenten) voor Bevy-rendering](https://github.com/wimjan123/uitslagavond-tv/issues/32), onderdeel van de kaart [Provinciale Statenverkiezingen 2027 (Eerste Kamer en 12 provincies)](https://github.com/wimjan123/uitslagavond-tv/issues/30).

Peildatum: 7 december 2026. Alle getallen in dit stuk zijn zelf gemeten op de data van PDOK, tenzij er een andere bron bij staat. Hoe er gemeten is, staat in [Bijlage: meetmethode](#bijlage-meetmethode).

## Kort antwoord

1. **Bron**: gebruik **CBS Gebiedsindelingen, laag `gemeente_niet_gegeneraliseerd`** via PDOK. Die combineert de exacte gemeentegrenzen van het Kadaster (BRK) met de CBS-kustlijn, zodat de Noordzee, Waddenzee, IJsselmeer en de Zeeuwse stromen **geen land** zijn en de kaart direct als Nederland oogt. Licentie CC BY 4.0. Provincies maak je zelf door de gemeenten samen te voegen; bij CBS vallen die precies samen met de CBS-provincies.
2. **Niet** de Kadaster-laag Bestuurlijke Gebieden als vlakvulling gebruiken: die rekent IJsselmeer, Markermeer, Waddenzee, Oosterschelde, Westerschelde en Haringvliet mee bij provincies en gemeenten (Terschelling is daar 674 km² in plaats van 88 km² land). Wel bruikbaar als controle op codes en herindelingen.
3. **2027**: de enige herindeling per 1 januari 2027 is **Wijdemeren gaat op in Hilversum** (code GM0402, Noord-Holland): 341 gemeenten. CBS heeft de geometrie van 2027 nog niet gepubliceerd; Kadaster heeft al een voorlopige versie 2027. Maak 2027 zelf door Hilversum en Wijdemeren samen te voegen en controleer tegen de voorlopige Kadaster-set.
4. **Vereenvoudiging**: met topologie-behoudende vereenvoudiging (`shapely.coverage_simplify`, tolerantie 25) blijven voor alle 342 gemeenten ongeveer **102.000 vertices en 101.000 driehoeken** over (origineel 1,44 miljoen). Dat is één detailniveau voor zowel het landelijke beeld (340 m per pixel) als de provinciezoom (54 tot 125 m per pixel). Voor dashboard en tablet volstaat tolerantie 250: ongeveer 18.700 vertices.
5. **Bevy**: Bevy 0.20.1 trianguleert alleen convexe veelhoeken en tekent `Polyline2d` als lijnen van 1 pixel. Nodig zijn dus een externe triangulator (`earcut`, of `lyon_tessellation` dat ook dikke randen kan) en eigen meshes: vulling per gemeente, aparte randmeshes voor gemeente- en provinciegrenzen, en voor 3D eigen zijwanden.
6. **Dashboard, tablet en Videowand**: één gedeeld kaartbestand in RD-coördinaten (EPSG:28992) met gemeentecodes. Het dashboard en de tablet tekenen het als SVG en klikken via `<path>`; de Videowand (een Renderer) zet een aanraking via de camera om naar RD en zoekt de gemeente met een punt-in-veelhoektest op dezelfde data.

## Context in de codebase

- De workspace gebruikt Bevy `0.20.1` zonder standaardfeatures ([`Cargo.toml`](../../Cargo.toml), `bevy = { version = "0.20.1", default-features = false }`).
- De Renderer zet onder meer `3d_bevy_render` en `ui_bevy_render` aan, maar niet `2d_bevy_render`, `bevy_picking` of `mesh_picking` ([`crates/renderer/Cargo.toml`](../../crates/renderer/Cargo.toml)). Een kaart past daarom het eenvoudigst als 3D-mesh in de bestaande 3D-wereld; voor aanraken in Bevy zelf is een extra feature nodig (zie [Videowand](#videowand)).
- Het beeld is 1920 bij 1080 ([`crates/renderer/src/main.rs:55`](../../crates/renderer/src/main.rs), `BREEDTE`/`HOOGTE`).
- De rol Videowand bestaat in de code maar wordt nog niet gebouwd ([`crates/renderer/src/main.rs:207`](../../crates/renderer/src/main.rs), [`crates/gedeeld/src/lib.rs:1799`](../../crates/gedeeld/src/lib.rs)).
- Volgens [ADR 0001](../adr/0001-server-is-enige-bron-van-de-stand.md) gaat elke Opdracht, ook van de Videowand, naar de server, en houden Renderers zelf geen stand bij. Volgens [ADR 0002](../adr/0002-server-rekent-de-camera-uit.md) rekent de server de camera uit.
- Het dashboard is React 19 zonder kaartbibliotheek ([`dashboard/package.json`](../../dashboard/package.json)).
- Er staat nog geen triangulatie- of geo-crate in [`Cargo.lock`](../../Cargo.lock) (gezocht op `earcut`, `lyon`, `geo`, `spade`).
- Er is al Python-tooling voor voorbereiding in [`scripts/`](../../scripts) (zoals `kiesraad-naar-invoer.py`), dus een offline voorbewerkingsscript past bij de bestaande werkwijze.

## Bronnen en licenties

| Dataset | Wat | Grenzen | Formaten | Licentie |
| --- | --- | --- | --- | --- |
| **CBS Gebiedsindelingen** (PDOK) | Gemeente, provincie en ruim 25 andere indelingen, per jaar vanaf 2016 | Landgrenzen: grote wateren weggesneden | OGC API Features, WMS/WFS, GeoPackage | CC BY 4.0 |
| **Kadaster Bestuurlijke Gebieden** (PDOK) | Gemeente-, provincie- en landgebied, afgeleid uit de BRK | Bestuurlijke grenzen inclusief binnenwater en Waddenzee | OGC API Features en Vector Tiles, WMS/WFS, GeoPackage en GML via Atom | CC BY 4.0 |
| **CBS Wijk- en Buurtkaart** | Gemeenten, wijken en buurten met kerncijfers | Zelfde BRK-grenzen plus land/water-variabele | GeoPackage | Voorwaarden CBS/Kadaster |
| **Natural Earth** (optioneel) | Buurlanden als context | Grof, wereldwijd | Shapefile e.d. | Publiek domein |

Bronvermelding per regel:

- CBS Gebiedsindelingen: de landingspagina van de API noemt "CBS Gebiedsindelingen 2016 t/m heden" en linkt als licentie naar CC BY 4.0 ([api.pdok.nl/cbs/gebiedsindelingen/ogc/v1](https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1?f=json)). Opslag in RD, EPSG:28992 (`storageCrs` in [collections](https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections?f=json)). Per laag een `_gegeneraliseerd`, soms `_niet_gegeneraliseerd`, en een `_labelpoint`-variant (zelfde collectielijst). CBS: "De meeste gebiedsgrenzen zijn cartografisch vereenvoudigd" en "Voor recentere jaren zijn voor gemeenten, wijken en buurten ook niet-gegeneraliseerde grenzen beschikbaar"; de downloads zijn GeoPackage ([CBS gebiedsindelingen](https://www.cbs.nl/nl-nl/dossier/nederland-regionaal/geografische-data/cbs-gebiedsindelingen)). De methode van generalisatie noemt CBS daar niet.
- Kadaster Bestuurlijke Gebieden: "Overzicht van de bestuurlijke indeling van Nederland in gemeenten en provincies alsmede de rijksgrens. Gegevens zijn afgeleid uit de Basisregistratie Kadaster (BRK)", licentie CC BY 4.0 ([api.pdok.nl/kadaster/brk-bestuurlijke-gebieden/ogc/v1](https://api.pdok.nl/kadaster/brk-bestuurlijke-gebieden/ogc/v1?f=json)). De Atom-feed geeft `rights` CC BY 4.0 en GeoPackage- en GML-downloads per jaar ([Atom-feed](https://service.pdok.nl/kadaster/brk-bestuurlijke-gebieden/atom/bestuurlijke_gebieden.xml)). PDOK: jaarlijks bijgewerkt, nieuwe gebieden in januari, voorlopige versie in december ([PDOK Bestuurlijke Gebieden](https://www.pdok.nl/introductie/-/article/bestuurlijke-gebieden)).
- Wijk- en Buurtkaart: geometrie uit de Burgerlijke Gemeentegrenzen van het Kadaster (BRK), "niet gegeneraliseerd", afwijking gemeentegrenzen en kustlijn "maximaal 5 meter", GeoPackage in EPSG:28992; bij visualisaties hoort de tekst "© Kadaster / Centraal Bureau voor de Statistiek" ([Toelichting Wijk- en Buurtkaart 2024, 2025 en 2026](https://www.cbs.nl/nl-nl/longread/diversen/2026/toelichting-wijk-en-buurtkaart-2024-2025-en-2026?onepage=true)).
- Natural Earth: "all versions ... are in the public domain", naamsvermelding niet nodig ([Natural Earth terms of use](https://www.naturalearthdata.com/about/terms-of-use/)).
- CC BY 4.0 vraagt naamsvermelding, een verwijzing naar de licentie en vermelding dat het werk is aangepast, en dat mag "op elke redelijke wijze" passend bij het medium ([CC BY 4.0, artikel 3(a)](https://creativecommons.org/licenses/by/4.0/legalcode.nl)). Voor een tv-kaart betekent dat een bronregel zoals "Kaart: © Kadaster / CBS, CC BY 4.0, vereenvoudigd" in de aftiteling, documentatie of bij het asset. Of dat in beeld moet, is een keuze voor de omroep; dit is geen juridisch advies.

Gemeentecodes: CBS (`statcode`) en Kadaster (`identificatie`) gebruiken dezelfde codes `GM####` en `PV##`; Kadaster geeft per gemeente ook `ligt_in_provincie_code` mee (gemeten op beide API's). Dat is de sleutel om uitslagen aan vlakken te koppelen.

## Herindelingen richting 2027

- CBS-tabel voor 1 januari 2027: op te heffen GM0402 Hilversum en GM1696 Wijdemeren, nieuw GM0402 Hilversum, provincie Noord-Holland ([CBS: gemeentelijke indeling op 1 januari 2027](https://www.cbs.nl/nl-nl/onze-diensten/methoden/classificaties/overig/gemeentelijke-indelingen-per-jaar/indeling-per-jaar/gemeentelijke-indeling-op-1-januari-2027)). Andere herindelingen staan er niet in.
- Wetsvoorstel 36.865: aangenomen door de Tweede Kamer op 26 mei 2026 en de Eerste Kamer op 7 juli 2026, beoogde datum 1 januari 2027 ([Eerste Kamer, 36.865](https://www.eerstekamer.nl/wetsvoorstel/36865_herindeling_gemeenten)).
- Gemeten: CBS heeft voor 2024, 2025 en 2026 elk 342 gemeenten, en voor `jaarcode=2027` nog **0 features** (ook niet in de niet-gegeneraliseerde laag, die voor 2026 ook nog leeg is in de API). CBS 2025 en 2026 (gegeneraliseerd) verschillen nergens meer dan 1.000 m².
- Gemeten: de voorlopige Kadaster-set 2027 (`Voorlopige_BestuurlijkeGebieden_2027.gpkg` uit de [Atom-feed](https://service.pdok.nl/kadaster/brk-bestuurlijke-gebieden/atom/bestuurlijke_gebieden.xml), bijgewerkt 26 november 2026) heeft **341 gemeenten** en 12 provincies. Ten opzichte van de huidige Kadaster-set verdwijnt alleen GM1696 Wijdemeren; Hilversum groeit met 76,4 km² tot 122,7 km². Verder is er één grenscorrectie van ongeveer 1.000 m² tussen Tytsjerksteradiel en Smallingerland. Geen provinciegrens wijzigt meer dan 1.000 m².
- Gemeten: Hilversum (46,4 km²) en Wijdemeren (76,4 km²) uit CBS samengevoegd geven één vlak van 122,8 km², dus dezelfde nieuwe gemeente.
- CBS zet in de eerste helft van een jaar voorlopige grenzen in de download en vervangt die rond 1 juli door definitieve ([CBS gebiedsindelingen](https://www.cbs.nl/nl-nl/dossier/nederland-regionaal/geografische-data/cbs-gebiedsindelingen)). Of de CBS-geometrie 2027 er vóór de verkiezingen van maart 2027 is, is dus onzeker. Daarom: zelf samenvoegen en tegen Kadaster 2027 controleren.

## Land- of watergrenzen

Dit is het verschil dat bepaalt of de kaart op tv als Nederland oogt.

CBS beschrijft de land/water-scheiding in de Wijk- en Buurtkaart: de grenzen van onder meer "de Noordzee, de Waddenzee inclusief Eems en Dollard, het IJsselmeer, de randmeren van Flevoland", "de afgesloten zeearmen van de Zeeuwse en Zuid-Hollandse wateren en het Lauwersmeer" komen uit het Bestand Bodemgebruik (2022 voor de kaarten 2024 tot en met 2026) ([Toelichting Wijk- en Buurtkaart](https://www.cbs.nl/nl-nl/longread/diversen/2026/toelichting-wijk-en-buurtkaart-2024-2025-en-2026?onepage=true)).

Gemeten totaaloppervlak van alle 12 provincies:

| Bron | Oppervlak | Vertices provincies | Vertices gemeenten |
| --- | --- | --- | --- |
| Kadaster provinciegebied (actueel, 2026) | 41.543 km² | 142.913 | 698.471 |
| CBS gegeneraliseerd 2026 | 35.088 km² | 13.879 | 41.803 |
| CBS niet gegeneraliseerd 2025 (gemeenten) | 35.080 km² | n.v.t. | 1.439.459 |

Gemeten per provincie (oppervlak in km²):

| Provincie | CBS | Kadaster | Verschil zit in |
| --- | --- | --- | --- |
| Drenthe | 2.680 | 2.680 | geen |
| Flevoland | 1.467 | 2.412 | IJsselmeer, Markermeer, randmeren |
| Fryslân | 3.537 | 5.753 | IJsselmeer, Waddenzee |
| Gelderland | 5.118 | 5.136 | klein |
| Groningen | 2.388 | 2.955 | Waddenzee |
| Limburg | 2.210 | 2.210 | geen |
| Noord-Brabant | 5.054 | 5.082 | klein |
| Noord-Holland | 2.864 | 4.092 | IJsselmeer, Markermeer, Waddenzee |
| Overijssel | 3.408 | 3.421 | klein |
| Utrecht | 1.554 | 1.560 | klein |
| Zeeland | 1.840 | 2.933 | Ooster- en Westerschelde |
| Zuid-Holland | 2.969 | 3.308 | Haringvliet en andere zeearmen |

Gemeten: in welk vlak valt een testpunt (RD-coördinaten)?

| Testpunt | CBS gegeneraliseerd | CBS niet gegeneraliseerd | Kadaster |
| --- | --- | --- | --- |
| IJsselmeer (150000, 545000) | geen | geen | Fryslân |
| Markermeer (140000, 500000) | geen | niet getest | Flevoland |
| Waddenzee tussen Texel en Harlingen (140000, 575000) | geen | geen | Fryslân |
| Oosterschelde (55000, 405000) | geen | geen | Zeeland |
| Westerschelde bij Hansweert (61000, 380500) | geen | geen | Zeeland |
| Haringvliet (75000, 420000) | geen | niet getest | Zuid-Holland |
| Noordzee 5 km uit Egmond (98000, 515000) | geen | niet getest | geen |
| Eems bij Delfzijl (265000, 595000) | geen | niet getest | geen |
| Veerse Meer (40000, 397000) | Zeeland | Noord-Beveland | Zeeland |
| Grevelingen (55000, 415000) | Zeeland | niet getest | Zeeland |
| Lauwersmeer (205000, 598000) | Fryslân | Noardeast-Fryslân | Fryslân |

Conclusies:

- **Kadaster** volgt de bestuurlijke grens: binnenwater en Waddenzee horen bij een provincie en gemeente, de Noordzee voor de kust niet. Als vlak gekleurd geeft dat precies de "blokken zee" waar het ticket voor waarschuwt: een gekleurd IJsselmeer en Waddeneilanden die tot halverwege de vaste wal lopen.
- **CBS** (beide varianten) laat de grote wateren weg en houdt afgesloten meren als Veerse Meer, Grevelingen en Lauwersmeer als vlak. Voor een herkenbaar Nederland is CBS de juiste vulling. De zee en de grote wateren worden dan gewoon de achtergrond.
- Wil de vormgeving toch water tonen (bijvoorbeeld een lichtere tint voor IJsselmeer of een kustlijn), dan is het verschil tussen het Kadaster-vlak en het CBS-vlak precies het water per provincie. Dat is een optie voor de stijl, geen noodzaak.

## Vereenvoudiging en driehoeken

### Hoeveel detail is nodig?

Gemeten (hoeveel meter één pixel is als het gebied 85% van 1920 bij 1080 vult):

| Beeld | Meter per pixel |
| --- | --- |
| Heel Nederland | 340 |
| Utrecht (kleinste) | 54 |
| Zeeland, Flevoland, Drenthe | 68 tot 72 |
| Noord-Brabant, Zuid-Holland, Groningen, Fryslân, Overijssel | 79 tot 89 |
| Gelderland | 96 |
| Noord-Holland, Limburg (langgerekt) | 124 tot 125 |

Gemeten mediane segmentlengte van de grenzen:

| Bron | Mediaan segment | 90e percentiel |
| --- | --- | --- |
| CBS niet gegeneraliseerd | 4,4 m | 35 m |
| Kadaster | 10,2 m | 56 m |
| CBS gegeneraliseerd | 287 m | 961 m |

CBS gegeneraliseerd is dus prima voor het landelijke beeld (een segment is minder dan een pixel), maar bij een provinciezoom zijn segmenten 2 tot 5 pixels lang en zie je hoekjes. Bovendien verliest de gegeneraliseerde set een deel van de Baarle-enclaves (zie [Eilanden en exclaves](#eilanden-en-exclaves)). Daarom de niet-gegeneraliseerde laag als basis nemen en zelf vereenvoudigen.

### Topologie behouden

Per gemeente los vereenvoudigen geeft kieren en overlap tussen buren. `shapely.coverage_simplify` vereenvoudigt een hele dekking tegelijk met Visvalingam-Whyatt "while preserving a valid coverage"; de tolerantie is "roughly equal to the square root of the area of triangles that will be removed", dus geen maximale afstand. Beschikbaar vanaf shapely 2.1.0 met GEOS 3.12 ([shapely.coverage_simplify](https://shapely.readthedocs.io/en/stable/reference/shapely.coverage_simplify.html)).

Gemeten op CBS niet gegeneraliseerd 2025, alle 342 gemeenten (driehoeken via earcut):

| Tolerantie | Vertices | Driehoeken | Afwijking per gemeente: mediaan / 95e pct / max | Ongeldig of leeg |
| --- | --- | --- | --- | --- |
| geen | 1.439.459 | n.v.t. | 0 | 0 |
| 10 | 201.216 | 199.726 | niet gemeten | 0 |
| **25** | **102.469** | **100.979** | **23 m / 185 m / 519 m** | 0 |
| 50 | 60.917 | 59.427 | niet gemeten | 0 |
| 100 | 36.343 | 34.853 | 92 m / 516 m / 1.586 m | 0 |
| 250 | 18.679 | 17.189 | 235 m / 760 m / 2.555 m | 0 |

"Afwijking" is de grootste afstand van een origineel grenspunt tot de vereenvoudigde grens. De grootste afwijkingen bij tolerantie 25 liggen aan de kust en bij dammen: Hulst (519 m), Goes, Lelystad, Terschelling, Noord-Beveland, Schiermonnikoog, Eemsdelta en Texel. Het totale oppervlakteverschil is daar klein: 22,8 km² op 35.080 km² (0,07%), Hulst 0,36%. Het gaat dus om smalle uitsteeksels die wegvallen, niet om verschoven grenzen. Of dat op tv zichtbaar is, moet een prototype laten zien.

Ter vergelijking, dezelfde vereenvoudiging op Kadaster (met water): gemeenten 75.587 vertices bij 25, 29.940 bij 100; provincies 15.342 bij 25, 6.062 bij 100.

### Aanbevolen detailniveaus

- **Renderer (Ether, Reserve, Voorbeeld, Videowand)**: één niveau, tolerantie 25: ongeveer 102.000 vertices en 101.000 driehoeken voor alle gemeenten. De mediane afwijking (23 m) is minder dan een halve pixel bij elke provinciezoom (54 m per pixel en meer). Een tweede, grover niveau voor het landelijke beeld is mogelijk (tolerantie 100: 36.343 vertices) maar waarschijnlijk niet nodig; 100.000 driehoeken is weinig voor een GPU die al een volledige 3D-Zaal tekent. **Niet gemeten**: de framerate met de kaart in de Renderer. Dat hoort in het prototype.
- **Provincies**: niet apart vereenvoudigen, maar na het vereenvoudigen van de gemeenten per provincie samenvoegen. Dan vallen provincie- en gemeentegrenzen exact samen. Gemeten op CBS gegeneraliseerd 2026: het symmetrisch verschil tussen de vereniging van de gemeenten en de CBS-provincie is 0,000 km² voor alle 12 provincies (10, 18, 12, 25, 6, 51, 26, 44, 50, 13, 56 en 31 gemeenten, samen 342).
- **Dashboard en tablet**: tolerantie 250, ongeveer 18.700 vertices voor alle gemeenten, of alleen de samengevoegde provincies.

## Triangulatie en meshes in Bevy

### Wat Bevy 0.20.1 zelf kan

Gelezen in de broncode van de crates in de lockfile:

- **Vulling**: voor vrije veelhoeken heeft `bevy_mesh` alleen `ConvexPolygonMeshBuilder`: "You must verify that the `vertices` are not concave" (`bevy_mesh-0.20.1/src/primitives/dim2.rs:405`). De overige 2D-primitieven zijn vaste vormen zoals cirkel, rechthoek en regelmatige veelhoek (`dim2.rs:11`). Gemeenten en provincies zijn niet convex en hebben gaten, dus een externe triangulator is nodig.
- **Lijnen**: `Polyline2d` wordt een mesh met `PrimitiveTopology::LineList` (`dim2.rs:703` tot `718`), dus hardwarelijnen van 1 pixel zonder dikte. Niet bruikbaar voor tv-randen. Gizmo's hebben wel een breedte (`bevy_gizmos-0.20.1/src/config.rs:254`), maar zijn bedoeld voor directe debugtekeningen.
- **Extrusie**: `Extrusion<P>` werkt alleen voor `P: Primitive2d` met een `Extrudable`-builder (`bevy_mesh-0.20.1/src/primitives/extrusion.rs:81` tot `111`). Een gemeente is geen primitief, dus zijwanden bouw je zelf.
- **Aanklikken**: `bevy_picking` heeft een `mesh_picking`-backend met `MeshPickingPlugin` en `MeshRayCast` (`bevy_picking-0.20.1/src/mesh_picking/mod.rs`), achter de Bevy-feature `mesh_picking`. `Camera::viewport_to_world` geeft een straal vanaf een schermpunt (`bevy_camera-0.20.1/src/camera.rs:648`).

### Triangulator

| Crate | Versie | Licentie | Wat |
| --- | --- | --- | --- |
| `earcut` | 0.4.12 | MIT OR Apache-2.0 | Rust-port van mapbox/earcut, veelhoeken met gaten |
| `lyon_tessellation` | 1.0.23 | MIT OR Apache-2.0 | `FillTessellator` en `StrokeTessellator` |

Bron: [crates.io API](https://crates.io/api/v1/crates/earcut) en [lyon_tessellation op crates.io](https://crates.io/crates/lyon_tessellation). Let op: de oudere `earcut` 0.4.5 in de lokale cargo-cache had nog licentie ISC; de huidige versie is MIT OR Apache-2.0, net als deze repo. `StrokeOptions` van lyon heeft `line_width`, `line_join` (standaard `Miter`), `miter_limit` en `tolerance` ([docs.rs StrokeOptions](https://docs.rs/lyon_tessellation/latest/lyon_tessellation/struct.StrokeOptions.html)).

Gemeten: earcut (via de Python-binding van dezelfde mapbox-earcut) trianguleerde zonder fout: alle gemeenten en provincies van Kadaster en CBS gegeneraliseerd, origineel en vereenvoudigd, en CBS niet gegeneraliseerd na vereenvoudiging (tolerantie 10 tot 250). Het aantal driehoeken volgt de vaste regel driehoeken = vertices − 2 × delen + 2 × gaten.

Advies: `earcut` voor de vulling (klein, snel, geen eigen padmodel nodig) en `lyon_tessellation` alleen als de randen met joins en dikte uit één bibliotheek moeten komen. Het kan ook met alleen lyon. Beide zijn nieuwe dependencies.

### Opbouw van de kaart

- **Coördinaten**: RD (EPSG:28992) in meters is een vlakke projectie voor Nederland en de opslagprojectie van beide PDOK-API's. Gebruik RD direct als wereldvlak (bijvoorbeeld x naar oost, z naar zuid), met een vaste verschuiving naar het midden van Nederland zodat `f32` nauwkeurig blijft.
- **Vulling**: één mesh en één entiteit per gemeente, met een eigen materiaal (kleur van de winnende Partij, oplichten bij selectie). 342 entiteiten met eigen materiaal is een aantal draw calls dat bij 60 fps naar verwachting geen probleem is, maar **niet gemeten**. Alternatief: één mesh met een kleur per vertex, minder draw calls maar lastiger per gemeente te animeren.
- **Randen**: aparte randmeshes in plaats van omtrekken per vlak, zodat elke gedeelde grens één keer getekend wordt en niet twee keer over elkaar. Provinciegrenzen dikker dan gemeentegrenzen. Bij een vaste dikte in meters wordt de lijn dunner of dikker tijdens een camerazoom; voor een vaste dikte in pixels moet de mesh per zoom opnieuw worden gemaakt of moet een shader hem in schermruimte verbreden. Dat is een ontwerpkeuze voor het prototype.
- **3D-extrusie**: bovenvlak uit earcut, zijwanden als één quad per randsegment. Bij tolerantie 25 zijn er rond de 102.000 randsegmenten; met 4 vertices per wand wordt dat ruim 400.000 extra vertices, wat nog steeds bescheiden is. Een provincie of gemeente die "omhoog komt" bij selectie is dan een verschuiving van de entiteit.
- **Labels en getallen**: CBS levert `gemeente_labelpoint` en `provincie_labelpoint` ([collecties](https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections?f=json)). Gebruik die in plaats van het zwaartepunt, dat bij holle vormen buiten het vlak kan vallen. De inhoud van die labelpunten is niet verder onderzocht.

## Eilanden en exclaves

Gemeten (delen = losse vlakken, gaten = uitsparingen):

| Gemeente | CBS gegeneraliseerd | CBS niet gegeneraliseerd | Kadaster |
| --- | --- | --- | --- |
| Baarle-Nassau | 8 delen, 12 gaten | 9 delen, 22 gaten | 9 delen, 22 gaten |
| Texel | 2 delen | 7 delen, 1 gat | 1 deel (met water) |
| Terschelling | 3 delen, 86,4 km² | 13 delen, 87,7 km² | 1 deel, 674 km² |
| Het Hogeland | 10 delen | 18 delen, 2 gaten | niet geteld |

- **Baarle-Nassau**: de 22 gaten zijn de Belgische enclaves van Baarle-Hertog, de extra delen de Nederlandse stukken daarbuiten. In de Wijk- en Buurtkaart heeft dat gebied de waterwaarde "B": "Belgisch grondgebied rond Baarle Nassau" ([Toelichting Wijk- en Buurtkaart](https://www.cbs.nl/nl-nl/longread/diversen/2026/toelichting-wijk-en-buurtkaart-2024-2025-en-2026?onepage=true)). De gegeneraliseerde CBS-set mist 10 van de 22 gaten; nog een reden om van de niet-gegeneraliseerde set uit te gaan. Earcut ondersteunt gaten, dus dit is geen probleem voor de triangulatie. Op tv-schaal (54 m per pixel en meer) zijn de meeste enclaves maar enkele pixels; of ze na vereenvoudiging bij tolerantie 25 allemaal blijven bestaan, is **niet apart gecontroleerd**.
- **Waddeneilanden en Zeeland**: met CBS zijn dit losse delen van een MultiPolygon. Elk deel krijgt een eigen earcut-aanroep en samen één mesh per gemeente. Bij selectie lichten alle delen samen op, omdat ze bij één entiteit horen. Kleine zandplaten en kwelders vallen deels weg bij vereenvoudiging (zie de afwijkingen bij Terschelling, Schiermonnikoog en Texel hierboven); dat is voor herkenbaarheid eerder winst dan verlies.

## Dashboard, Presentator-tablet en Videowand

### Eén gedeeld kaartbestand

Een offline script (past naast `scripts/kiesraad-naar-invoer.py`) maakt één bestand voor alle onderdelen:

1. CBS `gemeente_niet_gegeneraliseerd` ophalen (API of GeoPackage), jaar 2025 of 2026.
2. Hilversum en Wijdemeren samenvoegen tot GM0402 voor 2027 en controleren tegen de 341 codes van de voorlopige Kadaster-set 2027.
3. `coverage_simplify` op tolerantie 25 (Renderer) en 250 (dashboard).
4. Provincies samenvoegen uit de vereenvoudigde gemeenten; provinciecode uit Kadaster `ligt_in_provincie_code`.
5. RD-coördinaten afronden op hele meters en wegschrijven met code, naam, provinciecode en labelpunt, met de CC BY-bronvermelding in het bestand.

Of het bestand in de repo komt als asset of bij de uitrol gemaakt wordt, en of het eigen JSON wordt of TopoJSON (gedeelde bogen, handig voor de randmeshes), is een keuze voor de bouw. Licentie CC BY 4.0 staat herverspreiding van een bewerkte versie toe met naamsvermelding en vermelding van de bewerking ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/legalcode.nl)).

### Dashboard en tablet

- Teken de kaart als inline SVG met één `<path>` per gemeente of provincie, met RD omgezet naar SVG-coördinaten (y omkeren, want RD loopt naar het noorden op). Een klik of tik op een `<path>` geeft direct de code. Er is geen kaartbibliotheek nodig; het dashboard heeft er nu ook geen ([`dashboard/package.json`](../../dashboard/package.json)).
- Met tolerantie 250 zijn het ongeveer 18.700 punten voor alle gemeenten; alleen provincies is nog veel minder. Dat zijn niet gemeten maar kleine aantallen voor een SVG.
- Het dashboard toont zo een lichte, aanklikbare kaart voor het kiezen van een provincie of gemeente; het echte beeld blijft het Conceptbeeld of Voorbeeld uit de Renderer, zoals [ADR 0005](../adr/0005-drie-lagen-camera-stoelen-graphic.md) voorschrijft (geen eigen browservoorbeeld dat afwijkt van de Bevy-Renderer).

### Videowand

De Videowand is een Renderer met een eigen beeld op een aanraakscherm ([`GLOSSARY.md`](../../GLOSSARY.md)). Twee manieren om een aanraking om te zetten naar een gemeente:

- **Zelf rekenen (aanbevolen)**: schermpunt via `Camera::viewport_to_world` naar een straal, snijden met het kaartvlak, terugrekenen naar RD, en een punt-in-veelhoektest op dezelfde gemeentedata. Geen extra Bevy-feature, en dezelfde uitkomst als in het dashboard.
- **Bevy `mesh_picking`**: werkt op de meshes zelf, maar vraagt de feature `mesh_picking` en, zoals de module zegt, standaard zijn alle meshes met `MAIN_WORLD`-gebruik aanklikbaar, dus ook de Zaal, tenzij je `require_markers` aanzet.

Beide geven een Opdracht aan de server ([ADR 0001](../adr/0001-server-is-enige-bron-van-de-stand.md)). Dat een Renderer zelf Opdrachten verstuurt, is nieuw; dat hoort bij het mistgebied "Renderer-architectuur voor meerdere 3D-werelden" op de kaart.

## Wat niet onderzocht of niet gemeten is

- De framerate van de kaart in de Renderer, en de draw calls van 342 losse entiteiten.
- Of alle 22 Baarle-enclaves blijven bestaan na `coverage_simplify` bij tolerantie 25.
- De CBS-geometrie 2026 niet gegeneraliseerd als download (de API geeft voor 2026 nog niets); gebruikt is 2025, die gelijk is aan 2026 in de gegeneraliseerde set.
- De inhoud van de CBS-labelpunten.
- Buurlanden als context (Natural Earth is publiek domein, maar resolutie en aansluiting op de CBS-kustlijn zijn niet bekeken).
- Kieskringen, stembureaus en de koppeling met Kiesraad-uitslagen: buiten dit ticket.

## Bijlage: meetmethode

- Data opgehaald op 7 december 2026 via de OGC API Features van PDOK met `crs=http://www.opengis.net/def/crs/EPSG/0/28992`, `limit=1000` en `jaarcode=<jaar>`:
  - `https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections/{provincie,gemeente}_gegeneraliseerd/items`
  - `https://api.pdok.nl/cbs/gebiedsindelingen/ogc/v1/collections/gemeente_niet_gegeneraliseerd/items`
  - `https://api.pdok.nl/kadaster/brk-bestuurlijke-gebieden/ogc/v1/collections/{provinciegebied,gemeentegebied,landgebied}/items`
  - `https://service.pdok.nl/kadaster/brk-bestuurlijke-gebieden/atom/downloads/Voorlopige_BestuurlijkeGebieden_2027.gpkg`
- Gemeten met Python 3, `shapely` 2.1 (GEOS) en `mapbox-earcut`, in een tijdelijke omgeving via `uv run --with`. Oppervlak, vertices, delen en gaten direct uit de geometrie; driehoeken met earcut per veelhoek; vereenvoudiging met `shapely.coverage_simplify(geoms, tolerantie)`; afwijking als de grootste `shapely.distance` van elk origineel grenspunt tot de vereenvoudigde grens; jaarvergelijkingen als symmetrisch verschil per code.
- Meter per pixel: de grootste van (breedte van het kader / (0,85 × 1920)) en (hoogte / (0,85 × 1080)).
- De meetscripts zijn wegwerpwerk en staan niet in de repo.
