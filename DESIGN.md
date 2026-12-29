# DESIGN.md — uitslagavond-tv (DaVinci Deck)

Ontwerpsysteem van het Regie-dashboard en de Presentator-tablet (`/tablet`) van `uitslagavond-tv`.
Gekozen en opnieuw vanaf nul opgebouwd als **DaVinci Deck** (vervangt de oudere "Studio" / "Omroepsoftware" / "Mengpaneel" CSS-lagen).

---

## 1. Kernprincipes

1. **Drie onafhankelijke, samen te stellen lagen (`Camera · Stoelbeeld · Graphic`)** (zie `docs/adr/0005-drie-lagen-camera-stoelen-graphic.md`):
   - **Camera:** Standpunt, Camerarit of Vrije camera. Een klaargezette Camerarit wacht op zijn beginpunt in Preview (met `▶ Test rit`) en start pas op Live bij `Take` (`Spatie`).
   - **Stoelbeeld:** Losse stoelkleuring (zonder 2D-Graphic) uit 5 bronnen (`Partij(en)`, `Hele set`, `Coalitie`, `Stemming`, `Losse stoelen`) met directe `Kleurovergang` en `Kleurkracht`.
   - **Graphic:** 2D-overlay die met `Camera blijft staan` over een lopende Camerarit of actief Stoelbeeld heen start zonder die te onderbreken.
2. **Vier schermen, elk met één taak** (`regie/schermen.ts`, `deck/SchermBalk.tsx`). Linksboven staat altijd de Uitzendmodus, Tweede Kamer of Provinciale Staten:
   - **Uitzending** en **AR** (`deck/UitzendingScherm.tsx`): één kader (`deck/LiveKader.tsx`), zodat alles op beide schermen op dezelfde plek staat. Links Volgende boven Live, rechts het keuzevak over de hele hoogte, onderin de knoppen (Take, Volledig beeld, Uit beeld, Alles uit). Een klik op een beeld zet het groot over het keuzevak; **Beelden los** zet beide in een eigen venster en geeft het keuzevak de hele breedte. Links in de balk staat de **Takeregel** (`deck/Takeregel.tsx`, `regie/takeuitleg.ts`): wat Take verandert, bijvoorbeeld "SGP erbij · 75 → 78 zetels" met eronder "Haalt de meerderheid · Camera blijft staan". Bij een weigering staat daar waarom. Ernaast verschijnen **Zet live** (nieuwe cijfers) en het herstel. Take begint waar het keuzevak begint en verschuift nooit.
   - Het keuzevak (`deck/Kiezer.tsx`, `regie/keuzes.ts`) opent elk onderwerp direct. Bij Provinciale Staten staan **Favorieten**, **Nederland**, **Provincies**, **Eerste Kamer**, **Duiding** en **Camera** naast het zoekvak. Bij Tweede Kamerverkiezingen vervangt **Tweede Kamer** de drie geografische en parlementaire tabs. AR heeft geen Duiding. De studiocamera's en **Studio zonder AR** staan samen bij **Camera**.
   - Elke hoofdkeuze heeft één `Tegel` met een `Miniatuur` uit de Renderer, zie [ADR 0010](docs/adr/0010-miniaturen-uit-de-voorbeeld-renderer.md). Een weergave of partij kiezen verandert alleen de tegel. Klikken op de tegel zet het gekozen beeld klaar. De ster bewaart die weergave als favoriet. Uitzending en AR hebben elk negen vaste plekken voor de toetsen 1 tot en met 9. Vanaf plek 10 begint een volgende bladzijde (`regie/favorieten.ts`).
   - **AR** (`/ar`) is er alleen in Provinciale Staten met een geladen studio, en heeft als enige de studiocamera's, de zoom, de tracking en de ledwand. Bij Favorieten en bij zoeken staan hier alleen AR-beelden, en op Uitzending al het andere; een cijfertoets kiest de favoriet op die plek van het scherm.
   - **Redactie** (`deck/RedactieScherm.tsx`): links de onderdelen met wat er nog mist, rechts één groot vakje per Partij met de vorige uitslag ernaast. Enter gaat naar het volgende vakje, elk vakje bewaart meteen.
   - **Voorbereiden**: alles hieronder.
   - In Uitzending, AR en Redactie zijn knoppen en vakjes minstens 36 px hoog (hoofdacties 60 px) en letters minstens 12 px, lopende tekst vanaf 14 px. In Voorbereiden zijn gewone knoppen 32 px.
3. **Voorbereiden: OBS Studio Mode-transport:**
   - Edge-to-edge twin **720p Preview & Live monitoren** (`1280×720`) met versleepbare hoogte, 1-klik vergroten en los pop-out venster (`/monitors`).
   - Direct onder elke monitor staan 3 statuschips (`Camera · Stoelen · Graphic`; op de Kaart staat in het midden het Kaartbeeld, in de Studio het AR-paneel) zodat zonder uitlegteksten direct helder is wat er in Preview klaarstaat en wat er Live op zender staat.
   - Eén horizontale transportbalk: **`Beweeg | Fade (duur) | Knip`** · **`TAKE (Spatie)`** · **`Uit beeld (X)`** · **`Kleur uit (Z)`** · **`▾ Meer`** · 20 seconden herstel (`Ctrl+Z`). De status, de Videowand en de klok staan in de schermbalk.
4. **Maken direct in Presets + intuïtieve editor in Vormgeving:**
   - Geen losse `Maken`-tab: in `Presets` staat de **Media Pool (Presets)** links (visuele 16:9 kaarten + 1-klik lijst, drag-and-drop herordenen voor `1–9`, schone contextmenu's) direct naast de **Inspector** rechts (met privé-**Conceptbeeld** over het echte 3D-Zaalbeeld).
   - In `Vormgeving` klappen de monitoren in tot een smalle `38px` rode `LIVE`-balk (met `Uit beeld`-noodrem) voor volledige werkhoogte in de drag-and-snap **Sjabloon-editor** (over echt 3D-Zaalbeeld, Title-safe, magnetisch uitlijnen, anker-presets, `▶ Test animatie`, `Ctrl+Z`/`Ctrl+Shift+Z`, exacte pixels standaard ingeklapt).
5. **Rustig en gecontroleerd uitklapbaar:**
   - Maximaal **1 niveau** uitklapbaarheid (`details.deck-fold` of één dropdown).
   - Geen muren van uitlegtekst, geen dubbele rijen actieknoppen op kaarten.
6. **Live-veiligheid:**
   - `Enter` triggert **nooit** `Take`, en een toets die je vasthoudt telt één keer.
   - In Uitzending en AR werken alleen toetsen die er als knop staan, in Redactie geen enkele.
   - Weigert de server een Preset of Provincie, dan gaat Volgende leeg: Take kan dan niet de vorige keuze live zetten. Take vlak na een keuze wacht op die keuze.
   - Eén woord per handeling: `Zet klaar` (groen), `Take` (rood), `Uit beeld`. `Direct live` staat nooit naast `Zet klaar`.
   - Is de server weg, of 4 seconden stil, dan zegt een rode balk dat en staan de knoppen uit. Een fout in één scherm laat de andere schermen werken (`deck/Vangnet.tsx`).
   - Knopklikken stelen geen focus van `Spatie = Take`.
   - Toetslabels vervagen tijdens het typen (`body.typt`).
   - Camera-paneel start standaard veilig in `Preview`; `Direct live` is een bewuste rode schakelaar.

---

## 2. Kleuren & Oppervlakken (`dashboard/src/deck.css`)

Alleen donker, in neutraal grijs. Het beeld is het helderste op het scherm; de bediening eromheen blijft rustig (keuze William, 2026-12-29).

| Token | Waarde | Gebruik |
| --- | --- | --- |
| `--bg-well` | `#0d0e11` | Achter Volgende en Live: het diepste vlak |
| `--bg-deck` | `#121317` | Hoofdachtergrond |
| `--bg-surface` | `#1a1b20` | Schermbalk, knoppenbalk, zijbalken, zoekvak |
| `--bg-tile` | `#24262c` | Knoppen, invoervelden in Redactie |
| `--bg-elevated` | `#2e3139` | De gekozen stand in een spoor (`.keuzebalk`) |
| `--bg-input` | `#0f1014` | Invoervelden in Voorbereiden |
| `--hairline` | `rgba(255,255,255,0.07)` | Alleen tussen vlakken van dezelfde diepte |
| `--text` / `--text-2` / `--text-3` | `#f4f4f5` / `#a9adb9` / `#8f95a3` | Tekst, bijtekst, korte meta (`>= 4.5:1` op `--bg-tile`) |
| `--amber` | `#efba6a` | Actief scherm, focus, een keuze die blijft staan |
| `--preview-bright` / `--preview-vlak` / `--preview` | `#4fe3a9` / `#14302a` / `#157a55` | Volgende: rand en woord / tegel / knop `Zet klaar` |
| `--live-bright` / `--live-vlak` / `--live` | `#ff6868` / `#371f25` / `#c3323e` | Live: rand en woord / tegel / knop `Take` |

- **Diepte in plaats van kaders.** Een vlak ligt hoger als het lichter is. Een rand is er alleen voor Volgende (groen), Live (rood) en focus.
- **Volgende en Live zijn nooit alleen een kleur**: het woord staat er altijd bij, naast de naam en niet over de tekst in het beeld.
- **Tegel** (`deck/Tegel.tsx`): beeld in 16:9 met de naam eronder. Bij een camera staat de naam in het beeld (`op-beeld`).
- **Miniatuur**: is het beeld van de vorige cijfers, dan is het vaag en donker met "Nieuw beeld volgt".

---

## 3. Typografie & Iconen

- **UI-lettertype:** Self-hosted `@fontsource-variable/archivo` (`Archivo Variable`).
- **Monospace / cijfers:** Self-hosted `@fontsource-variable/jetbrains-mono` (`JetBrains Mono Variable`) met `font-variant-numeric: tabular-nums` voor klok, zetels, tijden, sneltoetsen en coördinaten.
- **Iconen:** `lucide-react` (strakke 12–15px SVG-lijnen).

---

## 4. Werkruimtes in Voorbereiden (onderste paginabalk)

Tweede Kamer: `Presets` · `Zaal & Camera` · `Stemmingen` · `Coalitie` · `Cijfers` · `Vormgeving`
Provinciale Staten: `Presets` · `Zaal & Kaart` · `Meerderheid` · `Cijfers` · `Vormgeving` (geen `Stemmingen`)
- **Systeem** opent als slide-over lade vanuit de statusknop in de schermbalk.
- **Videowand** (alleen Provinciale Staten) opent als lade vanuit de knop Videowand in de schermbalk (Uitzending, AR en Voorbereiden).
- **`/tablet`** hergebruikt exact dezelfde DaVinci Deck-tokens. Tweede Kamer: de T2 2-tabindeling (`Presets` + `Coalitiebouwer`). Provinciale Staten: drie tabs (`Presets` + `Kaart` + `Meerderheid`); Kaart is een aanraakkaart met de 12 Provincies, Heel Nederland en de kleurmodi, Meerderheid de partijtegels met de tellers van Eerste en Tweede Kamer. Aanraakdoelen zijn minstens 56 px (`.aanraak-knop`).
- **`/monitors`** opent de twin 720p Preview & Live monitoren in een los venster voor een tweede scherm.

---

## 5. Sneltoetsen (buiten invoervelden)

In Uitzending en AR alleen `Spatie`, `M`, `X`, `B`, `1–9` en `Ctrl+Z`. In Voorbereiden allemaal.

| Toets | Actie |
| --- | --- |
| `Spatie` | `TAKE` (zet klaargezette Graphic / Stoelbeeld / Camera live) |
| `M` | `Volledig beeld` / `Terug naar tafel`: het AR-paneel springt meteen live naar de Kaart en terug (Provinciale Staten met een Studiopakket) |
| `X` | `Uit beeld` (alleen 2D-Graphic uit Live; 20s Undo) |
| `Z` | `Kleur uit` (alleen Stoelen terug naar blauw leer) |
| `B` | `Bijwerken`, in Uitzending `Zet nieuwe cijfers live` (live Graphic vloeiend bijwerken) |
| `C` | `Opbouw overslaan` |
| `N` | `Cijfers verversen` in Preview |
| `1–9` | Preset 1 t/m 9 klaarzetten in Preview |
| `A–H`, `J–L`, `Q–U` | Standpunt of Camerarit (`Shift` = knip) |
| `V` / `O` / `R` | Vrije camera / Oefenen / Opnemen |
| `Ctrl+Z` | Laatste wis- of Uit beeld-actie terugdraaien (in Vormgeving: canvas-undo) |
