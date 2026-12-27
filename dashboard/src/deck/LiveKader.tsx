// Het kader van Uitzending en AR: links Volgende boven Live, rechts het keuzevak over de hele hoogte en
// onderin de knoppen. Een klik op een beeld zet het groot over het keuzevak; staan de beelden in een eigen
// venster, dan krijgt het keuzevak de hele breedte.
import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { ExternalLink, Maximize2, Minimize2, PanelLeft, Play, RefreshCw, RotateCcw, Square, Trash2, X } from "lucide-react";
import { Schets } from "../presets/Schets";
import { kanVolledig } from "../regie/ar";
import { liveTekst, volgendeTekst } from "../regie/beeldtekst";
import type { Beeldtekst } from "../regie/beeldtekst";
import { geldigHerstel, herstel, useHerstel } from "../regie/herstel";
import { LiveBeeld } from "../regie/LiveBeeld";
import { openBeelden, sluitBeelden, useBeeldenLos } from "../regie/losvenster";
import { useBeelden, useRegie } from "../regie/regie";
import { useSvgkaart } from "../regie/svgkaart";
import { allesUit, kan, voerUit } from "../regie/take";
import { etherIsLeeg } from "../regie/uitzendmodus";
import type { Stand } from "../typen/Stand";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();
type Kant = "volgende" | "live";
const LEEG: Record<Kant, string> = { volgende: "Kies rechts wat je wilt laten zien", live: "Alleen de achtergrond" };

export function LiveKader({ stand, children }: { stand: Stand; children: ReactNode }) {
  const los = useBeeldenLos();
  const [groot, setGroot] = useState<Kant | null>(null);
  const teksten = { volgende: volgendeTekst(stand), live: liveTekst(stand) };

  useEffect(() => {
    if (!groot) return;
    const dicht = (e: KeyboardEvent) => e.key === "Escape" && setGroot(null);
    window.addEventListener("keydown", dicht);
    return () => window.removeEventListener("keydown", dicht);
  }, [groot]);
  useEffect(() => {
    if (los) setGroot(null);
  }, [los]);

  return (
    <div className={`lk${los ? " los" : ""}`}>
      {!los && (
        <div className="lk-beelden">
          {(["volgende", "live"] as const).map((kant) => (
            <Beeldvak key={kant} kant={kant} tekst={teksten[kant]} stand={stand} groot={groot === kant} klik={() => setGroot(groot === kant ? null : kant)} />
          ))}
        </div>
      )}
      <section className="lk-kiezer">
        {los && (
          <div className="lk-regels">
            {(["volgende", "live"] as const).map((kant) => (
              <p key={kant} className={`lk-regel ${kant}${teksten[kant] ? " vol" : ""}`}>
                <strong>{kant === "live" ? "Live" : "Volgende"}</strong> {teksten[kant]?.titel ?? LEEG[kant]}
              </p>
            ))}
            <button type="button" className="knop klein" onMouseDown={geenFocus} onClick={sluitBeelden}>
              <PanelLeft size={16} /> Beelden terug op dit scherm
            </button>
          </div>
        )}
        {children}
        {groot && (
          <div className="lk-groot">
            <Beeldvak kant={groot} tekst={teksten[groot]} stand={stand} groot klik={() => setGroot(null)} sluit />
          </div>
        )}
      </section>
      <Knoppenbalk stand={stand} los={los} />
    </div>
  );
}

function Beeldvak({ kant, tekst, stand, groot, klik, sluit }: { kant: Kant; tekst: Beeldtekst | null; stand: Stand; groot: boolean; klik: () => void; sluit?: boolean }) {
  const regie = useRegie();
  const beelden = useBeelden();
  const kaart = useSvgkaart(regie.sleutel);
  const monitor = kant === "live" ? "Ether" : "Voorbeeld";
  const naam = kant === "live" ? "Live" : "Volgende";
  const graphic = (kant === "live" ? stand.ether : stand.klaar)?.graphic;
  const actie = groot ? "Verklein" : "Vergroot";
  return (
    <section className={`uz-beeld ${kant}${tekst ? " vol" : ""}`} aria-label={naam}>
      <header>
        <strong>{naam}</strong>
        <span className="uz-beeld-titel" title={tekst?.titel}>{tekst?.titel ?? LEEG[kant]}</span>
        {tekst?.onder && <span className="uz-beeld-onder" title={tekst.onder}>{tekst.onder}</span>}
      </header>
      <button type="button" className="uz-beeld-vlak" aria-label={`${actie} ${naam}`} title={`${actie} ${naam}`} onMouseDown={geenFocus} onClick={klik}>
        {beelden[monitor] ? (
          <LiveBeeld monitor={monitor} />
        ) : graphic ? (
          <>
            <Schets graphic={graphic} kleuren={stand.stijl.kleuren} plattegrond={stand.zaalplattegrond} kaart={kaart} />
            <span className="uz-schets">Schets: het echte beeld is niet verbonden</span>
          </>
        ) : (
          <span className="uz-geenbeeld">Geen beeld verbonden</span>
        )}
        <span className="uz-beeld-knop">{sluit ? <X size={18} /> : groot ? <Minimize2 size={16} /> : <Maximize2 size={16} />}</span>
      </button>
    </section>
  );
}

function Knoppenbalk({ stand, los }: { stand: Stand; los: boolean }) {
  const regie = useRegie();
  const ongedaan = geldigHerstel(useHerstel(), stand);
  const verbonden = regie.staat === "verbonden";
  const naarVol = kanVolledig(stand);
  const met_ar = stand.uitzendmodus === "ProvincialeStaten" && !!stand.studio;
  return (
    <div className="uz-balk" role="toolbar" aria-label="Uitzendbesturing">
      <div className="uz-hulp">
        {regie.melding ? (
          <p className="uz-melding" role="alert">{regie.melding.tekst}</p>
        ) : kan("Bijwerken", stand) ? (
          <button type="button" className="knop amber" disabled={!verbonden} onMouseDown={geenFocus} onClick={() => voerUit(regie, "Bijwerken")}>
            <RefreshCw size={18} /> Zet nieuwe cijfers live <kbd className="key">B</kbd>
          </button>
        ) : null}
      </div>
      <div className="uz-knoppen">
        <button type="button" className="knop take" disabled={!verbonden || !kan("Toon", stand)} onMouseDown={geenFocus} onClick={() => voerUit(regie, "Toon")}>
          <Play size={22} fill="currentColor" /> Take <kbd className="key">Spatie</kbd>
        </button>
        {met_ar && (
          <button
            type="button"
            className="knop groot uz-wissel"
            disabled={!verbonden || naarVol === null}
            onMouseDown={geenFocus}
            onClick={() => voerUit(regie, "WisselVolledig")}
            title={naarVol === null ? "Kan alleen met een kaart op de tafel of op volledig beeld" : naarVol ? "Het land vliegt uit de studio naar volledig beeld. Meteen live." : "Het land vliegt terug de studio in. Meteen live."}
          >
            {naarVol === false ? <Minimize2 size={20} /> : <Maximize2 size={20} />}
            {naarVol === false ? "Terug naar studio" : "Volledig beeld"} <kbd className="key">M</kbd>
          </button>
        )}
        <button type="button" className="knop groot" disabled={!verbonden || !kan("UitBeeld", stand)} onMouseDown={geenFocus} onClick={() => voerUit(regie, "UitBeeld")} title="Haalt de tekst, de cijfers en het AR-paneel van tv. De camera en de kleuren blijven.">
          <Square size={18} /> Uit beeld <kbd className="key">X</kbd>
        </button>
        <button type="button" className="knop groot" disabled={!verbonden || etherIsLeeg(stand)} onMouseDown={geenFocus} onClick={() => void allesUit(regie)} title="Haalt ook de kleuren van de stoelen en de kaart weg.">
          <Trash2 size={18} /> Alles uit
        </button>
      </div>
      <div className="uz-hulp rechts">
        {ongedaan ? (
          <button type="button" className="knop amber" disabled={!verbonden} onMouseDown={geenFocus} onClick={() => herstel(regie)} title={ongedaan.wat}>
            <RotateCcw size={18} /> {ongedaan.knop}
          </button>
        ) : !los && (
          <button type="button" className="knop klein" onMouseDown={geenFocus} onClick={openBeelden} title="Volgende en Live in een eigen venster, voor een tweede scherm">
            <ExternalLink size={16} /> Beelden los
          </button>
        )}
      </div>
    </div>
  );
}
