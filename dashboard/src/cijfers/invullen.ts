// Cijfers invullen in Redactie: hoeveel Zetels er nog verdeeld moeten worden en hoe ver elk
// onderdeel is, in gewone taal.
import type { Cijfers } from "../typen/Cijfers";
import type { Cijferset } from "../typen/Cijferset";
import type { Onderdeel } from "../typen/Onderdeel";
import { bronsoorten, doorrekeningMelding, hoogsteSet, setsIn, som, zetelaantal } from "./onderdelen.ts";

export interface Verdeling {
  toon: "goed" | "let-op" | "leeg";
  tekst: string;
}

const zetels = (n: number) => (n === 1 ? "1 zetel" : `${n} zetels`);

/** Of de Zetels van een set samen kloppen met het aantal van het onderdeel. */
export function verdeling(totaal: number, capaciteit: number): Verdeling {
  if (totaal === 0) return { toon: "leeg", tekst: "Nog niets ingevuld" };
  if (totaal === capaciteit) return { toon: "goed", tekst: `Alle ${zetels(capaciteit)} verdeeld` };
  if (totaal < capaciteit) return { toon: "let-op", tekst: `Nog ${zetels(capaciteit - totaal)} te verdelen` };
  return { toon: "let-op", tekst: `${zetels(totaal - capaciteit)} te veel` };
}

/** De sets die de Redactie kan kiezen: alles van nu. Oude uitslagen staan in Voorbereiden. */
export function setsVanNu(cijfers: Cijfers, onderdeel: Onderdeel): Cijferset[] {
  return setsIn(cijfers, onderdeel).filter((s) => !s.historisch);
}

/** Hoe ver een onderdeel is, voor de lijst links. */
export function voortgang(cijfers: Cijfers, onderdeel: Onderdeel): Verdeling {
  const sets = setsVanNu(cijfers, onderdeel);
  const set = hoogsteSet(sets);
  if (!set) return { toon: "leeg", tekst: onderdeel === "EersteKamer" ? doorrekeningMelding(cijfers) : "Nog geen cijfers" };
  if (set.soort === "doorrekening") return { toon: "goed", tekst: "Rekent zichzelf uit" };
  const v = verdeling(som(set), zetelaantal(cijfers, onderdeel));
  return v.toon === "goed" ? { toon: "goed", tekst: bronsoorten[set.soort].naam } : v;
}
