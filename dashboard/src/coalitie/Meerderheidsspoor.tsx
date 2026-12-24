// De smalle balk van één Kamer in de Meerderheidsbouwer: de gekozen Partijen in hun kleur naar
// rato van de Zetels, met de streep bij de Meerderheid. Gedeeld door de werkruimte Meerderheid en
// de tablet.
import { memo } from "react";
import type { KamerTegel } from "./meerderheid";

export const Meerderheidsspoor = memo(function Meerderheidsspoor({ tegels, gekozen, kamer, capaciteit, drempel, className }: {
  tegels: readonly KamerTegel[];
  gekozen: ReadonlySet<string>;
  kamer: "ek" | "tk";
  capaciteit: number;
  drempel: number;
  className?: string;
}) {
  return (
    <div className={className ? `meerderheid-spoor ${className}` : "meerderheid-spoor"} aria-hidden="true">
      {tegels.filter((t) => gekozen.has(t.partij.sleutel) && t[kamer] > 0).map((t) => (
        <span key={t.partij.sleutel} style={{ backgroundColor: t.partij.kleur, width: `${(t[kamer] / capaciteit) * 100}%` }} />
      ))}
      <i style={{ left: `${(drempel / capaciteit) * 100}%` }} />
    </div>
  );
});
