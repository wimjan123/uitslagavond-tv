// Het Provincierondje: vanzelf langs de Provincies met hun uitslag, in een eigen volgorde.
import { ListOrdered, Minus, Pause, Play, Plus, Repeat, SkipBack, SkipForward, Square } from "lucide-react";
import { onderdelen } from "../cijfers/onderdelen";
import { ALLE, MAX_S, MIN_S, duur, tik } from "../regie/ronde";
import { useRegie } from "../regie/regie";
import type { RegieOpdracht } from "../regie/regie";
import type { Ronde } from "../typen/Ronde";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();

export function Rondje({ ronde, opTafel, kiest, opKiezen }: { ronde: Ronde; opTafel: boolean; kiest: boolean; opKiezen: (aan: boolean) => void }) {
  const regie = useRegie();
  const uit = regie.staat !== "verbonden";
  const stuur = (o: RegieOpdracht) => void regie.stuur(o, "ronde");
  const zet = (nieuw: Partial<Ronde>) => {
    const r = { ...ronde, ...nieuw };
    stuur({ soort: "ZetRonde", volgorde: r.volgorde, seconden: r.seconden, herhaal: r.herhaal });
  };
  const loopt = ronde.loopt;
  const nu = loopt && ronde.volgorde[loopt.index];
  const knop = (label: string, icoon: React.ReactNode, klik: () => void, extra: { aan?: boolean; tekst?: boolean; dicht?: boolean; klasse?: string } = {}) => (
    <button type="button" className={`rondje-knop${extra.klasse ? ` ${extra.klasse}` : ""}`} aria-label={label} title={label} aria-pressed={extra.aan} disabled={uit || extra.dicht} onMouseDown={geenFocus} onClick={klik}>
      {icoon}
      {extra.tekst && label}
    </button>
  );
  if (kiest) {
    return (
      <div className="rondje" role="group" aria-label="Volgorde van het rondje">
        <strong>Tik de provincies aan in de volgorde die je wilt</strong>
        <span className="rondje-stand">{ronde.volgorde.length} van 12 · {duur(ronde)}</span>
        <span className="rondje-rek" />
        {knop("Alle twaalf", null, () => zet({ volgorde: [...ALLE] }), { tekst: true })}
        {knop("Opnieuw beginnen", null, () => zet({ volgorde: ronde.volgorde.slice(0, 1) }), { tekst: true })}
        {knop("Klaar", null, () => opKiezen(false), { tekst: true, klasse: "vol" })}
      </div>
    );
  }
  return (
    <div className={`rondje${loopt ? " loopt" : ""}`} role="group" aria-label="Provincierondje">
      {loopt ? (
        <>
          {knop("Vorige provincie", <SkipBack size={18} />, () => stuur({ soort: "StapRonde", vooruit: false }), { dicht: loopt.index === 0 })}
          {knop(loopt.pauze ? "Ga verder" : "Pauze", loopt.pauze ? <Play size={18} /> : <Pause size={18} />, () => stuur({ soort: "PauzeerRonde", aan: !loopt.pauze }))}
          {knop("Volgende provincie", <SkipForward size={18} />, () => stuur({ soort: "StapRonde", vooruit: true }))}
          {knop("Stop rondje", <Square size={16} />, () => stuur({ soort: "StopRonde" }), { tekst: true })}
          <strong>{nu ? onderdelen[nu].naam : ""}</strong>
          <span className="rondje-stand">{loopt.index + 1} van {ronde.volgorde.length}{loopt.pauze ? " · gepauzeerd" : ""}</span>
          <span className="rondje-tijd" aria-hidden="true">
            {/* opnieuw beginnen bij elke provincie */}
            <i key={`${loopt.index}-${loopt.sinds_ms}`} style={{ animationDuration: `${ronde.seconden}s`, animationPlayState: loopt.pauze ? "paused" : "running" }} />
          </span>
        </>
      ) : (
        <>
          {knop("Start rondje", <Play size={18} fill="currentColor" />, () => stuur({ soort: "StartRonde", op_tafel: opTafel }), { tekst: true, klasse: "vol" })}
          <span className="rondje-stand">{ronde.volgorde.length === 12 ? "Alle provincies" : `${ronde.volgorde.length} ${ronde.volgorde.length === 1 ? "provincie" : "provincies"}`} · {duur(ronde)} · meteen live</span>
          <span className="rondje-rek" />
          {knop("Volgorde kiezen", <ListOrdered size={18} />, () => opKiezen(true), { tekst: true })}
        </>
      )}
      <span className="rondje-seconden" role="group" aria-label="Seconden per provincie">
        {knop("Korter per provincie", <Minus size={16} />, () => zet({ seconden: ronde.seconden - 1 }), { dicht: ronde.seconden <= MIN_S })}
        <span className="mono">{ronde.seconden} s</span>
        {knop("Langer per provincie", <Plus size={16} />, () => zet({ seconden: ronde.seconden + 1 }), { dicht: ronde.seconden >= MAX_S })}
      </span>
      {knop("Herhalen", <Repeat size={18} />, () => zet({ herhaal: !ronde.herhaal }), { aan: ronde.herhaal, tekst: true })}
    </div>
  );
}

/** Welke Provincies meedoen, en in welke volgorde: tik ze aan. */
export function RondjeVolgorde({ ronde }: { ronde: Ronde }) {
  const regie = useRegie();
  return (
    <div className="uz-ar-rij">
      {ALLE.map((o) => {
        const plek = ronde.volgorde.indexOf(o);
        const laatste = plek >= 0 && ronde.volgorde.length === 1;
        return (
          <button
            key={o}
            type="button"
            className={`uz-provincie${plek >= 0 ? " is-gekozen" : ""}`}
            aria-pressed={plek >= 0}
            disabled={regie.staat !== "verbonden" || laatste}
            onMouseDown={geenFocus}
            onClick={() => void regie.stuur({ soort: "ZetRonde", volgorde: tik(ronde.volgorde, o), seconden: ronde.seconden, herhaal: ronde.herhaal }, "ronde")}
          >
            <span className="uz-provincie-naam">{onderdelen[o].naam}</span>
            <span className="uz-provincie-stand">{plek >= 0 ? "Doet mee" : "Doet niet mee"}</span>
            {plek >= 0 && <span className="uz-nummer mono">{plek + 1}</span>}
          </button>
        );
      })}
    </div>
  );
}
