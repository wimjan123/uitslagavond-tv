import { setsIn } from "../cijfers/onderdelen.ts";
import type { Cijfers } from "../typen/Cijfers";
import type { Cijferset } from "../typen/Cijferset";
import type { Coalitiecontext } from "../typen/Coalitiecontext";
import type { Partij } from "../typen/Partij";
import type { Stand } from "../typen/Stand";
import type { Coalitiegraphic } from "./coalitie";

export const EK_MEERDERHEID = 38;
export const TK_MEERDERHEID = 76;
/** De Zetels van de Tweede Kamer (Kieswet). */
export const TK_ZETELS = 150;

export function eersteKamerSets(cijfers: Pick<Cijfers, "sets">): Cijferset[] {
  return setsIn(cijfers, "EersteKamer");
}

type Koppelingen = Coalitiecontext["koppelingen"];

function sleutel(partij: string, koppelingen: Koppelingen = {}): string {
  return koppelingen[partij] ?? partij;
}

export function meerderheidskeuze(
  stand: Pick<Stand, "coalitie_keuze" | "kabinet" | "coalitiecontext">,
  graphic?: Coalitiegraphic,
): string[] {
  const koppelingen = graphic?.cijfers?.coalitiecontext?.koppelingen ?? stand.coalitiecontext?.koppelingen;
  return [...new Set((graphic?.partijen ?? stand.coalitie_keuze ?? stand.kabinet ?? []).map((p) => sleutel(p, koppelingen)))];
}

type Kamer = "ek" | "tk";
type Zetels = Cijferset["zetels"];
export type KamerTegel = { partij: Partij } & Record<Kamer, number>;

export function kamerTegels({ partijen, ek, tk, koppelingen }: {
  partijen: readonly Partij[];
  ek?: Zetels;
  tk?: Zetels;
  koppelingen?: Koppelingen;
}): KamerTegel[] {
  const perSleutel = new Map(partijen.map((p) => [p.sleutel, p]));
  const tegels = new Map<string, KamerTegel>();
  function tel(kamer: Kamer, zetels: Zetels = {}) {
    for (const [partij, aantal] of Object.entries(zetels)) {
      if (!aantal) continue;
      const identiteit = sleutel(partij, koppelingen);
      const info = perSleutel.get(identiteit) ?? perSleutel.get(partij);
      if (!info) continue;
      const tegel = tegels.get(identiteit) ?? { partij: { ...info, sleutel: identiteit }, ek: 0, tk: 0 };
      tegel[kamer] += aantal;
      tegels.set(identiteit, tegel);
    }
  }
  tel("ek", ek);
  tel("tk", tk);
  return [...tegels.values()].sort((a, b) => b.ek - a.ek || b.tk - a.tk || a.partij.kort.localeCompare(b.partij.kort, "nl"));
}

export function kamerTelling(zetels: Zetels | undefined, partijen: readonly string[], koppelingen?: Koppelingen): number {
  const selectie = new Set(partijen.map((p) => sleutel(p, koppelingen)));
  return Object.entries(zetels ?? {}).reduce((som, [p, aantal]) => selectie.has(sleutel(p, koppelingen)) ? som + (aantal ?? 0) : som, 0);
}

export function totalen(tegels: readonly KamerTegel[], gekozen: readonly string[]): Record<Kamer, number> {
  const selectie = new Set(gekozen);
  return tegels.reduce((som, tegel) => selectie.has(tegel.partij.sleutel)
    ? { ek: som.ek + tegel.ek, tk: som.tk + tegel.tk }
    : som, { ek: 0, tk: 0 });
}

/** De Meerderheidsgraphic (Coalitie of Coalitiebalk) die in Preview of Live staat, met haar id. */
export function meerderheidGraphic(bron: Stand["klaar"] | Stand["ether"]): { id: number; graphic: Coalitiegraphic } | undefined {
  const g = bron?.graphic;
  return bron && g && (g.sjabloon === "Coalitie" || g.sjabloon === "Coalitiebalk") ? { id: bron.id, graphic: g } : undefined;
}

/**
 * De partijtegels voor set `set`: uit de kopie van de cijfers van de actieve Meerderheidsgraphic
 * als die dezelfde set toont, anders uit de Stand, met de Tweede Kamer van de coalitiecontext.
 * `tk` zegt of er Tweede Kamer-cijfers zijn.
 */
export function meerderheidTegels(
  stand: Pick<Stand, "cijfers" | "coalitiecontext">,
  set: Cijferset | undefined,
  actief: Coalitiegraphic | undefined,
): { tegels: KamerTegel[]; tk: boolean } {
  const snapshot = actief && actief.set === set?.id ? actief.cijfers : undefined;
  const context = snapshot?.coalitiecontext ?? stand.coalitiecontext;
  const tk = context?.tweede_kamer;
  const info = new Map(stand.cijfers.partijen.map((p) => [p.sleutel, p]));
  for (const p of [...(snapshot?.partijen ?? []), ...(tk?.partijen ?? [])]) info.set(p.sleutel, p);
  const tegels = kamerTegels({
    partijen: [...info.values()],
    ek: (snapshot?.set ?? set)?.zetels,
    tk: tk?.set.zetels,
    koppelingen: context?.koppelingen,
  });
  return { tegels, tk: !!tk };
}

