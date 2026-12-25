// Klein beeld van de Kaart in de kleuren van een Kaartbeeld, voor een Preset en voor een keuze.
import { memo } from "react";
import { hoogsteSet, setsIn, vergelijkingsset, voorgangersIn } from "../cijfers/onderdelen";
import type { Cijfers } from "../typen/Cijfers";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Kaartstijl } from "../typen/Kaartstijl";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Svgkaart } from "../typen/Svgkaart";
import { STANDAARD_STIJL } from "../typen/standaardStijl";

// de server vult de standaard altijd helemaal in
const STANDAARD = STANDAARD_STIJL.kaart!;

const mengsel = (kleur: string, deel: number, basis: string) => `color-mix(in srgb, ${kleur} ${Math.round(deel * 100)}%, ${basis})`;

/** Een getal van -1 tot 1 of 0 tot 1 per Provincie, naar de grootste waarde van alle Provincies. */
function schaal(cijfers: Cijfers, kb: Kaartbeeld): Map<Onderdeel, number> {
  const uit = new Map<Onderdeel, number>();
  const partij = cijfers.partijen.find((p) => p.sleutel === kb.partij);
  if (!partij) return uit;
  for (const s of cijfers.sets) {
    const o = s.onderdeel;
    if (!o?.startsWith("PV") || uit.has(o)) continue;
    const set = hoogsteSet(setsIn(cijfers, o));
    if (!set) continue;
    const nu = set.zetels[partij.sleutel] ?? 0;
    if (kb.modus === "Partijsterkte") {
      uit.set(o, nu / Math.max(1, Object.values(set.zetels).reduce((a: number, z) => a + (z ?? 0), 0)));
    } else {
      const vorige = vergelijkingsset(cijfers, o);
      if (vorige) uit.set(o, nu - [partij.sleutel, ...voorgangersIn(partij, o)].reduce((a, p) => a + (vorige.zetels[p] ?? 0), 0));
    }
  }
  const grootste = Math.max(0.0001, ...[...uit.values()].map(Math.abs));
  for (const [o, v] of uit) uit.set(o, v / grootste);
  return uit;
}

/** De kleur van elke Provincie, bij benadering zoals `Kaartbeeld::kleuren`. */
function provinciekleuren(cijfers: Cijfers, kb: Kaartbeeld | undefined, stijl: Kaartstijl): (o: Onderdeel) => string {
  const binnen = stijl.binnen ?? STANDAARD.binnen!;
  const waarden = kb?.partij ? schaal(cijfers, kb) : null;
  const partij = cijfers.partijen.find((p) => p.sleutel === kb?.partij);
  return (o) => {
    const set = kb && hoogsteSet(setsIn(cijfers, o));
    if (!set) return stijl.neutraal;
    if (kb.modus === "Binnen") return binnen;
    if (kb.modus === "GrootstePartij") {
      const [sleutel] = Object.entries(set.zetels).reduce((a, b) => ((b[1] ?? 0) > (a[1] ?? -1) ? b : a), ["", -1] as [string, number | undefined]);
      return cijfers.partijen.find((p) => p.sleutel === sleutel)?.kleur ?? binnen;
    }
    const v = waarden?.get(o);
    if (v === undefined) return binnen;
    if (kb.modus === "Partijsterkte") return mengsel(partij?.kleur ?? binnen, 0.12 + 0.88 * v, binnen);
    return mengsel(v < 0 ? stijl.verlies ?? STANDAARD.verlies! : stijl.winst ?? STANDAARD.winst!, Math.abs(v), binnen);
  };
}

export const Kaartplaatje = memo(function Kaartplaatje({ kaart, cijfers, stijl: s, kaartbeeld, provincie }: {
  kaart: Svgkaart;
  cijfers: Cijfers;
  stijl: Kaartstijl | undefined;
  kaartbeeld?: Kaartbeeld;
  provincie?: Onderdeel | null;
}) {
  const [x, y, b, h] = kaart.view_box;
  const stijl = s ?? STANDAARD;
  const kleur = provinciekleuren(cijfers, kaartbeeld, stijl);
  return (
    <svg className="schets" viewBox={`${x} ${y - h * 0.06} ${b} ${h * 1.12}`} role="img" aria-label="Klein beeld: Kaart van Nederland" style={{ background: stijl.zee }}>
      {kaart.provincies.map((q) => (
        <path key={q.code} d={q.pad} fillRule="evenodd" fill={kleur(q.code)} opacity={provincie && provincie !== q.code ? 0.35 : 1} stroke={stijl.zee} strokeWidth={1} vectorEffect="non-scaling-stroke" />
      ))}
    </svg>
  );
});
