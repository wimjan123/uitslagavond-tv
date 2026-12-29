// De plek van een favoriet volgt uit zijn nummer en verandert nooit vanzelf: nummer 5 staat altijd in het midden van
// de eerste bladzijde, ook als er een favoriet weggaat of bij het andere scherm hoort.
import { hoortBij } from "../presets/presets.ts";
import type { Preset } from "../typen/Preset";
import type { Kant } from "./keuzes.ts";

export const PER_BLAD = 9;

export type Vakje =
  | { nummer: number; soort: "favoriet"; preset: Preset }
  /** Op dit nummer staat een favoriet van het andere scherm. */
  | { nummer: number; soort: "elders" }
  | { nummer: number; soort: "leeg" };

export const bladVan = (nummer: number): number => Math.floor((nummer - 1) / PER_BLAD);

/** De bladzijden waar op dit scherm iets op staat; de eerste is er altijd, want die heeft de toetsen. */
export function bladen(kant: Kant, presets: readonly Preset[]): number[] {
  return [...new Set([0, ...presets.filter((p) => hoortBij(kant, p)).map((p) => bladVan(p.nummer))])].sort((a, b) => a - b);
}

export function vakjes(kant: Kant, presets: readonly Preset[], blad: number): Vakje[] {
  return Array.from({ length: PER_BLAD }, (_, i) => {
    const nummer = blad * PER_BLAD + i + 1;
    const preset = presets.find((p) => p.nummer === nummer);
    if (!preset) return { nummer, soort: "leeg" };
    return hoortBij(kant, preset) ? { nummer, soort: "favoriet", preset } : { nummer, soort: "elders" };
  });
}

/** Waar je begint: op de eerste bladzijde met een favoriet van dit scherm. */
export function eersteBlad(kant: Kant, presets: readonly Preset[]): number {
  const eigen = presets.filter((p) => hoortBij(kant, p)).map((p) => bladVan(p.nummer));
  return eigen.length > 0 ? Math.min(...eigen) : 0;
}

export const bladNaam = (blad: number): string => `${blad * PER_BLAD + 1} tot ${(blad + 1) * PER_BLAD}`;
