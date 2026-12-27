// De Coalitiebouwer: de teller naar 76 en welke coalitie er klaarstaat of in beeld is.
import { diepGelijk } from "../gelijk.ts";
import type { GenummerdeStand } from "../typen/GenummerdeStand";
import type { Graphic } from "../typen/Graphic";
import type { Opdracht } from "../typen/Opdracht";
import type { Partij } from "../typen/Partij";
import type { Stand } from "../typen/Stand";
import type { Antwoord } from "../verbinding";
import { EK_MEERDERHEID, TK_MEERDERHEID, kamerTegels, kamerTelling } from "./meerderheid.ts";

/** Gelijk aan `uitslagindeling::HUIDIGE_KAMER`: de Zetels van de Kamer uit de open data. */
export const HUIDIGE_KAMER = "huidige-kamer";
/** Gelijk aan `coalitie::MEERDERHEID`. */
export const MEERDERHEID = 76;

export type Coalitiegraphic = Extract<Graphic, { sjabloon: "Coalitie" | "Coalitiebalk" }>;

/** De Zetels per Partij in een set; bij de huidige Kamer de Zetels van elke Fractie bij haar Partij
 * (gelijk aan `Zetelstand::van_kamer`). */
export function zetelsVan(s: Stand, set: string): Record<string, number> {
  if (set !== HUIDIGE_KAMER) return { ...(s.cijfers.sets.find((x) => x.id === set)?.zetels ?? {}) };
  const uit: Record<string, number> = {};
  for (const f of s.kamer.fracties) {
    const p = s.kamer.partij_van[f.id];
    if (p) uit[p] = (uit[p] ?? 0) + f.zetels;
  }
  return uit;
}

/** De Zetels van de gekozen Partijen samen; dubbel telt één keer (gelijk aan `coalitie::Telling::van`). */
export function telling(zetels: Record<string, number>, partijen: string[]): number {
  return [...new Set(partijen)].reduce((som, p) => som + (zetels[p] ?? 0), 0);
}

/** De regel onder de teller in het dashboard (DESIGN.md, Coalitiebouwer Arc). */
export function regel(zetels: number): string {
  const nog = MEERDERHEID - zetels;
  return nog <= 0 ? "meerderheid" : `nog ${nog} ${nog === 1 ? "Zetel" : "Zetels"} tot een meerderheid`;
}

/** Een Partij aantikken: erbij als ze er niet in zat, anders eraf. */
export function wissel(partijen: string[], sleutel: string): string[] {
  return partijen.includes(sleutel) ? partijen.filter((p) => p !== sleutel) : [...partijen, sleutel];
}

function alsCoalitie(g: Graphic | undefined): Coalitiegraphic | null {
  return g && (g.sjabloon === "Coalitie" || g.sjabloon === "Coalitiebalk") ? g : null;
}

/** De coalitie die de Coalitiebouwer bijwerkt: die in de Ether, anders die klaarstaat. */
function coalitieInBeeld(s: Stand): Coalitiegraphic | null {
  return alsCoalitie(s.ether?.graphic) ?? alsCoalitie(s.klaar?.graphic);
}

/** Wat één scherm van de Coalitiebouwer onthoudt. Maak hem met `nieuweKeuze`; alleen `bouwer`, `tik`,
 * `wis`, `beantwoord` en `volg` kijken erin. */
export interface Eigenkeuze {
  readonly partijen: readonly string[];
  /** Vanaf dit volgnummer kent de server deze keuze en geldt de Stand weer; `Infinity` zolang de
   * server nog niet antwoordde. */
  readonly vanaf: number;
  /** Of dit scherm zonder coalitie in beeld zelf een keuze mag opbouwen, zoals het dashboard. De
   * tablet werkt alleen een coalitie in beeld bij. */
  readonly zelf: boolean;
}

export function nieuweKeuze(zelf: boolean): Eigenkeuze {
  return { partijen: [], vanaf: 0, zelf };
}

/** De keuze na een nieuwe Stand. Een coalitie in beeld gaat voor, ook als een ander scherm haar
 * wijzigde; alleen een eigen tik die de server nog niet verwerkte, blijft zolang staan. Gaat de
 * coalitie uit beeld, dan bouwt het dashboard verder op haar laatste Partijen. */
export function volg(k: Eigenkeuze, { volgnummer, stand }: GenummerdeStand): Eigenkeuze {
  if (volgnummer < k.vanaf) return k;
  const inBeeld = coalitieInBeeld(stand);
  if (!inBeeld || diepGelijk(inBeeld.partijen, k.partijen)) return k;
  return { ...k, partijen: inBeeld.partijen, vanaf: 0 };
}

/** Wat de Coalitiebouwer toont, op het dashboard en op de tablet. */
export interface Bouwer {
  /** De gekozen Partijen: die van de coalitie in beeld, anders de eigen keuze. */
  partijen: string[];
  /** De Zetels per Partij in de gekozen set. */
  zetels: Record<string, number>;
  /** De Partijen met Zetels, van groot naar klein. */
  volgorde: Partij[];
  totaal: number;
}

export function bouwer(nu: GenummerdeStand, set: string | undefined, keuze: Eigenkeuze): Bouwer {
  const partijen = keuze.zelf || coalitieInBeeld(nu.stand) ? [...volg(keuze, nu).partijen] : [];
  const zetels = set === undefined ? {} : zetelsVan(nu.stand, set);
  const volgorde = nu.stand.cijfers.partijen
    .filter((p) => (zetels[p.sleutel] ?? 0) > 0)
    .sort((a, b) => zetels[b.sleutel] - zetels[a.sleutel]);
  return { partijen, zetels, volgorde, totaal: telling(zetels, partijen) };
}

/** Een wijziging op dit scherm: de nieuwe keuze, en de Opdracht die erbij hoort. Zonder coalitie in
 * beeld houdt het dashboard de keuze bij zich (`null`). */
export interface Wijziging {
  keuze: Eigenkeuze;
  opdracht: Extract<Opdracht, { soort: "ZetCoalitie" }> | null;
}

function kies(nu: GenummerdeStand, keuze: Eigenkeuze, partijen: string[]): Wijziging {
  if (keuze.zelf && !coalitieInBeeld(nu.stand)) return { keuze: { ...keuze, partijen, vanaf: 0 }, opdracht: null };
  return { keuze: { ...keuze, partijen, vanaf: Infinity }, opdracht: { soort: "ZetCoalitie", partijen } };
}

/** Een Partij aantikken. De andere gekozen Partijen blijven. */
export function tik(nu: GenummerdeStand, keuze: Eigenkeuze, partij: string): Wijziging {
  return kies(nu, keuze, wissel(bouwer(nu, undefined, keuze).partijen, partij));
}

/** Alle Partijen eruit. */
export function wis(nu: GenummerdeStand, keuze: Eigenkeuze): Wijziging {
  return kies(nu, keuze, []);
}

/** Het antwoord van de server op de Opdracht bij `verstuurd`. Na een nieuwere tik telt het niet meer. */
export function beantwoord(keuze: Eigenkeuze, verstuurd: Eigenkeuze, antwoord: Antwoord): Eigenkeuze {
  if (keuze !== verstuurd) return keuze;
  return { ...keuze, vanaf: antwoord.uitgevoerd ? antwoord.volgnummer : 0 };
}

/** De coalitie in woorden: de korte namen op volgorde, of de set als er nog niemand in zit. */
export function coalitieTekst(g: Coalitiegraphic): string {
  const context = g.cijfers?.coalitiecontext;
  if (g.cijfers && context) {
    const tk = g.zonder_tk_context ? undefined : context.tweede_kamer;
    const gekozen = new Set(g.partijen.map((p) => context.koppelingen[p] ?? p));
    const korte = kamerTegels({
      partijen: [...(tk?.partijen ?? []), ...g.cijfers.partijen],
      ek: g.cijfers.set.zetels, tk: tk?.set.zetels, koppelingen: context.koppelingen,
    }).filter((t) => gekozen.has(t.partij.sleutel)).map((t) => t.partij.kort);
    return korte.length ? new Intl.ListFormat("nl").format(korte) : `${g.cijfers.set.label}: nog geen Partijen`;
  }
  const partijen = (g.cijfers?.partijen ?? []).filter((p) => g.partijen.includes(p.sleutel));
  const korte = partijen.length ? partijen.map((p) => p.kort) : g.partijen;
  if (korte.length === 0) return `${g.cijfers?.set.label ?? g.set}: nog geen Partijen`;
  return korte.length === 1 ? korte[0] : `${korte.slice(0, -1).join(", ")} en ${korte[korte.length - 1]}`;
}

/** Plekken op een halve cirkel met deze straal, van links naar rechts, rond (0, 0); y omhoog is min. */
export function boog(n: number, straal: number): { x: number; y: number }[] {
  return Array.from({ length: n }, (_, i) => {
    const hoek = n === 1 ? Math.PI / 2 : Math.PI - (Math.PI * i) / (n - 1);
    // geen -0 of 1e-14 aan de uiteinden
    const rond = (v: number) => (Math.abs(v) < 1e-9 ? 0 : v);
    return { x: rond(straal * Math.cos(hoek)), y: rond(-straal * Math.sin(hoek)) };
  });
}

/** Een coalitie in Live met haar uitgezonden Zetels en die met de cijfers van nu uit haar eigen set
 * (niet uit de set die de Regie voor een kopie kiest); `null` zonder coalitie in Live of zonder
 * bewaarde cijfers. */
export function nuVanLive(s: Stand): { live: number; nu: number } | null {
  const g = alsCoalitie(s.ether?.graphic);
  if (!g?.cijfers) return null;
  return { live: telling(g.cijfers.set.zetels, g.partijen), nu: telling(zetelsVan(s, g.set), g.partijen) };
}

/** Of de cijfers van nu de live coalitie over of onder de meerderheid zetten. Dan mag Update haar niet
 * stil in Live bijwerken: zo'n omslag is nieuws en moet eerst in Preview te zien zijn. */
export function meerderheidSlaatOm(s: Stand): boolean {
  const live = alsCoalitie(s.ether?.graphic);
  const c = live?.cijfers;
  const oud = c?.coalitiecontext;
  if (live && c && oud) {
    const nu = s.coalitiecontext;
    const ekNu = s.cijfers.sets.find((set) => set.id === live.set);
    if (ekNu && (kamerTelling(c.set.zetels, live.partijen, oud.koppelingen) >= EK_MEERDERHEID)
      !== (kamerTelling(ekNu.zetels, live.partijen, nu?.koppelingen) >= EK_MEERDERHEID)) return true;

    const tkOud = oud.tweede_kamer;
    const tkNu = nu?.tweede_kamer;
    return !live.zonder_tk_context && !!tkOud && !!tkNu
      && (kamerTelling(tkOud.set.zetels, live.partijen, oud.koppelingen) >= TK_MEERDERHEID)
      !== (kamerTelling(tkNu.set.zetels, live.partijen, nu.koppelingen) >= TK_MEERDERHEID);
  }
  const n = nuVanLive(s);
  return !!n && n.live >= MEERDERHEID !== n.nu >= MEERDERHEID;
}
