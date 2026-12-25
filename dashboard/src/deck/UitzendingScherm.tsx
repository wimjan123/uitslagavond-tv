// Uitzending en AR: de schermen van de regie tijdens de uitzending, in hetzelfde kader. Op Uitzending staan de
// beelden over het hele scherm, op AR die op de tafel in de studio. Al het andere staat in Voorbereiden.
import type { Kant } from "../regie/keuzes";
import { useRegie } from "../regie/regie";
import { Kiezer } from "./Kiezer";
import { LiveKader } from "./LiveKader";

export function UitzendingScherm({ kant, opVoorbereiden }: { kant: Kant; opVoorbereiden: () => void }) {
  const stand = useRegie().stand?.stand;
  if (!stand) return <p className="wachten">Wachten op de server…</p>;
  if (kant === "ar" && (stand.uitzendmodus !== "ProvincialeStaten" || !stand.studio)) {
    return <p className="wachten">AR werkt alleen bij Provinciale Staten, met een studio die op de server geladen is.</p>;
  }
  return (
    <LiveKader stand={stand}>
      <Kiezer key={stand.uitzendmodus} kant={kant} stand={stand} opVoorbereiden={opVoorbereiden} />
    </LiveKader>
  );
}
