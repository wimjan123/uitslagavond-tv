// Videowand-lade (#74): slide-over vanuit de Videowand-pil rechts in de transportbalk. Live
// voorbeeld van het eigen beeld van de wand, standkeuze, Vergrendel aanraking en Stuur Preview
// naar Videowand. De wand zelf heeft geen grote menu's; hier stuurt de Regie haar.
import { LiveBeeld } from "../regie/LiveBeeld";
import { ImageOff, Lock, LockOpen, Send, Tv, X } from "lucide-react";
import { useBeelden, useRegie } from "../regie/regie";
import {
  STUUR_PREVIEW,
  WANDSTANDEN,
  kanStuurPreview,
  vergrendel,
  videowandStatus,
  zetStand,
} from "../regie/videowand";

const VIDEOWAND = "videowand";

export function VideowandLade({ opSluit }: { opSluit: () => void }) {
  const regie = useRegie();
  const beelden = useBeelden();
  const stand = regie.stand?.stand;
  const status = videowandStatus(stand, regie.rendererstatus);
  const verbonden = regie.staat === "verbonden" && !!stand;
  const kanSturen = verbonden && kanStuurPreview(stand);
  const stuur = (o: Parameters<typeof regie.stuur>[0]) => void regie.stuur(o, VIDEOWAND);
  const beeld = beelden.Videowand;

  return (
    <div className="drawer-backdrop" onClick={opSluit}>
      <div className="drawer-panel" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Videowand">
        <div className="pane-head">
          <div className="pane-title">
            <Tv size={14} />
            <span>Videowand</span>
          </div>
          <button type="button" className="btn icon sm ghost" onClick={opSluit} aria-label="Sluiten">
            <X size={15} />
          </button>
        </div>

        <div className="inspector-scroll">
          <figure className="wand-voorbeeld">
            <div className={`wand-beeld${status.vergrendeld ? " is-vergrendeld" : ""}`}>
              {beeld ? (
                <LiveBeeld monitor="Videowand" alt={`Videowand: ${status.samenvatting}`} />
              ) : (
                <div className="wand-leeg">
                  <ImageOff size={18} />
                  <span>Geen beeld van de wand</span>
                  <small>De Preview-renderer tekent het live voorbeeld.</small>
                </div>
              )}
            </div>
            <figcaption className="wand-onderschrift">
              <span className="wand-samenvatting">
                {status.vergrendeld && (
                  <span className="wand-slot" title="De Presentator kan niets aantikken">
                    <Lock size={11} /> Vergrendeld
                  </span>
                )}
                {status.samenvatting}
              </span>
              <span className="wand-renderer">
                <span className={`dot ${status.stip}`} />
                {status.geweigerd
                  ? "Videowand-renderer: andere versie"
                  : status.verbonden
                    ? `Videowand-renderer verbonden · ${status.machines.join(", ")}`
                    : "Videowand-renderer niet verbonden"}
              </span>
            </figcaption>
          </figure>

          <div className="field">
            <label id="wandstand-label">Wand toont</label>
            <div className="seg" role="group" aria-labelledby="wandstand-label">
              {WANDSTANDEN.map(({ id, naam }) => (
                <button
                  key={id}
                  type="button"
                  className={status.stand === id ? "active amber" : ""}
                  aria-pressed={status.stand === id}
                  disabled={!verbonden}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => status.stand !== id && stuur(zetStand(id))}
                >
                  {naam}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <label>Aanraking</label>
            <button
              type="button"
              className={`btn wand-vergrendel${status.vergrendeld ? " is-aan" : ""}`}
              aria-pressed={status.vergrendeld}
              disabled={!verbonden}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => stuur(vergrendel(!status.vergrendeld))}
            >
              {status.vergrendeld ? <Lock size={14} /> : <LockOpen size={14} />}
              <span>{status.vergrendeld ? "Vergrendeld: geef aanraking vrij" : "Vergrendel aanraking"}</span>
            </button>
            <p className="wand-hint">
              {status.vergrendeld
                ? "De wand negeert tikken. Wat je hier kiest, gaat gewoon door."
                : "De Presentator tikt op de wand: Provincies, kleurmodi en partijtegels."}
            </p>
          </div>

          <button
            type="button"
            className="btn lg preview wand-stuur"
            disabled={!kanSturen}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => stuur(STUUR_PREVIEW)}
            title={kanSturen ? "Zet de Kaart of Meerderheid uit Preview op de wand; Preview en Live blijven staan" : "Zet eerst een Kaart-Standpunt, Kaartbeeld of Meerderheid klaar in Preview"}
          >
            <Send size={14} />
            <span>Stuur Preview naar Videowand</span>
          </button>

          {regie.melding?.bij === VIDEOWAND && (
            <div role="status" className="melding-balk">{regie.melding.tekst}</div>
          )}
        </div>
      </div>
    </div>
  );
}
