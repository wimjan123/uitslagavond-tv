// De Kabinetsteller in de Regie (#71): wanneer de kleine teller aan kan op een Zetelverdeling of
// Zetelbalk, en wat hij gaat tellen. De server rekent het zelf uit bij klaarzetten
// (`Bloksoort::Kabinetsteller`); dit is de voorproef in het formulier.
import { DOORREKENING } from "../cijfers/onderdelen.ts";
import { EK_MEERDERHEID, TK_MEERDERHEID, kamerTelling } from "../coalitie/meerderheid.ts";
import type { Stand } from "../typen/Stand";

export interface Kamerstand {
  naam: "Eerste Kamer" | "Tweede Kamer";
  zetels: number;
  drempel: number;
}

type Deel = Pick<Stand, "uitzendmodus" | "kabinet" | "coalitiecontext" | "cijfers">;

/** Of de Kabinetsteller bij deze set kan: alleen een Eerste Kamer-set of de Doorrekening, in Uitzendmodus Provinciale Staten. */
export function kanKabinetsteller(stand: Deel, setId: string): boolean {
  if (stand.uitzendmodus !== "ProvincialeStaten") return false;
  return setId === DOORREKENING || stand.cijfers.sets.some((s) => s.id === setId && s.onderdeel === "EersteKamer");
}

/** Wat de Kabinetsteller telt bij set `setId`: de Eerste Kamer richting 38 en, met de Tweede Kamer uit Open Data, de Tweede Kamer richting 76. `null` zonder Kabinet of zonder die set. */
export function kabinetstelling(stand: Deel, setId: string): Kamerstand[] | null {
  const kabinet = stand.kabinet ?? [];
  const set = stand.cijfers.sets.find((s) => s.id === setId);
  if (!kabinet.length || !set) return null;
  const koppelingen = stand.coalitiecontext?.koppelingen;
  const uit: Kamerstand[] = [{ naam: "Eerste Kamer", zetels: kamerTelling(set.zetels, kabinet, koppelingen), drempel: EK_MEERDERHEID }];
  const tk = stand.coalitiecontext?.tweede_kamer;
  if (tk) uit.push({ naam: "Tweede Kamer", zetels: kamerTelling(tk.set.zetels, kabinet, koppelingen), drempel: TK_MEERDERHEID });
  return uit;
}

/** De telling als één regel: "Eerste Kamer 27 / 38 · Tweede Kamer 62 / 76". */
export function kabinetsregel(kamers: readonly Kamerstand[]): string {
  return kamers.map((k) => `${k.naam} ${k.zetels} / ${k.drempel}`).join(" · ");
}
