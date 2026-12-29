// De plek van een favoriet volgt uit zijn nummer en verandert nooit vanzelf: nummer 5 staat altijd in het midden van
// de eerste bladzijde, ook als er een favoriet weggaat. Uitzending en AR hebben elk hun eigen plekken.
import { plekVan } from "../presets/presets.ts";
import type { Preset } from "../typen/Preset";

export const PER_BLAD = 9;

export interface Vakje {
  plek: number;
  preset?: Preset;
}

/** De bladzijden waar iets op staat; de eerste is er altijd, want die heeft de toetsen. */
export function bladen(favorieten: readonly Preset[]): number[] {
  return [...new Set([0, ...favorieten.map((p) => Math.floor((plekVan(p) - 1) / PER_BLAD))])].sort((a, b) => a - b);
}

export function vakjes(favorieten: readonly Preset[], blad: number): Vakje[] {
  return Array.from({ length: PER_BLAD }, (_, i) => {
    const plek = blad * PER_BLAD + i + 1;
    return { plek, preset: favorieten.find((p) => plekVan(p) === plek) };
  });
}

export const bladNaam = (blad: number): string => `${blad * PER_BLAD + 1} tot ${(blad + 1) * PER_BLAD}`;
