import type { Stand } from "../typen/Stand";
import type { Uitzendmodus } from "../typen/Uitzendmodus";

export const UITZENDMODI = [
  { id: "TweedeKamer", naam: "Tweede Kamer" },
  { id: "ProvincialeStaten", naam: "Provinciale Staten" },
] as const satisfies readonly { id: Uitzendmodus; naam: string }[];

export type Pagina = "regie" | "zaal" | "stemmingen" | "coalitie" | "cijfers" | "studio" | "avond";

export function zichtbareWerkruimtes(modus: Uitzendmodus | undefined): { id: Pagina; naam: string }[] {
  const ps = modus === "ProvincialeStaten";
  const midden: { id: Pagina; naam: string }[] = ps ? [] : [{ id: "stemmingen", naam: "Stemmingen" }];
  return [
    { id: "regie", naam: "Presets" },
    { id: "zaal", naam: ps ? "Zaal & Kaart" : "Zaal & Camera" },
    ...midden,
    { id: "coalitie", naam: ps ? "Meerderheid" : "Coalitie" },
    { id: "cijfers", naam: "Cijfers" },
    { id: "avond", naam: "Duiding" },
    { id: "studio", naam: "Vormgeving" },
  ];
}

export function etherIsLeeg(stand: Pick<Stand, "ether" | "stoelkleuren" | "ether_stoelbeeld" | "ether_kaartbeeld" | "ether_ar">): boolean {
  return !stand.ether && stand.stoelkleuren.length === 0 && !stand.ether_stoelbeeld && !stand.ether_kaartbeeld && !stand.ether_ar;
}

const projectieCache = new WeakMap<readonly (readonly [number, number])[], readonly { x: number; y: number }[]>();

/** Projectie van de Eerste Kamer in het 320 × 180 aanzicht van de dashboard-schets. */
export function projecteerStoelen(stoelen: readonly (readonly [number, number])[]) {
  if (stoelen.length === 0) return [];
  const gecached = projectieCache.get(stoelen);
  if (gecached) return gecached;
  let minX = Infinity;
  let maxX = -Infinity;
  let minZ = Infinity;
  let maxZ = -Infinity;
  for (let i = 0; i < stoelen.length; i++) {
    const [x, z] = stoelen[i];
    if (x < minX) minX = x;
    if (x > maxX) maxX = x;
    if (z < minZ) minZ = z;
    if (z > maxZ) maxZ = z;
  }
  const schaal = Math.min(140 / Math.max(maxX - minX, 1), 95 / Math.max(maxZ - minZ, 1));
  const midX = (minX + maxX) / 2;
  const resultaat = new Array<{ x: number; y: number }>(stoelen.length);
  for (let i = 0; i < stoelen.length; i++) {
    const [x, z] = stoelen[i];
    resultaat[i] = {
      x: 160 + (x - midX) * schaal,
      y: 145 - (maxZ - z) * schaal,
    };
  }
  projectieCache.set(stoelen, resultaat);
  return resultaat;
}
