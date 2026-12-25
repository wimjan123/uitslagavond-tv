# uitslagavond-tv

## Merge rule

Agents may merge their own PRs into `main` freely once required checks pass (owner decision, 2026-11-20).

## Deployment

The server and the Renderers run as plain programs on studio machines at a broadcaster, on the studio network, not in containers: the server reads a gamepad and the Renderers need the GPU and HDMI outputs directly.

## Agent skills

### Issue tracker

Issues live in the GitHub Issues of this repository, used through the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default triage labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

### Compute and build caches

Build and test commands without double-Bevy rebuilds or worktree lock waits. See `docs/agents/compute.md`.

## Design

- `PRODUCT.md`: product context for design work (users, laptop setup, fastest actions).
- `DESIGN.md`: the visual system of the Regie dashboard and `/tablet`, design **DaVinci Deck** (clean-slate rebuild in `dashboard/src/deck.css`, replacing the legacy "Studio" / "Omroepsoftware" / "Mengpaneel" CSS layers).

## Regels met automatische controle

| Regel | Afdwinging |
| --- | --- |
| Kies automatisch alleen actuele uitslagen met zetels. Bij Meerderheid op de Videowand en tablet gaat de Doorrekening voor. | `Cijfers::hoogste_set` en `hoogsteSet`. CI draait `crates/gedeeld/tests/integratie/videowand.rs` en `dashboard/src/tablet/tablet.test.ts`. |
| Gebruik het actieve zaalprofiel voor Sjablonen en Stoelkleuren. De zittende Tweede Kamer uit Open Data heeft haar eigen vaste omvang. | `vul_in_voor` en `stoelkleuren_voor` vereisen het profiel. `Kamerteller::zittende_tweede_kamer` levert teller en schaal samen. CI draait `stemming_sjablonen.rs`, `videowand.rs` en de beeldproef voor Meerderheid. |
| Zet een provincie met haar uitslag in één opdracht klaar. Geef bij Take vanuit de Regie de versie van het hele Voorbeeld mee. | `ZetProvincieKlaar` koppelt zoom, partijkleur en Provincie in staven. `RegieOpdracht` vereist een versie en `Stand::voer_uit` controleert die. CI test dit in `ar.rs`, `tablet.rs`, `drie_lagen.rs`, `videowand.rs` en `knoppen.rs`. |
| Zet de camera in de virtuele studio nooit van zijn plek: het beeld uit het Studiopakket klopt alleen vanaf dat punt. | `NaAankomst::Statief`, `studiobeweging` en `op_statief` in `crates/gedeeld/src/ar.rs`. CI draait `crates/gedeeld/tests/integratie/ar.rs`. |
| Toon geen AR-paneel als de tracking de camera kwijt is, ook niet na een knip. | `Status::Kwijt` in `crates/tracking`. CI draait `crates/tracking/tests/studio.rs`. |
| Laat bij de wissel tussen het AR-paneel en de Kaart het land zelf vliegen, zonder zichtbare overname, in beide richtingen. | `vlucht` in `crates/renderer/src/ar.rs` en `ZetArVolledig` in `crates/gedeeld/src/ar.rs`. CI draait `crates/gedeeld/tests/integratie/ar.rs`, de tests in `ar.rs` en de beeldproef `proef_ar.rs`. |
| Laat elke camerabeweging in elke Zaal echt en rustig bewegen: binnen de ruimte, onder 2,5 m per seconde en zonder zwaai naar het beginpunt. | `Zaalprofiel::eigen_baan` in `crates/gedeeld/src/camera.rs` en `kies_standpunt` in `crates/gedeeld/src/lib.rs`. CI draait `ook_zonder_banen_in_het_zaalprofiel_beweegt_elke_camerabeweging_rustig` en `crates/gedeeld/tests/integratie/drie_lagen.rs`. |
| Stop het Provincierondje zodra de Regie zelf iets live zet of uit beeld haalt. | `Stand::stopt_ronde` in `crates/gedeeld/src/ronde.rs`. CI draait `crates/gedeeld/tests/integratie/ronde.rs`. |
| Laat een vaste studiocamera hooguit langzaam één kant op zoomen en dan stilstaan, zoals een cameraman. Nooit heen en weer, en geen sprong terug bij Take op dezelfde camera. | `studiobeweging` in `crates/gedeeld/src/ar.rs` en `Spoor::blijf_op_statief` in `crates/server/src/camera.rs`. CI draait `crates/gedeeld/tests/integratie/ar.rs` en de tests in `camera.rs`. |
| Laat op een podiumcamera niets vóór de tafel boven het tafelblad uitkomen: de presentator en de gasten blijven in beeld. | `Indeling` in `crates/renderer/src/ar/podium.rs`. CI draait de tests in `podium.rs` en de beeldproef `proef_ar.rs`. |
| Laat bij een Podiumbeeld elk vlak dezelfde Zetels tellen: het glas, de streepjes op de vloer, de poster en de lijst. | `Stand::podiumbeeld` in `crates/gedeeld/src/podiumbeeld.rs`. CI draait `crates/gedeeld/tests/integratie/duiding.rs`. |
| Eén keuze op Uitzending of AR vervangt alles wat klaarstaat, zodat Take nooit twee beelden tegelijk live zet. | `Opdracht::KiesGraphic`, `ZetArKlaar` en `ZetKaartKlaar`. CI draait `crates/gedeeld/tests/integratie/duiding.rs` en `dashboard/src/regie/keuzes.test.ts`. |
| Draai builds en tests op boat via `~/.claude/skills/boat-machine/boat-build.sh` (`-- 'cargo test --locked -p gedeeld -p server'`, `-- 'cargo test --locked -p renderer'`, `--get dashboard/dist/ -- 'cd dashboard && npm ci --no-audit --no-fund && npm run typecheck && npm test && npm run build'`, `-- 'uv run --script scripts/test-kaartbestand.py && uv run --script scripts/test-kiesraad-naar-invoer.py'`), behalve lokale GPU/Zaal-runs. Gemeten 2026-12-25 op `large`: Rust koud 628 s, warm 32-39 s (`gedeeld`+`server`) / 13-20 s (`renderer`); dashboard koud 6 s, warm 3-4 s; Python koud 8 s, warm 5-6 s. | `.boat-build`; enforced by `boat-build.sh lint`. |
