// Presentator-tablet (/tablet) in DaVinci Deck tokens (variant T2):
// - Tweede Kamer: de twee tabs Presets en Coalitiebouwer (ongewijzigd).
// - Provinciale Staten (#72): drie grote tabs Presets, Kaart en Meerderheid.
// De tablet zet alleen klaar in Preview; de Regie drukt op Take (de server weigert Toon).
import { useEffect, useMemo, useState } from "react";
import { doorrekeningMelding, hoogsteSet, setsIn } from "../cijfers/onderdelen";
import { Check, LogOut, RotateCcw, Sparkles } from "lucide-react";
import { EK_MEERDERHEID, TK_MEERDERHEID, TK_ZETELS } from "../coalitie/meerderheid";
import { RegieBron, useRegie } from "../regie/regie";
import type { Toegang } from "../regie/regie";
import { KAARTMODI, NEDERLAND, kaartbeeldCompleet, kaartbeeldNaam, provincieVan, provinciesleutel, wereldVan } from "../regie/kaart";
import { useSvgkaart } from "../regie/svgkaart";
import { presetTitel, statusVan } from "../presets/presets";
import { Schets } from "../presets/Schets";
import type { Kaartmodus } from "../typen/Kaartmodus";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Stand } from "../typen/Stand";
import { Aanraakkaart, Kamerstand, Kamertegels } from "./aanraak";
import {
  geldigeTab,
  kaartOpdracht,
  kaartpartijen,
  standaardKaartpartij,
  tabletKaartbeeld,
  tabletKaartkeuze,
  tabletMeerderheid,
  tabletTabs,
  zichtbareKaartkeuze,
} from "./tablet";
import type { Kaartkeuze, TabletTab } from "./tablet";

const BIJ = "tablet";

const SLEUTEL_KEY = "uitslagavond.tablet.sleutel";
const NAAM_KEY = "uitslagavond.tablet.naam";

export function TabletApp() {
  const [toegang, setToegang] = useState<Toegang | null>(() => {
    const sleutel = localStorage.getItem(SLEUTEL_KEY) || "";
    const werkplek = localStorage.getItem(NAAM_KEY) || "Tablet";
    return sleutel ? { sleutel, werkplek, tablet: true } : null;
  });

  if (!toegang) {
    return (
      <TabletLogin
        opAanmelden={(sleutel, naam) => {
          localStorage.setItem(SLEUTEL_KEY, sleutel);
          localStorage.setItem(NAAM_KEY, naam);
          setToegang({ sleutel, werkplek: naam, tablet: true });
        }}
      />
    );
  }

  return (
    <RegieBron
      toegang={toegang}
      afmelden={() => {
        localStorage.removeItem(SLEUTEL_KEY);
        setToegang(null);
      }}
    >
      <TabletScherm />
    </RegieBron>
  );
}

function TabletScherm() {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const [gekozenTab, setTab] = useState<TabletTab>("presets");
  const tab = geldigeTab(gekozenTab, stand?.uitzendmodus);
  const tabs = tabletTabs(stand?.uitzendmodus);

  const tabletPresets = useMemo(
    () => (stand ? stand.presets.filter((p) => p.op_tablet) : []),
    [stand?.presets],
  );

  const ps = stand?.uitzendmodus === "ProvincialeStaten";
  const kamerSets = stand ? setsIn(stand.cijfers, ps ? "EersteKamer" : "TweedeKamer") : [];
  const coalitieSet = (ps ? hoogsteSet(kamerSets) : undefined) ?? kamerSets[0];
  const gekozen = useMemo(() => {
    const g = stand?.klaar?.graphic;
    if (g && (g.sjabloon === "Coalitie" || g.sjabloon === "Coalitiebalk")) return g.partijen;
    return [] as string[];
  }, [stand?.klaar]);

  const totaal = gekozen.reduce((s, k) => s + (coalitieSet?.zetels[k] ?? 0), 0);

  return (
    <div className="tablet-shell">
      <header className="tablet-bar">
        <div className={`tablet-tabs${ps ? " groot" : ""}`} role="tablist">
          {tabs.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={tab === t.id}
              className={`tablet-tab${tab === t.id ? " active" : ""}`}
              onClick={() => setTab(t.id)}
            >
              {t.id === "presets" ? `Presets (${tabletPresets.length})` : t.naam}
            </button>
          ))}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <span className="chip">
            <span className={`dot ${regie.staat === "verbonden" ? "ok" : "live"}`} />
            {regie.staat === "verbonden" ? "Verbonden" : regie.staat}
          </span>
          <button type="button" className="btn sm ghost" onClick={regie.afmelden} title="Afmelden">
            <LogOut size={14} />
          </button>
        </div>
      </header>

      <main className="tablet-body">
        {!stand ? (
          <div style={{ color: "var(--text-3)", textAlign: "center", padding: 32 }}>Wachten op server…</div>
        ) : tab === "presets" ? (
          tabletPresets.length === 0 ? (
            <div style={{ color: "var(--text-3)", textAlign: "center", padding: 32 }}>
              Nog geen Presets voor de tablet klaargezet door de Regie.
            </div>
          ) : (
            <div className="tablet-grid">
              {tabletPresets.map((p) => {
                const st = statusVan(p, stand);
                return (
                  <button
                    key={p.nummer}
                    type="button"
                    className={`tablet-card${st.live ? " is-live" : st.klaar ? " is-preview" : ""}`}
                    onClick={() => void regie.stuur({ soort: "ZetPresetKlaar", nummer: p.nummer }, "tablet")}
                  >
                    <div className="preset-thumb">
                      {p.zonder_graphic ? (
                        <div className="monitor-placeholder" style={{ background: "#121826", color: "var(--text-2)" }}>
                          <Sparkles size={22} color="var(--amber)" />
                          <span>{p.kaartbeeld ? "Kaartbeeld" : "Stoelbeeld"}</span>
                        </div>
                      ) : (
                        <Schets graphic={p.graphic} kleuren={stand.stijl.kleuren} plattegrond={stand.zaalplattegrond} />
                      )}
                      <div className="preset-thumb-badges">
                        <span className="preset-num">{p.nummer}</span>
                        <div>
                          {st.live && <span className="preset-tally-pill live">LIVE</span>}
                          {st.klaar && <span className="preset-tally-pill preview">KLAAR</span>}
                        </div>
                      </div>
                    </div>
                    <div style={{ padding: "10px 12px", fontWeight: 600, fontSize: 14 }}>{presetTitel(p, stand)}</div>
                  </button>
                );
              })}
            </div>
          )
        ) : tab === "kaart" ? (
          <KaartTab stand={stand} />
        ) : tab === "meerderheid" ? (
          <MeerderheidTab stand={stand} />
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 14, maxWidth: 920, margin: "0 auto" }}>
            <div className="deck-card">
              <div style={{ display: "flex", alignItems: "baseline", justifyContent: "space-between" }}>
                <div style={{ display: "flex", alignItems: "baseline", gap: 10 }}>
                  <span className="mono" style={{ fontSize: 36, fontWeight: 700, color: totaal >= TK_MEERDERHEID ? "var(--preview-bright)" : "var(--text)" }}>
                    {totaal}
                  </span>
                  <span style={{ color: "var(--text-2)" }}>/ {TK_MEERDERHEID} zetels</span>
                  {totaal >= TK_MEERDERHEID && (
                    <span className="chip preview">
                      <Check size={12} /> Meerderheid
                    </span>
                  )}
                </div>
                {gekozen.length > 0 && (
                  <button type="button" className="btn sm" onClick={() => void regie.stuur({ soort: "ZetCoalitie", partijen: [] }, "tablet")}>
                    Wis
                  </button>
                )}
              </div>
            </div>

            <div className="partij-grid" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(156px, 1fr))", gap: 10 }}>
              {stand.cijfers.partijen
                .filter((p) => (coalitieSet?.zetels[p.sleutel] ?? 0) > 0)
                .sort((a, b) => (coalitieSet?.zetels[b.sleutel] ?? 0) - (coalitieSet?.zetels[a.sleutel] ?? 0))
                .map((p) => {
                  const z = coalitieSet?.zetels[p.sleutel] ?? 0;
                  const aan = gekozen.includes(p.sleutel);
                  return (
                    <button
                      key={p.sleutel}
                      type="button"
                      className={`partij-btn${aan ? " active" : ""}`}
                      style={{ minHeight: 48, padding: "10px 12px", justifyContent: "space-between", fontSize: 14 }}
                      onClick={() => {
                        const nieuw = aan ? gekozen.filter((x) => x !== p.sleutel) : [...gekozen, p.sleutel];
                        void regie.stuur({ soort: "ZetCoalitie", partijen: nieuw }, "tablet");
                      }}
                    >
                      <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
                        <span className="partij-swatch" style={{ background: p.kleur, width: 14, height: 14 }} />
                        <span>{p.kort || p.naam}</span>
                      </span>
                      <span className="mono" style={{ fontWeight: 700 }}>{z}</span>
                    </button>
                  );
                })}
            </div>
          </div>
        )}
      </main>
    </div>
  );
}

/** Kaart (Provinciale Staten): elke tik zet Standpunt en Kaartbeeld samen klaar in Preview. */
function KaartTab({ stand }: { stand: Stand }) {
  const regie = useRegie();
  const svg = useSvgkaart(regie.sleutel);
  const [partijGeheugen, setPartijGeheugen] = useState<string | null>(null);
  const [eigen, setEigen] = useState<Kaartkeuze | null>(null);

  const { keuze, bevestigd } = zichtbareKaartkeuze(tabletKaartkeuze(stand), eigen);
  useEffect(() => {
    if (bevestigd) setEigen(null);
  }, [bevestigd]);
  const basis = stand.klaar_kaartbeeld ?? stand.ether_kaartbeeld;
  const partijen = kaartpartijen(stand.cijfers);
  const metPartij = KAARTMODI.find((m) => m.id === keuze.modus)?.metPartij ?? false;
  const partij = keuze.partij ?? partijGeheugen ?? standaardKaartpartij(stand.cijfers);

  const klaarLetter = stand.camera.klaar_standpunt;
  const klaarOpKaart = !!klaarLetter && wereldVan(stand, klaarLetter) === "Kaart" ? klaarLetter : null;
  const liveLetter = !stand.camera.vrij && wereldVan(stand, stand.camera.standpunt) === "Kaart" ? stand.camera.standpunt : null;
  const binnen = (o: Onderdeel) => !!hoogsteSet(setsIn(stand.cijfers, o));
  const naamVan = (letter: string | null) => stand.standpunten.find((s) => s.letter === letter)?.naam ?? letter;

  function zetKlaar(standpunt: string, modus: Kaartmodus, p: string | null) {
    const kb = tabletKaartbeeld(basis, modus, p);
    if (!kaartbeeldCompleet(kb)) return;
    if (kb.partij) setPartijGeheugen(kb.partij);
    const tik = { standpunt, modus, partij: kb.partij ?? null };
    setEigen(tik);
    void regie.stuur(kaartOpdracht(standpunt, kb), BIJ).then((a) => {
      if (!a.uitgevoerd) setEigen((nu) => (nu === tik ? null : nu));
    });
  }

  const nlKlas = liveLetter === NEDERLAND ? " is-live" : klaarOpKaart === NEDERLAND ? " is-preview" : "";

  return (
    <div className="tablet-kaart">
      <div className="tablet-kaart-kaart">
        <Aanraakkaart
          svg={svg}
          preview={provincieVan(stand, klaarOpKaart)}
          live={provincieVan(stand, liveLetter)}
          binnen={binnen}
          opTik={(o) => zetKlaar(provinciesleutel(o), keuze.modus, partij)}
          label="Kaart van Nederland: tik op een Provincie om haar klaar te zetten"
        />
      </div>
      <aside className="tablet-kaart-paneel">
        {regie.melding?.bij === BIJ && <p className="melding-balk" role="alert">{regie.melding.tekst}</p>}
        <button
          type="button"
          className={`aanraak-knop aanraak-nl${nlKlas}`}
          aria-pressed={keuze.standpunt === NEDERLAND}
          onClick={() => zetKlaar(NEDERLAND, keuze.modus, partij)}
        >
          Heel Nederland
        </button>

        <div className="aanraak-groep" role="group" aria-label="Kleurmodus">
          <span className="aanraak-label">Kleurmodus</span>
          <div className="aanraak-modi">
            {KAARTMODI.map((m) => (
              <button
                key={m.id}
                type="button"
                aria-pressed={keuze.modus === m.id}
                disabled={m.metPartij && !partij}
                className={`aanraak-knop${keuze.modus === m.id ? " active" : ""}`}
                onClick={() => zetKlaar(keuze.standpunt, m.id, partij)}
              >
                {m.naam}
              </button>
            ))}
          </div>
        </div>

        {metPartij && (
          <div className="aanraak-groep" role="group" aria-label="Partij">
            <span className="aanraak-label">Partij</span>
            <div className="aanraak-partijen">
              {partijen.map((p) => (
                <button
                  key={p.sleutel}
                  type="button"
                  aria-pressed={partij === p.sleutel}
                  className={`aanraak-knop aanraak-partij${partij === p.sleutel ? " active" : ""}`}
                  onClick={() => zetKlaar(keuze.standpunt, keuze.modus, p.sleutel)}
                >
                  <span className="partij-swatch" style={{ background: p.kleur }} />
                  <span>{p.kort || p.naam}</span>
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="tablet-kaart-status" role="status">
          <span className="chip preview">Preview</span>
          <span>
            {klaarOpKaart || stand.klaar_kaartbeeld
              ? [klaarOpKaart && naamVan(klaarOpKaart), stand.klaar_kaartbeeld && kaartbeeldNaam(stand.klaar_kaartbeeld, stand.cijfers.partijen)]
                .filter(Boolean)
                .join(" · ")
              : "Niets klaargezet"}
          </span>
          <span className="tablet-kaart-take">De Regie drukt op Take</span>
        </div>
      </aside>
    </div>
  );
}

/** Meerderheid (Provinciale Staten): Herstel Kabinet en partijtegels met EK- en TK-zetels. */
function MeerderheidTab({ stand }: { stand: Stand }) {
  const regie = useRegie();
  const m = tabletMeerderheid(stand);
  const gekozen = new Set(m.gekozen);
  const bron =
    m.bron === "doorrekening"
      ? "Doorrekening: alle 12 Provincies binnen"
      : m.set
        ? `Eerste Kamer: ${m.set.label}`
        : "Nog geen Eerste Kamer-cijfers";

  return (
    <div className="tablet-meerderheid">
      {regie.melding?.bij === BIJ && <p className="melding-balk" role="alert">{regie.melding.tekst}</p>}
      <div className="tablet-meerderheid-kop">
        <div className="tablet-meerderheid-bron">
          <span className={`chip${m.bron === "doorrekening" ? " preview" : ""}`}>{bron}</span>
          {m.bron !== "doorrekening" && <span className="tablet-meerderheid-uitleg">{doorrekeningMelding(stand.cijfers)}</span>}
        </div>
        <button
          type="button"
          className="aanraak-knop"
          disabled={!stand.kabinet?.length}
          title={stand.kabinet?.length ? undefined : "De Regie heeft nog geen Kabinet ingesteld"}
          onClick={() => void regie.stuur({ soort: "HerstelKabinet" }, BIJ)}
        >
          <RotateCcw size={18} /> Herstel Kabinet
        </button>
      </div>
      <div className="tablet-meerderheid-kamers">
        <Kamerstand naam="Eerste Kamer" aantal={m.set ? m.telling.ek : undefined} drempel={EK_MEERDERHEID} capaciteit={75}
          tegels={m.tegels} gekozen={gekozen} kamer="ek" />
        <Kamerstand naam="Tweede Kamer" aantal={m.tk ? m.telling.tk : undefined} drempel={TK_MEERDERHEID} capaciteit={TK_ZETELS}
          tegels={m.tegels} gekozen={gekozen} kamer="tk" />
      </div>
      {m.tegels.length === 0 ? (
        <p className="aanraak-leeg">Nog geen Partijen met Zetels.</p>
      ) : (
        <Kamertegels
          tegels={m.tegels}
          gekozen={gekozen}
          opTik={(partij) => void regie.stuur({ soort: "WisselCoalitiePartij", partij }, BIJ)}
        />
      )}
    </div>
  );
}

function TabletLogin({ opAanmelden }: { opAanmelden: (sleutel: string, naam: string) => void }) {
  const [naam, setNaam] = useState("Presentator");
  const [sleutel, setSleutel] = useState("");
  return (
    <div className="login-screen">
      <form
        className="login-card"
        onSubmit={(e) => {
          e.preventDefault();
          if (sleutel.trim()) opAanmelden(sleutel.trim(), naam.trim() || "Tablet");
        }}
      >
        <h1 style={{ fontSize: 18, fontWeight: 700 }}>Presentator-tablet</h1>
        <div className="field">
          <label>Naam</label>
          <input className="input" value={naam} onChange={(e) => setNaam(e.target.value)} />
        </div>
        <div className="field">
          <label>Gedeelde sleutel</label>
          <input className="input" type="password" value={sleutel} onChange={(e) => setSleutel(e.target.value)} autoFocus />
        </div>
        <button type="submit" className="btn lg amber" disabled={!sleutel.trim()}>
          Verbinden
        </button>
      </form>
    </div>
  );
}
