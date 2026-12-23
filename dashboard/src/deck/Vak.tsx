import type { ReactNode } from "react";
import { useRegie } from "../regie/regie";

/** Een keuze op het scherm Uitzending: rood als hij live is, groen als hij klaarstaat. */
export function Vak({ naam, onder, klaar, live, klik, hoek, titel }: {
  naam: string;
  onder?: string;
  klaar: boolean;
  live: boolean;
  klik: () => void;
  hoek?: ReactNode;
  titel?: string;
}) {
  const regie = useRegie();
  return (
    <button
      type="button"
      className={`uz-provincie${live ? " is-live" : ""}${klaar && !live ? " is-klaar" : ""}`}
      disabled={regie.staat !== "verbonden"}
      title={titel}
      onMouseDown={(e) => e.preventDefault()}
      onClick={klik}
    >
      <span className="uz-provincie-naam">{naam}</span>
      {onder && <span className="uz-provincie-stand">{onder}</span>}
      {(live || klaar) && <span className="uz-vlag">{live ? "Live" : "Volgende"}</span>}
      {hoek}
    </button>
  );
}
