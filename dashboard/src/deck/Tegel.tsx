// Een keuze met haar beeld: groen als ze klaarstaat, rood als ze live is.
import type { ReactNode } from "react";
import { useRegie } from "../regie/regie";

function geenFocus(e: React.MouseEvent) {
  // Na een keuze in de uitklaplijst moet Spatie weer Take bedienen.
  if (document.activeElement instanceof HTMLSelectElement) document.activeElement.blur();
  e.preventDefault();
}

export function Tegel({ naam, onder, klaar, live, klik, beeld, nummer, toets, ster, opBeeld, titel, hoek }: {
  naam: string;
  onder?: string;
  klaar: boolean;
  live: boolean;
  klik: () => void;
  beeld: ReactNode;
  nummer?: number;
  /** Het nummer is ook een toets. */
  toets?: boolean;
  ster?: ReactNode;
  /** De naam staat onderin het beeld in plaats van eronder. */
  opBeeld?: boolean;
  titel?: string;
  /** Rechtsonder in het beeld, zoals de duur van een beweging. */
  hoek?: ReactNode;
}) {
  const regie = useRegie();
  // naast de naam, want in het beeld dekt hij de tekst van de Graphic af
  const vlag = (live || klaar) && <span className="tegel-vlag">{live ? "Live" : "Volgende"}</span>;
  return (
    <div className={`tegel${opBeeld ? " op-beeld" : ""}${live ? " is-live" : ""}${klaar && !live ? " is-klaar" : ""}`}>
      <button type="button" className="tegel-kies" disabled={regie.staat !== "verbonden"} onMouseDown={geenFocus} onClick={klik} title={titel ?? naam}>
        <span className="tegel-beeld">
          {beeld}
          {opBeeld && vlag}
          {hoek && <span className="tegel-hoek">{hoek}</span>}
        </span>
        <span className="tegel-naam">
          {nummer !== undefined && (toets ? <kbd className="key">{nummer}</kbd> : <span className="tegel-nummer mono">{nummer}</span>)}
          <span className="tegel-tekst">{naam}{onder && <small>{onder}</small>}</span>
          {!opBeeld && vlag}
        </span>
      </button>
      {ster}
    </div>
  );
}
