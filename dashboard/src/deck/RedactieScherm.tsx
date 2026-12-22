// Redactie: cijfers invullen en controleren, zonder iets dat live kan gaan. Links waar je bent,
// rechts welke cijfers en per Partij één groot vakje. Enter gaat naar het volgende vakje.
import { useEffect, useRef, useState } from "react";
import { Check, Lock, LockOpen, Plus, TriangleAlert, Users } from "lucide-react";
import { rijen, verschilTekst } from "../cijfers/cijfers";
import type { Rij } from "../cijfers/cijfers";
import { setsVanNu, verdeling, voortgang } from "../cijfers/invullen";
import type { Verdeling } from "../cijfers/invullen";
import { bronsoorten, doorrekeningMelding, hoogsteSet, onderdelen, provincies, som, vergelijkingsset, zetelaantal } from "../cijfers/onderdelen";
import { useRegie } from "../regie/regie";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Soort } from "../typen/Soort";
import type { Stand } from "../typen/Stand";

const BIJ = "redactie";
const LIJST: Onderdeel[] = ["EersteKamer", ...provincies];
const SOORTEN = (Object.keys(bronsoorten) as Soort[]).filter((s) => s !== "doorrekening");

export function RedactieScherm() {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const [plek, setPlek] = useState<Onderdeel>(provincies[0]);
  if (!stand) return <p className="wachten">Wachten op de server…</p>;
  const ps = stand.uitzendmodus === "ProvincialeStaten";
  const onderdeel = ps ? plek : "TweedeKamer";
  return (
    <div className={`redactie${ps ? "" : " zonder-lijst"}`}>
      {ps && (
        <nav className="rd-lijst" aria-label="Provincies en Eerste Kamer">
          {LIJST.map((o) => {
            const v = voortgang(stand.cijfers, o);
            return (
              <button key={o} type="button" aria-current={o === plek ? "true" : undefined} onClick={() => setPlek(o)}>
                <Voortgangsteken toon={v.toon} />
                <span className="rd-lijst-naam">{onderdelen[o].naam}</span>
                <span className="rd-lijst-stand">{v.tekst}</span>
              </button>
            );
          })}
        </nav>
      )}
      <Invulvak key={onderdeel} stand={stand} onderdeel={onderdeel} />
    </div>
  );
}

function Voortgangsteken({ toon }: { toon: Verdeling["toon"] }) {
  if (toon === "goed") return <Check size={18} className="goed" aria-label="Klopt" />;
  if (toon === "let-op") return <TriangleAlert size={18} className="let-op" aria-label="Let op" />;
  return <span className="rd-leegteken" aria-label="Nog leeg" />;
}

function Invulvak({ stand, onderdeel }: { stand: Stand; onderdeel: Onderdeel }) {
  const regie = useRegie();
  const verbonden = regie.staat === "verbonden";
  const [keuze, setKeuze] = useState<{ id?: string; label?: string }>({});
  const [nieuw, setNieuw] = useState(false);
  const sets = setsVanNu(stand.cijfers, onderdeel);
  const set = sets.find((s) => s.id === keuze.id || (!!keuze.label && s.label === keuze.label)) ?? hoogsteSet(sets) ?? sets[0];
  const automatisch = set?.soort === "doorrekening";
  const dicht = !verbonden || !set || automatisch || set.vergrendeld;
  const invulbaar = set && !automatisch ? set.id : null;

  // andere Werkplekken zien dat deze cijfers hier open staan
  const { bewerk } = regie;
  const laatsteBewerk = useRef(bewerk);
  laatsteBewerk.current = bewerk;
  useEffect(() => {
    laatsteBewerk.current(invulbaar);
    return () => laatsteBewerk.current(null);
  }, [invulbaar]);

  const anderen = regie.bewerkingen.filter((b) => b.set === set?.id).map((b) => b.werkplek);
  const capaciteit = zetelaantal(stand.cijfers, onderdeel);
  const v = verdeling(set ? som(set) : 0, capaciteit);
  const vorige = vergelijkingsset(stand.cijfers, onderdeel);
  const lijst = set ? rijen(stand.cijfers, set.id, stand.uitslagindeling) : [];
  const overig = set?.zetels.overig ?? 0;

  return (
    <section className="rd-vak" aria-labelledby="rd-kop">
      <header className="rd-kop">
        <h1 id="rd-kop">{onderdelen[onderdeel].naam}</h1>
        <button type="button" className="knop" aria-expanded={nieuw} disabled={!verbonden} onClick={() => setNieuw(!nieuw)}>
          <Plus size={18} /> Nieuwe cijfers
        </button>
      </header>

      {nieuw && <NieuweCijfers onderdeel={onderdeel} bestaand={sets.map((s) => s.label)} opKlaar={(label) => {
        if (label) setKeuze({ label });
        setNieuw(false);
      }} />}

      {sets.length > 1 && (
        <div className="keuzebalk" role="group" aria-label="Welke cijfers">
          {sets.map((s) => (
            <button key={s.id} type="button" aria-pressed={s.id === set?.id} onClick={() => setKeuze({ id: s.id })}>
              {s.vergrendeld && <Lock size={14} aria-label="Vastgezet" />} {s.label}
            </button>
          ))}
        </div>
      )}

      {regie.melding?.bij === BIJ && <p className="rd-melding" role="alert">{regie.melding.tekst}</p>}
      {anderen.length > 0 && (
        <p className="rd-melding let-op"><Users size={18} aria-hidden /> Ook open bij {anderen.join(" en ")}. De laatste wijziging telt.</p>
      )}

      {!set ? (
        <p className="rd-leeg">
          {onderdeel === "EersteKamer"
            ? `De prognose voor de Eerste Kamer rekent zichzelf uit. ${doorrekeningMelding(stand.cijfers)}.`
            : "Hier zijn nog geen cijfers. Klik op Nieuwe cijfers om te beginnen."}
        </p>
      ) : (
        <>
          <div className={`rd-som ${v.toon}`} role="status">
            <Voortgangsteken toon={v.toon} />
            <strong>{v.tekst}</strong>
            {sets.length === 1 && <span>{set.label}</span>}
            {!automatisch && (
              <button type="button" className="knop klein" disabled={!verbonden}
                onClick={() => void regie.stuur({ soort: set.vergrendeld ? "OntgrendelSet" : "VergrendelSet", set: set.id }, BIJ)}>
                {set.vergrendeld ? <LockOpen size={16} /> : <Lock size={16} />}
                {set.vergrendeld ? "Weer aanpassen" : "Klaar, zet vast"}
              </button>
            )}
          </div>
          <p className="rd-uitleg">
            {automatisch
              ? "Deze cijfers rekent het systeem uit met de cijfers van alle provincies. Je kunt ze niet zelf aanpassen."
              : set.vergrendeld
                ? "Deze cijfers staan vast, zodat niemand ze per ongeluk verandert."
                : "Elk vakje wordt meteen bewaard. Op tv verandert er niets: dat doet de regie."}
          </p>
          <div className="rd-rijen">
            {lijst.map((r) => (
              <Zetelrij key={`${set.id}/${r.partij.sleutel}`} rij={r} kop={vorige?.jaar ? String(vorige.jaar) : "vorige keer"} max={capaciteit} dicht={dicht}
                opZet={(zetels) => regie.stuur({ soort: "ZetZetels", set: set.id, partij: r.partij.sleutel, zetels }, BIJ)} />
            ))}
            {overig > 0 && <div className="rd-rij"><span className="partij-swatch" /><span className="rd-naam">Overige partijen</span><span /><strong className="rd-vast mono">{overig}</strong></div>}
          </div>
        </>
      )}
    </section>
  );
}

function NieuweCijfers({ onderdeel, bestaand, opKlaar }: { onderdeel: Onderdeel; bestaand: string[]; opKlaar: (label: string | null) => void }) {
  const regie = useRegie();
  const [soort, setSoort] = useState<Soort>("prognose");
  const [tijd] = useState(() => new Date().toLocaleTimeString("nl-NL", { hour: "2-digit", minute: "2-digit" }));
  const [eigenNaam, setEigenNaam] = useState<string | null>(null);
  const naam = eigenNaam ?? `${bronsoorten[soort].naam} ${tijd}`;
  const dubbel = bestaand.includes(naam.trim());
  return (
    <form className="rd-nieuw" onSubmit={async (e) => {
      e.preventDefault();
      const label = naam.trim();
      const a = await regie.stuur({ soort: "MaakSet", setsoort: soort, label, onderdeel }, BIJ);
      if (a.uitgevoerd) opKlaar(label);
    }}>
      <label>
        Wat voor cijfers zijn het?
        <select value={soort} onChange={(e) => setSoort(e.target.value as Soort)}>
          {SOORTEN.map((s) => <option key={s} value={s}>{bronsoorten[s].naam}</option>)}
        </select>
      </label>
      <label>
        Naam (deze komt ook op tv)
        <input value={naam} maxLength={60} onChange={(e) => setEigenNaam(e.target.value)} />
      </label>
      <button type="submit" className="knop groen" disabled={!naam.trim() || dubbel}>Maak aan</button>
      <button type="button" className="knop" onClick={() => opKlaar(null)}>Annuleer</button>
      {dubbel && <small role="alert">Er zijn al cijfers met deze naam.</small>}
    </form>
  );
}

function Zetelrij({ rij: { partij, nu, eerder, verschil }, kop, max, dicht, opZet }: {
  rij: Rij;
  kop: string;
  max: number;
  dicht: boolean;
  opZet: (zetels: number) => Promise<{ uitgevoerd: boolean }>;
}) {
  const [concept, setConcept] = useState<string | null>(null);
  const [bewaard, setBewaard] = useState(false);
  const terug = useRef(false);
  const waarde = concept ?? String(nu);
  const getal = waarde.trim() === "" ? 0 : Number(waarde);
  const fout = !Number.isInteger(getal) || getal < 0 || getal > max;

  async function bewaar() {
    if (concept === null || terug.current || getal === nu) {
      terug.current = false;
      setConcept(null);
      return;
    }
    // een ongeldig getal blijft rood staan, zodat het niet ongemerkt verdwijnt
    if (fout) return;
    const a = await opZet(getal);
    // bij een weigering blijft het getal staan; de reden staat erboven
    if (!a.uitgevoerd) return;
    setConcept((c) => (c === waarde ? null : c));
    setBewaard(true);
    window.setTimeout(() => setBewaard(false), 1500);
  }

  return (
    <label className={`rd-rij${fout ? " fout" : ""}`} title={partij.naam}>
      <span className="partij-swatch" style={{ background: partij.kleur }} />
      <span className="rd-naam">{partij.kort || partij.naam}</span>
      <span className="rd-eerder">
        {fout ? `Vul 0 tot ${max} in` : bewaard ? <span className="goed">Bewaard</span> : eerder !== null && (
          <>{kop}: {eerder}{nu > 0 && verschil !== null && verschil !== 0 && <b className="mono"> {verschilTekst(verschil)}</b>}</>
        )}
      </span>
      <input
        className="mono"
        inputMode="numeric"
        autoComplete="off"
        aria-label={`Zetels ${partij.naam}`}
        aria-invalid={fout}
        disabled={dicht}
        value={waarde}
        onFocus={(e) => e.currentTarget.select()}
        onChange={(e) => setConcept(e.target.value.replace(/[^\d]/g, ""))}
        onBlur={() => void bewaar()}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            terug.current = true;
            e.currentTarget.blur();
          }
          if (e.key !== "Enter" && e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
          e.preventDefault();
          const vakken = [...(e.currentTarget.closest(".rd-rijen")?.querySelectorAll("input") ?? [])];
          const doel = vakken[vakken.indexOf(e.currentTarget) + (e.key === "ArrowUp" ? -1 : 1)];
          if (doel) doel.focus();
          else e.currentTarget.blur();
        }}
      />
    </label>
  );
}
