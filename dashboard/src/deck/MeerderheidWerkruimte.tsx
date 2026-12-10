import { useState } from "react";
import { Check, RotateCcw, Send, Settings2 } from "lucide-react";
import { doetMee, doorrekeningMelding, hoogsteSet } from "../cijfers/onderdelen";
import { wissel } from "../coalitie/coalitie";
import type { Coalitiegraphic } from "../coalitie/coalitie";
import { EK_MEERDERHEID, TK_MEERDERHEID, TK_ZETELS, eersteKamerSets, kamerTegels, meerderheidskeuze, totalen } from "../coalitie/meerderheid";
import type { KamerTegel } from "../coalitie/meerderheid";
import { useRegie } from "../regie/regie";
import type { Partij } from "../typen/Partij";
import type { Stand } from "../typen/Stand";

const BIJ = "coalitie";

function meerderheidGraphic(bron: Stand["klaar"] | Stand["ether"]): { id: number; graphic: Coalitiegraphic } | undefined {
  if (!bron) return undefined;
  const { graphic } = bron;
  if (graphic.sjabloon === "Coalitie" || graphic.sjabloon === "Coalitiebalk") {
    return { id: bron.id, graphic };
  }
}

function Zetelschaal({ naam, aantal, grens, capaciteit, tegels, gekozen, kamer }: {
  naam: string;
  aantal: number | undefined;
  grens: number;
  capaciteit: number;
  tegels: readonly KamerTegel[];
  gekozen: ReadonlySet<string>;
  kamer: "ek" | "tk";
}) {
  return (
    <div className="meerderheid-schaal">
      <div className="meerderheid-schaalkop">
        <h3>{naam}</h3>
        {aantal === undefined
          ? <span className="muted">Geen cijfers</span>
          : <span className={aantal >= grens ? "meerderheid-gehaald" : undefined}>
            <strong className="mono">{aantal}</strong><span className="mono"> / {grens}</span>
            <span className="meerderheid-marge">{aantal >= grens ? "Meerderheid" : `${grens - aantal} tekort`}</span>
          </span>}
      </div>
      <div className="meerderheid-spoor" aria-hidden="true">
        {tegels.filter((t) => gekozen.has(t.partij.sleutel) && t[kamer] > 0).map((t) => (
          <span key={t.partij.sleutel} style={{ backgroundColor: t.partij.kleur, width: `${t[kamer] / capaciteit * 100}%` }} />
        ))}
        <i style={{ left: `${grens / capaciteit * 100}%` }} />
      </div>
    </div>
  );
}

function KabinetInstellen({ partijen, kabinet, sluit }: { partijen: Partij[]; kabinet: string[]; sluit: () => void }) {
  const regie = useRegie();
  const [keuze, zetKeuze] = useState(kabinet);
  const kandidaten = partijen.filter((p) => kabinet.includes(p.sleutel) || doetMee(p, "EersteKamer") || doetMee(p, "TweedeKamer"));
  return (
    <form className="meerderheid-kabinet" onSubmit={async (event) => {
      event.preventDefault();
      const antwoord = await regie.stuur({ soort: "ZetKabinet", partijen: keuze }, BIJ);
      if (antwoord.uitgevoerd) sluit();
    }}>
      <h3>Kabinet instellen</h3>
      <div className="meerderheid-kabinetlijst">
        {kandidaten.map((p) => (
          <label key={p.sleutel}>
            <input type="checkbox" checked={keuze.includes(p.sleutel)} onChange={() => zetKeuze(wissel(keuze, p.sleutel))} />
            <span title={p.naam}>{p.kort || p.naam}</span>
          </label>
        ))}
      </div>
      <div className="meerderheid-acties">
        <button className="btn sm" type="button" onClick={sluit}>Annuleren</button>
        <button className="btn sm amber" type="submit">Kabinet opslaan</button>
      </div>
    </form>
  );
}

export function MeerderheidWerkruimte() {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const [setKeuze, zetSetKeuze] = useState("");
  const [vormKeuze, zetVormKeuze] = useState<Coalitiegraphic["sjabloon"]>();
  const [tkVoorNieuweGraphic, zetTkVoorNieuweGraphic] = useState(true);
  const [tkDoel, zetTkDoel] = useState<"preview" | "live">("preview");
  const [kabinetOpen, zetKabinetOpen] = useState(false);

  if (!stand) return null;

  const preview = meerderheidGraphic(stand.klaar);
  const live = meerderheidGraphic(stand.ether);
  const actief = preview ?? live;
  const sets = eersteKamerSets(stand.cijfers);
  const set = sets.find((s) => s.id === (setKeuze || actief?.graphic.set)) ?? hoogsteSet(sets) ?? sets[0];
  const vorm = vormKeuze ?? actief?.graphic.sjabloon ?? "Coalitie";
  const zelfdeSet = actief?.graphic.set === set?.id;
  const snapshot = zelfdeSet ? actief?.graphic.cijfers : undefined;
  const pastVorm = (bron: typeof actief) => bron?.graphic.set === set?.id && bron?.graphic.sjabloon === vorm;
  const previewDoel = pastVorm(preview) ? preview : undefined;
  const liveDoel = pastVorm(live) ? live : undefined;
  const beideDoelen = previewDoel && liveDoel && previewDoel.id !== liveDoel.id;
  const instellingenVoor = beideDoelen && tkDoel === "live" ? liveDoel : previewDoel ?? liveDoel;
  const tkAan = instellingenVoor ? !instellingenVoor.graphic.zonder_tk_context : tkVoorNieuweGraphic;
  const context = snapshot?.coalitiecontext ?? stand.coalitiecontext;
  const tk = context?.tweede_kamer;
  const info = new Map(stand.cijfers.partijen.map((p) => [p.sleutel, p]));
  for (const p of [...(snapshot?.partijen ?? []), ...(tk?.partijen ?? [])]) info.set(p.sleutel, p);
  const tegels = kamerTegels({
    partijen: [...info.values()],
    ek: (snapshot?.set ?? set)?.zetels,
    tk: tk?.set.zetels,
    koppelingen: context?.koppelingen,
  });
  const selectie = meerderheidskeuze(stand, actief?.graphic);
  const gekozen = new Set(selectie);
  const telling = totalen(tegels, selectie);
  const doorrekening = sets.find((s) => s.soort === "doorrekening");

  async function zetKlaar() {
    if (!set) return;
    const graphic: Coalitiegraphic = { sjabloon: vorm, set: set.id, partijen: selectie, zonder_tk_context: !tkAan };
    const antwoord = await regie.stuur({ soort: "ZetKlaar", graphic }, BIJ);
    if (antwoord.uitgevoerd) zetTkVoorNieuweGraphic(true);
  }

  return (
    <section className="work-scroll meerderheid-werkruimte" aria-labelledby="meerderheid-kop">
      <header className="meerderheid-kopbalk">
        <h2 id="meerderheid-kop">Meerderheid</h2>
        <div className="meerderheid-acties">
          <button type="button" className="btn sm" onClick={() => void regie.stuur({ soort: "HerstelKabinet" }, BIJ)}>
            <RotateCcw size={13} /> Herstel Kabinet
          </button>
          <button type="button" className="btn sm" aria-expanded={kabinetOpen} onClick={() => zetKabinetOpen(!kabinetOpen)}>
            <Settings2 size={13} /> Kabinet instellen
          </button>
        </div>
      </header>

      {kabinetOpen && <KabinetInstellen partijen={stand.cijfers.partijen} kabinet={stand.kabinet ?? []} sluit={() => zetKabinetOpen(false)} />}

      <div className="meerderheid-werkbalk">
        <label className="meerderheid-bron">
          <span>EK-set</span>
          <select className="select sm" value={set?.id ?? ""} disabled={!sets.length} onChange={(e) => zetSetKeuze(e.target.value)}>
            {!sets.length && <option value="">Geen Eerste Kamer-sets</option>}
            {sets.map((s) => <option key={s.id} value={s.id}>{s.label}</option>)}
          </select>
        </label>
        <div className="seg" role="group" aria-label="Vorm van de Graphic">
          <button type="button" aria-pressed={vorm === "Coalitie"} className={vorm === "Coalitie" ? "active amber" : ""}
            onClick={() => zetVormKeuze("Coalitie")}>In de Zaal</button>
          <button type="button" aria-pressed={vorm === "Coalitiebalk"} className={vorm === "Coalitiebalk" ? "active amber" : ""}
            onClick={() => zetVormKeuze("Coalitiebalk")}>Meerderheidsbalk</button>
        </div>
        <label className="meerderheid-context">
          <input type="checkbox" checked={tkAan} onChange={(e) => {
            const aan = e.target.checked;
            if (instellingenVoor) {
              void regie.stuur({ soort: "ZetCoalitieTkContext", id: instellingenVoor.id, aan }, BIJ);
            } else {
              zetTkVoorNieuweGraphic(aan);
            }
          }} />
          TK-context
        </label>
        {beideDoelen && (
          <select className="select sm" aria-label="Graphic voor TK-context" value={tkDoel}
            onChange={(e) => zetTkDoel(e.target.value === "live" ? "live" : "preview")}>
            <option value="preview">Preview</option>
            <option value="live">Live</option>
          </select>
        )}
        <button type="button" className="btn sm amber meerderheid-klaar" disabled={!set} onClick={zetKlaar}>
          <Send size={13} /> Zet klaar in Preview
        </button>
      </div>

      {regie.melding?.bij === BIJ && <p className="melding-balk" role="alert">{regie.melding.tekst}</p>}

      <div className="meerderheid-schalen">
        <Zetelschaal naam="Eerste Kamer" aantal={set ? telling.ek : undefined} grens={EK_MEERDERHEID} capaciteit={75}
          tegels={tegels} gekozen={gekozen} kamer="ek" />
        <Zetelschaal naam="Tweede Kamer" aantal={tk ? telling.tk : undefined} grens={TK_MEERDERHEID} capaciteit={TK_ZETELS}
          tegels={tegels} gekozen={gekozen} kamer="tk" />
      </div>

      {(!doorrekening || set?.soort === "doorrekening") && (
        <p className="meerderheid-status" role="status">{doorrekeningMelding(stand.cijfers)}</p>
      )}

      <div className="partij-grid meerderheid-partijen">
        {tegels.map(({ partij, ek, tk }) => (
          <button key={partij.sleutel} type="button" className={`partij-btn${gekozen.has(partij.sleutel) ? " active" : ""}`}
            aria-pressed={gekozen.has(partij.sleutel)}
            aria-label={`${partij.naam}, ${ek} Eerste Kamer, ${tk} Tweede Kamer`}
            title={partij.naam}
            onClick={() => void regie.stuur({ soort: "WisselCoalitiePartij", partij: partij.sleutel }, BIJ)}>
            <span className="partij-swatch" style={{ background: partij.kleur }} />
            <span className="meerderheid-partijnaam">{partij.kort || partij.naam}</span>
            {gekozen.has(partij.sleutel) && <Check size={12} className="meerderheid-vinkje" />}
            <span className="meerderheid-partijzetels ek mono"><span>EK</span> {ek}</span>
            <span className="meerderheid-partijzetels mono"><span>TK</span> {tk}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
