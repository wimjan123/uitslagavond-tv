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
    { id: "regie", naam: "Regie" },
    { id: "zaal", naam: ps ? "Zaal & Kaart" : "Zaal & Camera" },
    ...midden,
    { id: "coalitie", naam: ps ? "Meerderheid" : "Coalitie" },
    { id: "cijfers", naam: "Cijfers" },
    { id: "studio", naam: "Studio" },
  ];
}

export function etherIsLeeg(stand: Pick<Stand, "ether" | "stoelkleuren" | "ether_stoelbeeld">): boolean {
  return !stand.ether && stand.stoelkleuren.length === 0 && !stand.ether_stoelbeeld;
}
