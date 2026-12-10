// Kaart (NL) in de werkruimte Zaal & Kaart (Provinciale Staten):
// - Links: klikbare SVG-kaart van de 12 Provincies en de Kaart-Standpunten. Een klik zet de camera
//   veilig klaar in Preview; Live gaat pas bij Take (met automatische Fade vanuit de Zaal).
// - Rechts: het Kaartbeeld met de vier kleurmodi, de gekozen Partij of vergelijking, en legenda en
//   labels aan of uit. Zet klaar, Direct live of Bewaar Preset.
import { useMemo, useState } from "react";
import { Map as KaartIcoon, Palette, Radio, Save, Send } from "lucide-react";
import { doetMee, hoogsteSet, onderdelen, provincies, setsIn } from "../cijfers/onderdelen";
import { useRegie } from "../regie/regie";
import { CAMERA, zetCameraKlaar, zetKaartbeeldDirect, zetKaartbeeldKlaar } from "../regie/take";
import {
  KAARTMODI,
  NEDERLAND,
  kaartbeeldCompleet,
  kaartbeeldNaam,
  provincieVan,
  provinciesleutel,
  wereldVan,
} from "../regie/kaart";
import { useSvgkaart } from "../regie/svgkaart";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Kaartmodus } from "../typen/Kaartmodus";
import type { Onderdeel } from "../typen/Onderdeel";

/** Korte codes op de kaart en de tegels, zoals de provinciebalk in Regie. */
export const PROVINCIECODE: Record<string, string> = {
  PV20: "GR", PV21: "FR", PV22: "DR", PV23: "OV", PV24: "FL", PV25: "GE",
  PV26: "UT", PV27: "NH", PV28: "ZH", PV29: "ZE", PV30: "NB", PV31: "LI",
};

export function KaartWerkruimte() {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const svg = useSvgkaart(regie.sleutel);
  const begin = stand?.klaar_kaartbeeld ?? stand?.ether_kaartbeeld;

  const [modus, setModus] = useState<Kaartmodus>(begin?.modus ?? "GrootstePartij");
  const [partij, setPartij] = useState<string>(begin?.partij ?? "");
  const [vergelijkJaar, setVergelijkJaar] = useState<number | null>(begin?.vergelijk_jaar ?? null);
  const [legenda, setLegenda] = useState<boolean>(begin?.legenda ?? true);
  const [labels, setLabels] = useState<boolean>(begin?.labels ?? true);
  const [naam, setNaam] = useState<string>("");

  const kaartbeeld: Kaartbeeld = useMemo(() => {
    const metPartij = KAARTMODI.find((m) => m.id === modus)?.metPartij ?? false;
    return {
      modus,
      partij: metPartij && partij ? partij : undefined,
      vergelijk_jaar: modus === "WinstEnVerlies" && vergelijkJaar ? vergelijkJaar : undefined,
      legenda,
      labels,
      label: naam.trim() || undefined,
    };
  }, [modus, partij, vergelijkJaar, legenda, labels, naam]);

  if (!stand) return null;

  const cijfers = stand.cijfers;
  const metPartij = KAARTMODI.find((m) => m.id === modus)?.metPartij ?? false;
  const compleet = kaartbeeldCompleet(kaartbeeld);
  const kaartPartijen = cijfers.partijen.filter((p) => provincies.some((o) => doetMee(p, o)));
  const jaren = [...new Set(
    provincies.flatMap((o) => setsIn(cijfers, o))
      .filter((s) => s.historisch && s.soort === "uitslag" && s.jaar)
      .map((s) => s.jaar as number),
  )].sort((a, b) => b - a);

  const klaarLetter = stand.camera.klaar_standpunt;
  const liveOpKaart = !stand.camera.vrij && wereldVan(stand, stand.camera.standpunt) === "Kaart";
  const liveLetter = liveOpKaart ? stand.camera.standpunt : null;
  const klaarProvincie = provincieVan(stand, klaarLetter);
  const liveProvincie = provincieVan(stand, liveLetter);
  const kaartStandpunten = stand.standpunten.filter((s) => s.wereld === "Kaart");
  const kaartRitten = stand.cameraritten.filter((r) => r.wereld === "Kaart");
  const binnen = (o: Onderdeel) => !!hoogsteSet(setsIn(cijfers, o));

  function zetKlaar(letter: string) {
    zetCameraKlaar(regie, letter);
  }

  function tegelKlas(letter: string) {
    if (letter === liveLetter) return " is-live";
    if (letter === klaarLetter) return " is-preview";
    return "";
  }

  function provincieKlas(o: Onderdeel) {
    const klassen = ["kaart-provincie"];
    if (binnen(o)) klassen.push("binnen");
    if (o === liveProvincie) klassen.push("is-live");
    if (o === klaarProvincie) klassen.push("is-preview");
    return klassen.join(" ");
  }

  const [vx, vy, vb, vh] = svg?.view_box ?? [0, 0, 1, 1];
  const letterHoogte = vh * 0.034;

  return (
    <div className="zaal-grid">
      {/* LINKS: SVG-kaart en Kaart-Standpunten */}
      <div className="zaal-col">
        <div className="pane-head">
          <div className="pane-title">
            <KaartIcoon size={14} />
            <span>Kaart van Nederland</span>
          </div>
          <span className="chip preview" title="Een klik zet de camera klaar in Preview; Live gaat pas bij Take">
            Klik zet klaar in Preview
          </span>
        </div>

        <div className="zaal-scroll">
          {regie.melding?.bij === CAMERA && <div className="melding-balk">{regie.melding.tekst}</div>}

          <div className="plattegrond-wrap kaart-wrap">
            {svg ? (
              <svg viewBox={`${vx} ${vy} ${vb} ${vh}`} role="group" aria-label="Kaart van Nederland: klik op een Provincie om in te zoomen">
                {svg.provincies.map((p) => (
                  <path
                    key={p.code}
                    d={p.pad}
                    fillRule="evenodd"
                    className={provincieKlas(p.code)}
                    role="button"
                    tabIndex={0}
                    aria-label={`Zet ${p.naam} klaar in Preview`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => zetKlaar(provinciesleutel(p.code))}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") zetKlaar(provinciesleutel(p.code));
                    }}
                  >
                    <title>{p.naam}</title>
                  </path>
                ))}
                {svg.provincies.map((p) => (
                  <text
                    key={`${p.code}-code`}
                    x={p.labelpunt[0]}
                    y={p.labelpunt[1] + letterHoogte * 0.35}
                    fontSize={letterHoogte}
                    className="kaart-code"
                  >
                    {PROVINCIECODE[p.code] ?? p.code}
                  </text>
                ))}
              </svg>
            ) : (
              <p className="kaart-leeg">De kaart wordt geladen…</p>
            )}
          </div>

          <div className="field">
            <label>Kaart-Standpunten</label>
            <div className="cam-grid">
              {kaartStandpunten.map((sp) => {
                const o = sp.provincie;
                return (
                  <button
                    key={sp.letter}
                    type="button"
                    className={`cam-tile${tegelKlas(sp.letter)}`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => zetKlaar(sp.letter)}
                    title={`Zet ${sp.naam} klaar in Preview`}
                  >
                    <span className="cam-tile-name">{sp.naam}</span>
                    {o ? (
                      <span className="kaart-tegel-code">
                        <span className={`kaart-stip${binnen(o) ? " binnen" : ""}`} title={binnen(o) ? "Cijfers binnen" : "Nog geen cijfers"} />
                        {PROVINCIECODE[o]}
                      </span>
                    ) : (
                      sp.letter === NEDERLAND && <span className="kaart-tegel-code">NL</span>
                    )}
                  </button>
                );
              })}
              {kaartRitten.map((r) => (
                <button
                  key={r.letter}
                  type="button"
                  className={`cam-tile${tegelKlas(r.letter)}`}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => zetKlaar(r.letter)}
                >
                  <span className="cam-tile-name">{r.naam}</span>
                </button>
              ))}
            </div>
          </div>
          {klaarLetter && wereldVan(stand, klaarLetter) === "Kaart" && (
            <div>
              <button type="button" className="btn sm ghost" onMouseDown={(e) => e.preventDefault()} onClick={() => zetCameraKlaar(regie, null)}>
                Wis klaargezette camera
              </button>
            </div>
          )}
        </div>
      </div>

      {/* RECHTS: Kaartbeeld */}
      <div className="zaal-col" style={{ background: "var(--bg-surface)" }}>
        <div className="pane-head">
          <div className="pane-title">
            <Palette size={14} color="var(--amber)" />
            <span>Kaartbeeld</span>
          </div>
          {stand.klaar_kaartbeeld && (
            <button type="button" className="btn sm ghost" onMouseDown={(e) => e.preventDefault()} onClick={() => zetKaartbeeldKlaar(regie, null)}>
              Wis klaargezet Kaartbeeld
            </button>
          )}
        </div>

        <div className="zaal-scroll">
          <div className="field">
            <label>Kleurmodus</label>
            <div className="seg kaart-modi" role="group" aria-label="Kleurmodus">
              {KAARTMODI.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  aria-pressed={modus === m.id}
                  className={modus === m.id ? "active amber" : ""}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => setModus(m.id)}
                >
                  {m.naam}
                </button>
              ))}
            </div>
          </div>

          {metPartij && (
            <div className="field">
              <label>
                <span>Partij</span>
                {!partij && <span className="kaart-hint">Kies een Partij</span>}
              </label>
              <div className="partij-grid">
                {kaartPartijen.map((p) => (
                  <button
                    key={p.sleutel}
                    type="button"
                    aria-pressed={partij === p.sleutel}
                    className={`partij-btn${partij === p.sleutel ? " active" : ""}`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => setPartij(p.sleutel)}
                  >
                    <span className="partij-swatch" style={{ background: p.kleur }} />
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{p.kort || p.naam}</span>
                  </button>
                ))}
                {kaartPartijen.length === 0 && <span className="kaart-hint">Nog geen Partijen in de Provincies</span>}
              </div>
            </div>
          )}

          {modus === "WinstEnVerlies" && (
            <div className="field">
              <label>Vergelijk met</label>
              <select
                className="select"
                value={vergelijkJaar ?? ""}
                onChange={(e) => setVergelijkJaar(e.target.value ? Number(e.target.value) : null)}
              >
                <option value="">Vergelijkingsset per Provincie</option>
                {jaren.map((j) => (
                  <option key={j} value={j}>
                    Uitslag {j}
                  </option>
                ))}
              </select>
            </div>
          )}

          <div className="field">
            <label>In beeld</label>
            <div className="seg" role="group" aria-label="Legenda en labels">
              <button
                type="button"
                aria-pressed={legenda}
                className={legenda ? "active amber" : ""}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setLegenda((v) => !v)}
              >
                Legenda
              </button>
              <button
                type="button"
                aria-pressed={labels}
                className={labels ? "active amber" : ""}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setLabels((v) => !v)}
              >
                Labels (naam en waarde)
              </button>
            </div>
          </div>

          <div className="field">
            <label>Label / Preset-naam (optioneel)</label>
            <input
              className="input sm"
              maxLength={80}
              value={naam}
              onChange={(e) => setNaam(e.target.value)}
              placeholder={kaartbeeldNaam({ ...kaartbeeld, label: undefined }, cijfers.partijen)}
            />
          </div>

          <div className="kaart-status">
            <span>Provincies met cijfers</span>
            <span className="mono">{provincies.filter(binnen).length} / 12</span>
          </div>
          <div className="kaart-provincielijst">
            {provincies.map((o) => (
              <span key={o} className={`kaart-tegel-code${binnen(o) ? "" : " leeg"}`} title={onderdelen[o].naam}>
                <span className={`kaart-stip${binnen(o) ? " binnen" : ""}`} />
                {PROVINCIECODE[o]}
              </span>
            ))}
          </div>
        </div>

        <div className="inspector-footer">
          <button
            type="button"
            className="btn sm"
            disabled={!compleet}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() =>
              void regie.stuur(
                {
                  soort: "BewaarPresetUitgebreid",
                  naam: kaartbeeldNaam(kaartbeeld, cijfers.partijen),
                  kaartbeeld,
                  standpunt: klaarLetter && wereldVan(stand, klaarLetter) === "Kaart" ? klaarLetter : undefined,
                },
                CAMERA,
              )
            }
          >
            <Save size={13} />
            Bewaar Preset
          </button>
          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className="btn sm danger-outline"
              disabled={!compleet}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => zetKaartbeeldDirect(regie, kaartbeeld)}
              title="Kleurt de Kaart direct op Live zonder Take"
            >
              <Radio size={12} />
              Direct live
            </button>
            <button
              type="button"
              className="btn sm preview"
              disabled={!compleet}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => zetKaartbeeldKlaar(regie, kaartbeeld)}
            >
              <Send size={13} />
              Zet klaar
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
