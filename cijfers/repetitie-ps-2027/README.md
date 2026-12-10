# Repeteer Provinciale Staten 2027

Kies een moment en kopieer de drie basisbestanden en de bijbehorende `20-stand.json` naar een tijdelijke invoermap. Gebruik voor elk moment een nieuwe servermap. De server bewaart eerder ingelezen sets in zijn Stand.

| Map | Stand bij het laden |
| --- | --- |
| `21-00-exitpolls` | 17 maart om 21.00 uur. Gesimuleerde Ipsos-exitpoll voor de Eerste Kamer en drie provincies. De Doorrekening wacht op negen provincies. |
| `02-00-tussenstand` | 18 maart om 02.00 uur. Tussenstand voor acht provincies. De Doorrekening wacht op vier provincies. |
| `04-00-volledig` | 18 maart om 04.00 uur. Voorlopige uitslag voor alle twaalf provincies, gemeentecijfers voor alle 341 CBS-gemeentecodes uit 2027 en een beschikbare Doorrekening. |
| `randgevallen` | Stand met een exacte gelijke stand om de 75e EK-Zetel en een Kabinet voor de Meerderheidsbouwer. |

Voer vanuit de hoofdmap van het project uit. Vervang de waarde van `moment` om een andere stand te oefenen.

```bash
pakket="$PWD/cijfers/repetitie-ps-2027"
moment=21-00-exitpolls
proef=$(mktemp -d)
printf '%s\n' "$proef"
mkdir "$proef/invoer"
cp "$pakket"/*.json "$pakket/$moment/20-stand.json" "$proef/invoer/"
cargo run -p server -- --adres 127.0.0.1:7400 --sleutel repetitie-lokaal \
	--map "$proef/server" --invoer "$proef/invoer" --zonder-open-data
```

Open Regie en kies onder **Systeem** de Uitzendmodus **Provinciale Staten**. Zet daar de gewenste set klaar. De 39 historische uitslagen zijn vergrendeld. De uitslag van 2023 is per onderdeel de standaard Vergelijkingsset. Drenthe had in 2015 en 2019 41 Statenzetels. De server leest die twee sets in en meldt dat het huidige aantal 43 is.

De deelname in de oefensets is gebaseerd op de kandidatenlijsten van 2023, met PRO als opvolger van GroenLinks, PvdA en de Zeeuwse gezamenlijke lijst. De Stemwaarden in de eerste drie momenten zijn de 2027-indicaties op basis van CBS-inwonertallen per 1 januari 2026. De oefencijfers en de Kabinetslijst zijn fictief.

## Oefen de 75e Zetel en het Kabinet

Start de server met `moment=randgevallen`. De Doorrekening wijst 74 Zetels toe. PRO en VVD hebben ieder 29.000 gewogen stemmen en staan gelijk voor de 75e Zetel. Fryslân levert via FNP 800 gewogen stemmen aan OPNL. Noord-Brabant levert via ChristenUnie-SGP 900 gewogen stemmen aan ChristenUnie.

Voer in een tweede terminal vanuit de hoofdmap de voorbeeldfracties in. Met `--zonder-open-data` houdt de server deze Tweede Kamer-stand vast.

```bash
curl -fsS http://127.0.0.1:7400/api/opdracht \
	-H 'Authorization: Bearer repetitie-lokaal' \
	-H 'Content-Type: application/json' \
	--data-binary @cijfers/repetitie-ps-2027/randgevallen/tweede-kamer.opdracht.json
```

Kies **Doorrekening** als bron voor de Meerderheidsbouwer. Het oefenkabinet heeft 72 EK-Zetels en 86 TK-Zetels. De 20 TK-Zetels van GL-PvdA tellen bij PRO. Kies daarna alleen PRO en OPNL. Samen staan die op 37 EK-Zetels en 20 TK-Zetels.

Neem het afgedrukte pad over in de tweede terminal en kopieer de correctie naar de gevolgde invoermap.

```bash
proef=/tmp/het-afgedrukte-pad
cp cijfers/repetitie-ps-2027/randgevallen/30-krap.json "$proef/invoer/"
```

De correctie verhoogt de KCNI-Stemwaarde van 100 naar 101. De laatste restzetel gaat nu naar PRO met een marge van 0,03 gewogen stem. PRO en OPNL hebben samen 38 EK-Zetels. Gebruik **Herstel Kabinet** om de stand van het oefenkabinet te zien. Dat heeft nu 73 EK-Zetels en 86 TK-Zetels.

## Bouw de map opnieuw

Zet de zes Kiesraad-archieven en de PS-kandidatenlijsten van 2023 om volgens de [invoerhandleiding](../../scripts/kiesraad-naar-invoer.md). Voer vervolgens uit met dezelfde cachemap.

```bash
uv run --script scripts/maak-repetitie-ps.py \
	"$cache/00-historie.json" "$cache/kandidaten-2023.json" cijfers/repetitie-ps-2027
```

Controleer de import en de vier scenario's met deze tests.

```bash
uv run --script scripts/test-kiesraad-naar-invoer.py
cargo test -p server --test invoer ps_repetitie
```
