// Cijfers-werkruimte (DaVinci Deck):
// 3-koloms snelle zetelinvoer (Enter bevestigt, Esc herstelt), vergrendelen, nieuwe set aanmaken,
// multi-Werkplek bewerkingsmelding en Partijen-beheer.
import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, Lock, Plus, RefreshCw, TriangleAlert, Unlock, Users } from "lucide-react";
import { useRegie } from "../regie/regie";
import { inUitslagindeling } from "../cijfers/cijfers";
import { bronsoorten, doetMee, doorrekeningMelding, hoogsteSet, onderdelen, provincialeDoorrekenbron, provincies, setsIn, som, vergelijkingsset, zetelaantal } from "../cijfers/onderdelen";
import type { Cijfers } from "../typen/Cijfers";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Uitslagsortering } from "../typen/Uitslagsortering";
import type { Cijferset } from "../typen/Cijferset";
import type { KcniUitslag } from "../typen/KcniUitslag";
import type { Soort } from "../typen/Soort";

const BIJ = "cijfers";

const PS_ONDERDELEN: Onderdeel[] = ["EersteKamer", ...provincies];
const BEWERKBARE_BRONSOORTEN = Object.entries(bronsoorten).filter(([soort]) => soort !== "doorrekening");

function OnderdelenBalk({ cijfers, actief, kies }: {
  cijfers: Cijfers;
  actief: Onderdeel;
  kies: (onderdeel: Onderdeel) => void;
}) {
  const regie = useRegie();
  const opgehaald = regie.stand?.stand.kamer.laatste_ophaal?.opgehaald;
  const [aangevraagdBij, zetAangevraagdBij] = useState<string>();
  const aangevraagd = aangevraagdBij === (opgehaald ?? "");
  return (
    <nav className="cijfers-zijbalk" aria-label="Onderdelen verkiezingscijfers">
      {PS_ONDERDELEN.map((onderdeel) => {
        const provinciaal = onderdeel.startsWith("PV");
        const doorrekenbron = provinciaal ? provincialeDoorrekenbron(cijfers, onderdeel) : undefined;
        const sets = setsIn(cijfers, onderdeel);
        const set = doorrekenbron ? sets.find((s) => s.id === doorrekenbron.set) : hoogsteSet(sets);
        const naam = onderdelen[onderdeel].naam;
        const bron = doorrekenbron?.naam ?? (set ? bronsoorten[set.soort].naam : "Nog geen cijfers");
        const totaal = set ? som(set) : null;
        const aantal = zetelaantal(cijfers, onderdeel);
        return (
          <div key={onderdeel}>
            <button type="button" className="cijfers-onderdeel" aria-current={actief === onderdeel}
              onClick={() => kies(onderdeel)}>
              <span className="cijfers-onderdeel-naam">{naam}</span>
              <span className="cijfers-onderdeel-bron">{bron}</span>
              {totaal !== null && (
                <span className={`cijfers-onderdeel-som mono ${totaal === aantal ? "klopt" : "wijkt-af"}`}
                  aria-label={`${totaal} van ${aantal} zetels`}>
                  {totaal === aantal ? <Check size={11} /> : <TriangleAlert size={11} />}
                  {totaal}/{aantal}
                </span>
              )}
              {set && (set.vergrendeld
                ? <Lock size={11} aria-label="Vergrendeld" />
                : <Unlock size={11} aria-label="Bewerkbaar" className="cijfers-open-slot" />)}
            </button>
            {onderdeel === "EersteKamer" && (
              <div className="cijfers-doorrekening" role="status">
                <strong>Doorrekening</strong>
                <span className={Object.keys(cijfers.doorrekening?.ontbrekend ?? {}).length ? "cijfers-doorrekening-wacht" : undefined}>
                  {doorrekeningMelding(cijfers)}
                </span>
                <small>Caribische kiescolleges tellen niet mee.</small>
                <small>{cijfers.kcni_uitslag ? "Kiezers in het buitenland tellen mee." : "Kiezers in het buitenland: nog geen uitslag."}</small>
              </div>
            )}
          </div>
        );
      })}
      <details className="deck-fold cijfers-kiescollege">
        <summary><ChevronDown size={12} /> Kiescollege en Stemwaarden</summary>
        <div className="deck-fold-body cijfers-kiesinstellingen">
          <small>Stemwaarden 2027 · indicaties</small>
          {provincies.map((provincie) => {
            const waarde = cijfers.doorrekening?.stemwaarden[provincie];
            return waarde !== undefined && <StemwaardeInvoer key={provincie} provincie={provincie} waarde={waarde} />;
          })}
          <KcniInvoer key={JSON.stringify(cijfers.kcni_uitslag)} cijfers={cijfers} />
        </div>
      </details>
      <div className="cijfers-kamerregel">
        <button type="button" className="cijfers-onderdeel" aria-current={actief === "TweedeKamer"}
          onClick={() => kies("TweedeKamer")}>
          <span className="cijfers-onderdeel-naam">Tweede Kamer</span>
          <span className="cijfers-onderdeel-bron">Alleen lezen</span>
          <Lock size={11} />
        </button>
        <div className="cijfers-open-data">
          <button type="button" className="btn sm" onClick={async () => {
            const antwoord = await regie.stuur({ soort: "VerversOpenData" }, BIJ);
            if (antwoord.uitgevoerd) zetAangevraagdBij(opgehaald ?? "");
          }}>
            <RefreshCw size={12} /> Ververs Open Data
          </button>
          {aangevraagd && <small role="status">Verversing aangevraagd</small>}
        </div>
      </div>
    </nav>
  );
}

function StemwaardeInvoer({ provincie, waarde }: { provincie: Onderdeel; waarde: number }) {
  const regie = useRegie();
  const naam = onderdelen[provincie].naam;
  return (
    <label className="cijfers-stemwaarderegel">
      {naam}
      <input key={waarde} className="input sm mono" type="number" min={1} max={65535}
        aria-label={`Stemwaarde ${naam}`} defaultValue={waarde}
        onBlur={async ({ currentTarget: veld }) => {
          if (veld.valueAsNumber === waarde) return;
          if (!Number.isInteger(veld.valueAsNumber) || !veld.checkValidity()) {
            veld.value = String(waarde);
            return;
          }
          const antwoord = await regie.stuur({ soort: "ZetStemwaarde", provincie, stemwaarde: veld.valueAsNumber }, BIJ);
          if (!antwoord.uitgevoerd) veld.value = String(waarde);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") e.currentTarget.value = String(waarde);
          if (e.key === "Enter" || e.key === "Escape") {
            e.preventDefault();
            e.currentTarget.blur();
          }
        }}
      />
    </label>
  );
}

function KcniInvoer({ cijfers }: { cijfers: Cijfers }) {
  const regie = useRegie();
  const [stemwaarde, setStemwaarde] = useState(cijfers.kcni_uitslag?.stemwaarde ?? 0);
  const [zetels, setZetels] = useState<KcniUitslag["zetels"]>(cijfers.kcni_uitslag?.zetels ?? {});
  const partijen = cijfers.partijen.filter((p) => doetMee(p, "EersteKamer") || p.sleutel in zetels);
  const totaal = Object.values(zetels).reduce((som, z) => som + z, 0);

  return (
    <form className="cijfers-kcni" onSubmit={(e) => {
      e.preventDefault();
      void regie.stuur({
        soort: "ZetKcniUitslag",
        uitslag: { stemwaarde, zetels: Object.fromEntries(Object.entries(zetels).filter(([, z]) => z > 0)) },
      }, BIJ);
    }}>
      <strong>Kiezers in het buitenland (KCNI)</strong>
      <label className="cijfers-stemwaarderegel">
        Stemwaarde
        <input className="input sm mono" type="number" required min={1} max={65535}
          value={stemwaarde || ""} onChange={(e) => setStemwaarde(e.target.valueAsNumber || 0)} />
      </label>
      {partijen.map((p) => (
        <label className="cijfers-stemwaarderegel" key={p.sleutel}>
          {p.kort || p.naam}
          <input className="input sm mono" aria-label={`KCNI-zetels ${p.naam}`}
            type="number" min={0} max={55} value={zetels[p.sleutel] ?? ""}
            onChange={(e) => setZetels({ ...zetels, [p.sleutel]: e.target.valueAsNumber || 0 })} />
        </label>
      ))}
      <div className="cijfers-kcni-acties">
        <button className="btn sm amber" type="submit" disabled={!stemwaarde || totaal < 1 || totaal > 55}>
          Neem {totaal} zetels mee
        </button>
        {cijfers.kcni_uitslag && (
          <button className="btn sm" type="button" onClick={() => void regie.stuur({ soort: "ZetKcniUitslag", uitslag: null }, BIJ)}>
            Laat weg
          </button>
        )}
      </div>
    </form>
  );
}

export function CijfersWerkruimte() {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const ps = stand?.uitzendmodus === "ProvincialeStaten";
  const [gekozenOnderdeel, kiesOnderdeel] = useState<Onderdeel>("EersteKamer");
  const onderdeel = ps ? gekozenOnderdeel : "TweedeKamer";
  const alleenLezen = ps && onderdeel === "TweedeKamer";
  const [sub, setSub] = useState<"sets" | "partijen">("sets");
  const [setId, setSetId] = useState<string>("");
  const [nieuwOpen, setNieuwOpen] = useState(false);
  const [nieuwLabel, setNieuwLabel] = useState("");
  const [nieuwSoort, setNieuwSoort] = useState<Soort>("prognose");
  const [nieuwePartijNaam, setNieuwePartijNaam] = useState("");
  const [nieuwePartijKort, setNieuwePartijKort] = useState("");
  const [nieuwePartijKleur, setNieuwePartijKleur] = useState("#3B82F6");

  const sets = stand && !alleenLezen ? setsIn(stand.cijfers, onderdeel) : [];
  const actief: Cijferset | undefined = sets.find((s) => s.id === setId)
    ?? (ps ? hoogsteSet(sets) ?? sets[0] : sets[0]);

  useEffect(() => {
    regie.bewerk(sub === "sets" && actief?.soort !== "doorrekening" ? actief?.id ?? null : null);
    return () => regie.bewerk(null);
  }, [sub, actief?.id]);

  if (!stand) return null;

  const automatisch = actief?.soort === "doorrekening";
  const onbeslist = actief?.doorrekening?.onbeslist?.aantal ?? 0;
  const totaal = actief ? som(actief) : 0;
  const capaciteit = zetelaantal(stand.cijfers, onderdeel);
  const anderen = regie.bewerkingen.filter((b) => b.set === actief?.id);
  const sortering = stand.cijfers.onderdelen?.[onderdeel]?.sortering ?? "vast";
  const vergelijking = vergelijkingsset(stand.cijfers, onderdeel);
  const provinciaal = onderdeel.startsWith("PV");
  const gemeenten = Object.keys(actief?.gemeenten ?? {}).length;
  const relevantePartijen = (ps
    ? inUitslagindeling(stand.cijfers, stand.uitslagindeling)
    : stand.cijfers.partijen
  ).filter((p) => actief?.historisch || automatisch
    ? (actief.zetels[p.sleutel] ?? 0) > 0
    : doetMee(p, onderdeel)
  );
  if (sortering === "grootte" && actief) {
    relevantePartijen.sort((a, b) => (actief.zetels[b.sleutel] ?? 0) - (actief.zetels[a.sleutel] ?? 0));
  }
  const huidigeZetels = stand.kamer.fracties.reduce((n, f) => n + f.zetels, 0);

  function wisselOnderdeel(volgend: Onderdeel) {
    kiesOnderdeel(volgend);
    setSub("sets");
    setSetId("");
    setNieuwOpen(false);
  }

  async function maakSet() {
    const label = nieuwLabel.trim();
    if (!label) return;
    const a = await regie.stuur({ soort: "MaakSet", setsoort: nieuwSoort, label, onderdeel }, BIJ);
    if (a.uitgevoerd) {
      setNieuwLabel("");
      setNieuwOpen(false);
    }
  }

  async function voegPartijToe() {
    const naam = nieuwePartijNaam.trim();
    if (!naam) return;
    const a = await regie.stuur(
      {
        soort: "VoegPartijToe",
        naam,
        kort: nieuwePartijKort.trim() || naam.slice(0, 6).toUpperCase(),
        kleur: nieuwePartijKleur,
        fractie_zonder_lijst: false,
        doet_mee_in: ps && !alleenLezen ? [onderdeel] : undefined,
      },
      BIJ,
    );
    if (a.uitgevoerd) {
      setNieuwePartijNaam("");
      setNieuwePartijKort("");
    }
  }

  return (
    <div className={ps ? "cijfers-werkruimte ps" : "cijfers-werkruimte"}>
      {ps && <OnderdelenBalk cijfers={stand.cijfers} actief={onderdeel} kies={wisselOnderdeel} />}
      <section className="cijfers-werkvlak" aria-label={ps ? onderdelen[onderdeel].naam : "Cijfers"}>
        {ps && (
          <header className="cijfers-kop">
            <h2>{onderdelen[onderdeel].naam}</h2>
            {provinciaal && <span className="cijfers-gemeenten"><span className="mono">{gemeenten}</span> {gemeenten === 1 ? "gemeente" : "gemeenten"} ingelezen</span>}
            {alleenLezen && <span className="chip"><Lock size={12} /> Alleen lezen</span>}
          </header>
        )}
        <div className="studio-subbar cijfers-acties">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            {!alleenLezen && <div className="seg">
              <button type="button" className={sub === "sets" ? "active amber" : ""} onClick={() => setSub("sets")}>
                Zetelsets ({sets.length})
              </button>
              <button type="button" className={sub === "partijen" ? "active amber" : ""} onClick={() => setSub("partijen")}>
                Partijen ({stand.cijfers.partijen.length})
              </button>
            </div>}
            {alleenLezen && <span className="muted">Open data Tweede Kamer{stand.kamer.peildatum ? ` · ${stand.kamer.peildatum}` : ""}</span>}
            {sub === "sets" && actief && (
              <select
                aria-label="Zetelset"
                className="select sm"
                style={{ width: 220 }}
                value={actief.id}
                onChange={(e) => setSetId(e.target.value)}
              >
                {sets.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.label} ({som(s)}){s.historisch ? " · Historisch" : ""}
                  </option>
                ))}
              </select>
            )}
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            {alleenLezen && <span className="chip mono">{huidigeZetels} / {capaciteit}</span>}
            {sub === "sets" && actief && (
              <>
                <span className={`chip ${totaal === capaciteit ? "preview" : "warn"} mono`}>
                  {totaal} / {capaciteit}
                  {onbeslist > 0 && ` · ${onbeslist} onbeslist`}
                </span>
                {automatisch ? <span className="chip"><Lock size={12} /> Automatisch</span> : <button
                  type="button"
                  className="btn sm"
                  onClick={() =>
                    void regie.stuur(
                      { soort: actief.vergrendeld ? "OntgrendelSet" : "VergrendelSet", set: actief.id },
                      BIJ,
                    )
                  }
                >
                  {actief.vergrendeld ? <Lock size={12} /> : <Unlock size={12} />}
                  {actief.vergrendeld ? "Vergrendeld" : "Vergrendel"}
                </button>}
              </>
            )}
            {!alleenLezen && sub === "sets" && (
              <button type="button" className="btn sm amber" aria-expanded={nieuwOpen} onClick={() => setNieuwOpen((o) => !o)}>
                <Plus size={13} /> Nieuwe set
              </button>
            )}
          </div>
        </div>

        {ps && !alleenLezen && sub === "sets" && (
          <div className="cijfers-instellingen">
            <label>
              Vergelijkingsset
              <select className="select sm" value={vergelijking?.id ?? ""}
                onChange={(e) => void regie.stuur({ soort: "KiesVergelijkingsset", onderdeel, set: e.target.value || undefined }, BIJ)}>
                <option value="">Standaard (2023)</option>
                {sets.map((s) => <option key={s.id} value={s.id}>{s.label}</option>)}
              </select>
            </label>
            <label>
              Uitslagvolgorde
              <select className="select sm" value={sortering}
                onChange={(e) => void regie.stuur({ soort: "ZetCijfersSortering", onderdeel, sortering: e.target.value as Uitslagsortering }, BIJ)}>
                <option value="vast">Vaste volgorde</option>
                <option value="grootte">Groot naar klein</option>
              </select>
            </label>
          </div>
        )}

        {nieuwOpen && sub === "sets" && (
          <div style={{ display: "flex", gap: 8, padding: "8px 12px", background: "var(--bg-well)", borderBottom: "1px solid var(--hairline)" }}>
            <input
              className="input sm"
              style={{ maxWidth: 260 }}
              aria-label="Naam nieuwe set"
              value={nieuwLabel}
              onChange={(e) => setNieuwLabel(e.target.value)}
              placeholder="Bijv. Prognose 22:00"
              onKeyDown={(e) => e.key === "Enter" && void maakSet()}
              autoFocus
            />
            <select aria-label="Bronsoort" className="select sm" style={{ width: 160 }} value={nieuwSoort} onChange={(e) => setNieuwSoort(e.target.value as Soort)}>
              {BEWERKBARE_BRONSOORTEN.map(([soort, bron]) => <option key={soort} value={soort}>{bron.naam}</option>)}
            </select>
            <button type="button" className="btn sm amber" onClick={() => void maakSet()}>
              Maak set
            </button>
          </div>
        )}

        {regie.melding?.bij === BIJ && (
          <div style={{ padding: "8px 12px 0" }}>
            <div className="melding-balk">{regie.melding.tekst}</div>
          </div>
        )}

        {alleenLezen ? (
          <div className="work-scroll">
            {stand.kamer.fracties.length > 0 ? (
              <table className="deck-table">
                <thead><tr><th>Fractie</th><th>Zetels</th></tr></thead>
                <tbody>{stand.kamer.fracties.map((f) => (
                  <tr key={f.id}><td>{f.naam}</td><td className="mono">{f.zetels}</td></tr>
                ))}</tbody>
              </table>
            ) : <p className="cijfers-leeg">Er zijn nog geen cijfers uit de open data van de Tweede Kamer.</p>}
          </div>
        ) : sub === "sets" ? (
          <div className="work-scroll" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            {anderen.length > 0 && (
              <div className="melding-balk warn">
                <Users size={14} />
                <span>Ook open op: {anderen.map((a) => a.werkplek).join(", ")}</span>
              </div>
            )}

            {actief && (relevantePartijen.length > 0 || (ps && (actief.zetels.overig ?? 0) > 0)) ? (
              <div className="cijfers-cols">
                {relevantePartijen.map((p) => (
                  <ZetelRij
                    key={`${actief.id}-${p.sleutel}`}
                    naam={p.kort || p.naam}
                    volledig={p.naam}
                    kleur={p.kleur}
                    waarde={actief.zetels[p.sleutel] ?? 0}
                    vergrendeld={actief.vergrendeld}
                    zetelaantal={capaciteit}
                    opZet={(n) => void regie.stuur({ soort: "ZetZetels", set: actief.id, partij: p.sleutel, zetels: n }, BIJ)}
                  />
                ))}
                {ps && (actief.zetels.overig ?? 0) > 0 && (
                  <ZetelRij key={`${actief.id}-overig`} naam="Overig" volledig="Overig" kleur="var(--text-3)"
                    waarde={actief.zetels.overig} vergrendeld={actief.vergrendeld} zetelaantal={capaciteit}
                    opZet={(n) => void regie.stuur({ soort: "ZetZetels", set: actief.id, partij: "overig", zetels: n }, BIJ)} />
                )}
              </div>
            ) : (
              <p className="cijfers-leeg">{actief ? "Voor dit onderdeel zijn nog geen Partijen in de invoer opgenomen." : "Geen cijfersets beschikbaar."}</p>
            )}
          </div>
        ) : (
          <div className="work-scroll" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div className="deck-card" style={{ flexDirection: "row", alignItems: "flex-end", flexWrap: "wrap", gap: 8 }}>
              <div className="field" style={{ flex: 1, minWidth: 160 }}>
                <label htmlFor="cijfers-partijnaam">{ps ? `Partij toevoegen aan ${onderdelen[onderdeel].naam}` : "Partijnaam"}</label>
                <input id="cijfers-partijnaam" className="input sm" value={nieuwePartijNaam} onChange={(e) => setNieuwePartijNaam(e.target.value)} placeholder="Bijv. Nieuw Sociaal Contract" />
              </div>
              <div className="field" style={{ width: 100 }}>
                <label>Kort</label>
                <input className="input sm" value={nieuwePartijKort} onChange={(e) => setNieuwePartijKort(e.target.value)} placeholder="NSC" />
              </div>
              <div className="field">
                <label>Kleur</label>
                <input type="color" value={nieuwePartijKleur} onChange={(e) => setNieuwePartijKleur(e.target.value)} style={{ width: 34, height: 26, border: 0, background: "transparent" }} />
              </div>
              <button type="button" className="btn sm amber" onClick={() => void voegPartijToe()}>
                <Plus size={13} /> Partij toevoegen
              </button>
            </div>

            <table className="deck-table">
              <thead>
                <tr>
                  <th>Kleur</th>
                  <th>Kort</th>
                  <th>Naam</th>
                  <th>Sleutel</th>
                </tr>
              </thead>
              <tbody>
                {stand.cijfers.partijen.map((p) => (
                  <tr key={p.sleutel}>
                    <td>
                      <input
                        type="color"
                        value={p.kleur}
                        onChange={(e) =>
                          void regie.stuur(
                            { soort: "VulPartijAan", partij: p.sleutel, aanvulling: { kleur: e.target.value } },
                            BIJ,
                          )
                        }
                        style={{ width: 26, height: 22, border: 0, background: "transparent", cursor: "pointer" }}
                      />
                    </td>
                    <td style={{ fontWeight: 600 }}>{p.kort}</td>
                    <td>{p.naam}</td>
                    <td className="mono" style={{ color: "var(--text-3)" }}>{p.sleutel}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

function ZetelRij({
  naam,
  volledig,
  kleur,
  waarde,
  vergrendeld,
  opZet,
  zetelaantal,
}: {
  naam: string;
  volledig: string;
  kleur: string;
  waarde: number;
  vergrendeld: boolean;
  opZet: (n: number) => void;
  zetelaantal: number;
}) {
  const [tekst, setTekst] = useState(String(waarde));
  const geannuleerd = useRef(false);
  useEffect(() => setTekst(String(waarde)), [waarde]);

  function bewaar() {
    const n = Number(tekst);
    if (!geannuleerd.current && Number.isInteger(n) && n >= 0 && n <= zetelaantal && n !== waarde) opZet(n);
    else setTekst(String(waarde));
    geannuleerd.current = false;
  }

  return (
    <div className="cijfers-row" title={volledig}>
      <span className="partij-swatch" style={{ background: kleur }} />
      <span style={{ fontWeight: 500, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{naam}</span>
      <input
        className="input sm cijfers-input"
        type="number"
        aria-label={`Zetels ${volledig}`}
        min={0}
        max={zetelaantal}
        disabled={vergrendeld}
        value={tekst}
        onChange={(e) => setTekst(e.target.value)}
        onBlur={bewaar}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            e.currentTarget.blur();
          } else if (e.key === "Escape") {
            geannuleerd.current = true;
            e.currentTarget.blur();
          }
        }}
      />
      <span className="mono" style={{ fontSize: 12, color: "var(--text-3)", textAlign: "right" }}>zet.</span>
    </div>
  );
}
