# Zet Kiesraad-EML om naar serverinvoer

Voer de opdrachten uit vanuit de hoofdmap van het project. De scripts gebruiken Python 3.13 via `uv` en hebben geen externe Python-pakketten nodig.

## Historische uitslagen van PS en EK

Haal per verkiezing het **Resultaat** (EML 520) en de **Totaaltelling** (EML 510d) op. Gebruik bij PS de provinciale totaaltelling. De import koppelt de twee bestanden op verkiezingskenmerk, datum en Provincie. Bij een ontbrekend of dubbel bestand stopt de import zonder JSON-uitvoer.

Gebruik de volgende Kiesraad-datasets. De archieven zijn CC0.

| Jaar | Provinciale Staten | Eerste Kamer |
| --- | --- | --- |
| 2015 | [Dataset](https://data.overheid.nl/dataset/verkiezngsuitslag-provinciale-staten-2015) · [ZIP](https://data.overheid.nl/sites/default/files/dataset/5a1087ee-c3b8-4a6c-b40e-b24973d94d4e/resources/EML_bestanden_PS2015.zip) | [Dataset](https://data.overheid.nl/dataset/verkiezingsuitslagen-van-de-eerste-kamer) · [ZIP](https://data.overheid.nl/sites/default/files/dataset/2769fdfe-ef46-4e4f-83de-ce7796a4de2d/resources/EML_bestanden_EK2015.zip) |
| 2019 | [Dataset](https://data.overheid.nl/dataset/verkiezingsuitslag-provinciale-staten-2019) · [ZIP](https://data.overheid.nl/sites/default/files/dataset/8e85a43e-1d53-4e3a-a315-2c8b4b8cc333/resources/EMLbestandenPS2019.zip) | [Dataset](https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-2019) · [ZIP](https://data.overheid.nl/sites/default/files/dataset/625c1d0a-32bf-40b3-9079-bbff00f28667/resources/EML_bestanden_EK2019.zip) |
| 2023 | [Dataset](https://data.overheid.nl/dataset/verkiezingsuitslag-provinciale-staten-2023) · [ZIP deel 1](https://data.overheid.nl/sites/default/files/dataset/be8b7869-4a12-4446-abab-5cd0a436dc4f/resources/EML_bestanden_PS2023_deel_1.zip) | [Dataset](https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-20233) · [ZIP](https://data.overheid.nl/sites/default/files/dataset/77d9a82f-16a6-49c4-a72f-731dd0f50dd8/resources/EML_bestanden_EK2023.zip) |

Sla de ZIP-bestanden buiten Git op onder `$cache` met de namen uit het voorbeeld. Pak uit en voer de converter uit in Bash.

```bash
cache="${XDG_CACHE_HOME:-$HOME/.cache}/uitslagavond-tv/kiesraad"
for naam in ps2015 ps2019 ps2023 ek2015 ek2019 ek2023; do
	unzip -o "$cache/$naam.zip" '*Resultaat*.eml.xml' '*Totaaltelling*.eml.xml' \
		-d "$cache/eml/$naam"
done
mapfile -d '' -t uitslagen < <(find "$cache/eml" \( -name 'Resultaat*.eml.xml' -o -name 'Totaaltelling*.eml.xml' \) -print0)
uv run --script scripts/kiesraad-naar-invoer.py historisch "${uitslagen[@]}" > "$cache/00-historie.json"
```

De uitvoer bevat Partijen, vergrendelde historische sets, de gekozen Zetels uit het Resultaat en de geldige stemmen uit de Totaaltelling. Bij de historische Eerste Kamer gaat het om de ongewogen EML-stemmen. De Zetels komen uit de officiële verdeling van de Kiesraad. De server kiest 2023 standaard als Vergelijkingsset.

## Kandidatenlijsten per Provincie

Geef alle EML 230-bestanden van de Provincies en hun kieskringen mee zodra de kandidatenlijsten van 2027 beschikbaar zijn. De tool voegt deelname van kieskringen samen per Provincie. Lijstnummers mogen tussen Provincies verschillen. `--basis` neemt de bestaande Partijen mee en vervangt alleen de deelname in de aangeleverde Provincies.

Gebruik voor een proef de echte kandidatenlijsten uit deel 1 van PS 2023.

```bash
unzip -o "$cache/ps2023.zip" '*Kandidatenlijsten*.eml.xml' -d "$cache/eml/ps2023"
mapfile -d '' -t lijsten < <(find "$cache/eml/ps2023" -name 'Kandidatenlijsten*.eml.xml' -print0)
uv run --script scripts/kiesraad-naar-invoer.py kandidaten \
	--basis "$cache/00-historie.json" "${lijsten[@]}" > "$cache/kandidaten-2023.json"
```

Controleer de partijnamen die de tool op stderr meldt. EML geeft de geregistreerde lijstnaam. Gebruik `--partijen <catalogus.json>` met een aangepaste kopie van [de partijcatalogus](kiesraad-partijen.json) voor de verbanden tussen Partijen.

- Voeg een officiële schrijfwijze toe aan `aliassen` als die dezelfde Partij aanduidt.
- Geef een regionale Partij `regionaal: true` voor de standaardkoppeling naar OPNL. Gebruik `ek_koppeling` als een lijst per Provincie een andere afspraak heeft.
- Geef gezamenlijke lijsten een eigen sleutel. `cu-sgp` is bijvoorbeeld in Noord-Brabant gekoppeld aan `cu`. De Zeeuwse lijst van PvdA en GroenLinks heeft haar eigen historische sleutel `pvda-gl`.
- Leg fusies vast met `voorgangers` of `voorgangers_per_onderdeel`. De partijlijst levert de doelsleutels en Voorgangers mee die de server daarvoor nodig heeft.

Een nog onbekende naam krijgt een voorlopige sleutel per Provincie. Daarmee kun je de kandidatenlijst bekijken. Leg de identiteit en eventuele EK-afspraak in de catalogus vast vóór gebruik op de Uitslagavond. Zet het kandidatenbestand in de invoermap na het archief, bijvoorbeeld als `10-partijen.json`.

## Stemwaarden bijwerken

Vervang in [de Stemwaardenconfiguratie](stemwaarden-ps-2027.json) de 12 indicatieve getallen door de definitieve provinciale waarden zodra de Kiesraad ze publiceert. De tool controleert alle provinciecodes en voert de waarden uit in serverformaat. Schrijf eerst naar een tijdelijk bestand zodat de server pas het resultaat na geslaagde validatie ziet.

```bash
uv run --script scripts/kiesraad-naar-invoer.py stemwaarden scripts/stemwaarden-ps-2027.json \
	> "$invoermap/15-stemwaarden.tmp" &&
	mv "$invoermap/15-stemwaarden.tmp" "$invoermap/15-stemwaarden.json"
```

Voer de eventuele KCNI-uitslag apart in. De provinciale configuratie kan worden geladen voordat die uitslag bekend is.
