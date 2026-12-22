import type { Stand } from "../typen/Stand";
import type { Uitzendmodus } from "../typen/Uitzendmodus";

export const UITZENDMODI = [
  { id: "TweedeKamer", naam: "Tweede Kamer" },
  { id: "ProvincialeStaten", naam: "Provinciale Staten" },
] as const satisfies readonly { id: Uitzendmodus; naam: string }[];

export type Pagina = "regie" | "zaal" | "stemmingen" | "coalitie" | "cijfers" | "studio";

export function zichtbareWerkruimtes(modus: Uitzendmodus | undefined): { id: Pagina; naam: string }[] {
  const ps = modus === "ProvincialeStaten";
  const midden: { id: Pagina; naam: string }[] = ps ? [] : [{ id: "stemmingen", naam: "Stemmingen" }];
  return [
    { id: "regie", naam: "Presets" },
    { id: "zaal", naam: ps ? "Zaal & Kaart" : "Zaal & Camera" },
    ...midden,
    { id: "coalitie", naam: ps ? "Meerderheid" : "Coalitie" },
    { id: "cijfers", naam: "Cijfers" },
    { id: "studio", naam: "Studio" },
  ];
}

export function etherIsLeeg(stand: Pick<Stand, "ether" | "stoelkleuren" | "ether_stoelbeeld" | "ether_kaartbeeld">): boolean {
  return !stand.ether && stand.stoelkleuren.length === 0 && !stand.ether_stoelbeeld && !stand.ether_kaartbeeld;
}

/** Projectie van de Eerste Kamer in het 320 × 180 aanzicht van de dashboard-schets. */
export function projecteerStoelen(stoelen: readonly (readonly [number, number])[]) {
  if (stoelen.length === 0) return [];
  const xs = stoelen.map(([x]) => x);
  const zs = stoelen.map(([, z]) => z);
  const minX = Math.min(...xs);
  const maxX = Math.max(...xs);
  const minZ = Math.min(...zs);
  const maxZ = Math.max(...zs);
  const schaal = Math.min(140 / Math.max(maxX - minX, 1), 95 / Math.max(maxZ - minZ, 1));
  return stoelen.map(([x, z]) => ({
    x: 160 + (x - (minX + maxX) / 2) * schaal,
    y: 145 - (maxZ - z) * schaal,
  }));
}
