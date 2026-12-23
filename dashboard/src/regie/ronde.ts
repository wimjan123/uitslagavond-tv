// Het Provincierondje op het scherm Uitzending. De server telt de tijd; hier staat alleen wat de knoppen
// tonen en hoe je de volgorde aantikt.
import type { Onderdeel } from "../typen/Onderdeel";
import type { Ronde } from "../typen/Ronde";
import { provincies } from "../cijfers/onderdelen.ts";

/** Gelijk aan `ronde::RONDE_MIN_S` en `RONDE_MAX_S`. */
export const MIN_S = 4;
export const MAX_S = 60;

/** Een Provincie aantikken: achteraan erbij, of eruit. */
export function tik(volgorde: readonly Onderdeel[], p: Onderdeel): Onderdeel[] {
  return volgorde.includes(p) ? volgorde.filter((q) => q !== p) : [...volgorde, p];
}

export const ALLE: readonly Onderdeel[] = provincies;

/** Hoe lang het hele rondje duurt, zoals "1 min 48 s". */
export function duur(r: Pick<Ronde, "volgorde" | "seconden">): string {
  const s = r.volgorde.length * r.seconden;
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min${s % 60 ? ` ${s % 60} s` : ""}`;
}
