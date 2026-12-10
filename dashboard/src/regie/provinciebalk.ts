// De vaste 1-klik provinciebalk in Regie (Uitzendmodus Provinciale Staten): NL en de twaalf
// Provincies met een statusstip, en de filterpillen per onderdeel op de Presets. Eén klik zet de
// betrouwbaarste set van een Provincie als Zetelbalk op haar Kaart-Standpunt klaar in Preview;
// zonder cijfers van 2027 alleen een neutrale zoom.
import { hoogsteSet, onderdelen, provincies, setsIn, bronsoorten } from "../cijfers/onderdelen.ts";
import type { Cijfers } from "../typen/Cijfers";
import type { Graphic } from "../typen/Graphic";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import { NEDERLAND, provinciesleutel } from "./kaart.ts";

/** De korte codes van de Provincies op de balk en de Kaart. */
export const PROVINCIECODE: Record<string, string> = {
  PV20: "GR", PV21: "FR", PV22: "DR", PV23: "OV", PV24: "FL", PV25: "GE",
  PV26: "UT", PV27: "NH", PV28: "ZH", PV29: "ZE", PV30: "NB", PV31: "LI",
};

export interface Balkvak {
  /** `null`: heel Nederland. */
  onderdeel: Onderdeel | null;
  code: string;
  naam: string;
}

/** NL en de twaalf Provincies van GR tot en met LI, in de volgorde van de CBS-codes. */
export const PROVINCIEBALK: readonly Balkvak[] = [
  { onderdeel: null, code: "NL", naam: "Heel Nederland" },
  ...provincies.map((o) => ({ onderdeel: o, code: PROVINCIECODE[o], naam: onderdelen[o].naam })),
];

/** Wat één klik klaarzet: een Graphic met haar Standpunt, of alleen het Standpunt. */
export interface Klik {
  graphic?: Graphic;
  standpunt: string;
}

/** De klik op een vak: de betrouwbaarste actuele set (`hoogsteSet`) als Zetelbalk op het
 * Kaart-Standpunt van de Provincie; zonder actuele set, en bij NL, een neutrale zoom. */
export function provincieKlik(stand: Pick<Stand, "cijfers">, onderdeel: Onderdeel | null): Klik {
  if (!onderdeel) return { standpunt: NEDERLAND };
  const set = hoogsteSet(setsIn(stand.cijfers, onderdeel));
  const standpunt = provinciesleutel(onderdeel);
  return set ? { graphic: { sjabloon: "Zetelbalk", set: set.id }, standpunt } : { standpunt };
}

export interface Provinciestatus {
  /** De soort van de betrouwbaarste set: een uitslag, iets voorlopigs of nog niets. NL: `null`. */
  stip: "uitslag" | "voorlopig" | "geen" | null;
  /** De naam van die soort, zoals "Prognose". */
  soort: string | null;
  /** De camera van Preview of Live staat (straks) op dit Kaart-Standpunt. */
  klaar: boolean;
  live: boolean;
}

/** Het Kaart-Standpunt dat in Preview klaarstaat: los, of dat van de klaargezette Graphic. */
function klaarStandpunt(stand: Pick<Stand, "camera" | "klaar" | "cijfers">): string | null {
  if (stand.camera.klaar_standpunt) return stand.camera.klaar_standpunt;
  const k = stand.klaar;
  if (!k) return null;
  if (k.standpunt) return k.standpunt;
  const o = provincieVanGraphic(k.graphic, stand.cijfers);
  return o ? provinciesleutel(o) : null;
}

export function provincieStatus(
  stand: Pick<Stand, "cijfers" | "camera" | "klaar">,
  onderdeel: Onderdeel | null,
): Provinciestatus {
  const sleutel = onderdeel ? provinciesleutel(onderdeel) : NEDERLAND;
  const set = onderdeel ? hoogsteSet(setsIn(stand.cijfers, onderdeel)) : undefined;
  return {
    stip: !onderdeel ? null : !set ? "geen" : set.soort === "uitslag" ? "uitslag" : "voorlopig",
    soort: set ? bronsoorten[set.soort].naam : null,
    klaar: klaarStandpunt(stand) === sleutel,
    live: stand.camera.standpunt === sleutel,
  };
}

/** Het onderdeel van de set van een Graphic: uit haar cijfers, of voordat de server die invult
 * uit de cijfers van de Stand. Zonder set: `null`. */
export function onderdeelVanGraphic(g: Graphic, cijfers: Pick<Cijfers, "sets">): Onderdeel | null {
  if ("cijfers" in g && g.cijfers?.set) return g.cijfers.set.onderdeel ?? "TweedeKamer";
  const id = "set" in g ? g.set : undefined;
  if (!id) return null;
  const set = cijfers.sets.find((s) => s.id === id);
  return set ? (set.onderdeel ?? "TweedeKamer") : null;
}

/** De Provincie van een uitslag-Sjabloon met een set van een Provincie: die Graphic staat over de
 * Kaart (gelijk aan `Graphic::provincie`). De Zetelverdeling en de Coalitiebouwer horen bij de Zaal. */
export function provincieVanGraphic(g: Graphic, cijfers: Pick<Cijfers, "sets">): Onderdeel | null {
  switch (g.sjabloon) {
    case "Zetelbalk":
    case "TweeSets":
    case "UitslagPerPartij":
    case "WinstEnVerlies":
    case "PartijUitgelicht":
    case "Eigen": {
      const o = onderdeelVanGraphic(g, cijfers);
      return o && o.startsWith("PV") ? o : null;
    }
    default:
      return null;
  }
}

/** Het onderdeel van een Preset: dat van de set van haar Graphic, anders de Provincie van haar
 * Kaart-Standpunt. Een Titelkaart of heel Nederland: `null` (Overig). */
export function onderdeelVanPreset(p: Preset, stand: Pick<Stand, "cijfers" | "standpunten">): Onderdeel | null {
  if (!p.zonder_graphic) {
    const o = onderdeelVanGraphic(p.graphic, stand.cijfers);
    if (o) return o;
  }
  return stand.standpunten.find((s) => s.letter === p.standpunt)?.provincie ?? null;
}

/** Filter van de Presets: een onderdeel, `"overig"` (zonder onderdeel) of `null` (alle). */
export type Onderdeelfilter = Onderdeel | "overig" | null;

export interface Onderdeelpil {
  filter: Exclude<Onderdeelfilter, null>;
  label: string;
  titel: string;
}

/** De filterpillen per onderdeel: alleen de onderdelen met Presets, in vaste volgorde, met
 * Overig achteraan. */
export function onderdeelPillen(presets: readonly Preset[], stand: Pick<Stand, "cijfers" | "standpunten">): Onderdeelpil[] {
  const aanwezig = new Set(presets.map((p) => onderdeelVanPreset(p, stand)));
  const pillen: Onderdeelpil[] = (Object.keys(onderdelen) as Onderdeel[])
    .filter((o) => aanwezig.has(o))
    .map((o) => ({
      filter: o,
      label: PROVINCIECODE[o] ?? onderdelen[o].naam,
      titel: onderdelen[o].naam,
    }));
  if (aanwezig.has(null)) pillen.push({ filter: "overig", label: "Overig", titel: "Presets zonder onderdeel" });
  return pillen;
}

export function filterOpOnderdeel<P extends Preset>(
  presets: readonly P[],
  stand: Pick<Stand, "cijfers" | "standpunten">,
  filter: Onderdeelfilter,
): P[] {
  if (filter === null) return [...presets];
  return presets.filter((p) => (onderdeelVanPreset(p, stand) ?? "overig") === filter);
}

/** De onderdelen die de Inspector bij een Sjabloon aanbiedt (PS). De Zetelverdeling en de
 *  Kabinetsstand kleuren de Zaal; Provinciale Staten hebben geen eigen Zaal. */
export function onderdelenVoorSjabloon(sjabloon: string): Onderdeel[] {
  if (sjabloon === "Zetelverdeling" || sjabloon === "Kabinetsstand") return ["EersteKamer"];
  return ["EersteKamer", ...provincies];
}
