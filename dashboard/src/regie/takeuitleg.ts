// Wat Take gaat doen, in één zin naast de knop: welke Partijen erbij komen, welke Zetels veranderen, welke Graphic
// komt en wat de camera doet. Twee beelden van dezelfde Zaal lijken te veel op elkaar om dat aan het beeld te zien.
import { onderdeelVan, onderdelen } from "../cijfers/onderdelen.ts";
import { verschilTekst } from "../cijfers/cijfers.ts";
import { kamerTelling } from "../coalitie/meerderheid.ts";
import type { Coalitiegraphic } from "../coalitie/coalitie.ts";
import { sjabloonNaam } from "../graphic.ts";
import type { Graphic } from "../typen/Graphic";
import type { Partij } from "../typen/Partij";
import type { Stand } from "../typen/Stand";
import type { Zetelstand } from "../typen/Zetelstand";
import { liveTekst, volgendeTekst } from "./beeldtekst.ts";
import { takeWordtFade } from "./kaart.ts";
import { ietsKlaar, leesLagen } from "./lagen.ts";
import type { Lagen } from "./lagen.ts";
import { kanBijwerken } from "./take.ts";

export interface Takeuitleg {
  kop: string;
  onder: string;
  /** De Partijen om wie het in `kop` gaat, in die volgorde. */
  partijen: { kort: string; kleur: string }[];
  klaar: boolean;
}

type Deel = Pick<Takeuitleg, "kop" | "partijen"> & { onder?: string };

/** Hoeveel Partijen er in de zin passen; de rest wordt een aantal. */
const NOEM = 3;

const opsomming = (namen: string[]): string =>
  namen.length < 2 ? (namen[0] ?? "") : `${namen.slice(0, -1).join(", ")} en ${namen.at(-1)}`;

function noem(partijen: Partij[]): string {
  const namen = partijen.map((p) => p.kort || p.naam);
  return opsomming(namen.length > NOEM ? [...namen.slice(0, NOEM - 1), `${namen.length - NOEM + 1} andere`] : namen);
}

const alsCoalitie = (g: Graphic | undefined): Coalitiegraphic | null =>
  g?.sjabloon === "Coalitie" || g?.sjabloon === "Coalitiebalk" ? g : null;
const cijfersVan = (g: Graphic): Zetelstand | undefined => ("cijfers" in g ? g.cijfers : undefined);

/** Wie er bij een coalitie komt of eruit gaat, en of dat genoeg is. */
function coalitieverschil(stand: Stand, oud: Coalitiegraphic, nieuw: Coalitiegraphic): Deel | null {
  const [van, naar] = [oud.cijfers, nieuw.cijfers];
  if (!van || !naar || onderdeelVan(van.set) !== onderdeelVan(naar.set)) return null;
  const koppelingen = naar.coalitiecontext?.koppelingen;
  const sleutel = (p: string) => koppelingen?.[p] ?? p;
  const zonder = (lijst: string[], weg: string[]) => [...new Set(lijst.map(sleutel))].filter((p) => !weg.some((w) => sleutel(w) === p));
  const partij = (s: string) => [...naar.partijen, ...stand.cijfers.partijen].find((p) => sleutel(p.sleutel) === s);
  const wie = (sleutels: string[]) => sleutels.map(partij).filter((p) => p !== undefined);
  const erbij = wie(zonder(nieuw.partijen, oud.partijen));
  const eruit = wie(zonder(oud.partijen, nieuw.partijen));
  const eerst = kamerTelling(van.set.zetels, oud.partijen, van.coalitiecontext?.koppelingen);
  const dan = kamerTelling(naar.set.zetels, nieuw.partijen, koppelingen);
  if (erbij.length + eruit.length === 0 && eerst === dan) return null;
  const nodig = Math.floor((naar.zetelaantal ?? onderdelen[onderdeelVan(naar.set)].zetels) / 2) + 1;
  const [had, heeft] = [eerst >= nodig, dan >= nodig];
  const wissel = [erbij.length > 0 && `${noem(erbij)} erbij`, eruit.length > 0 && `${noem(eruit)} eruit`].filter(Boolean).join(", ");
  return {
    kop: `${wissel || "Nieuwe cijfers"} · ${eerst === dan ? dan : `${eerst} → ${dan}`} zetels`,
    onder: heeft
      ? had ? "Houdt de meerderheid" : "Haalt de meerderheid"
      : had ? `Geen meerderheid meer, ${nodig - dan} tekort` : `${nodig - dan} tekort voor een meerderheid`,
    partijen: [...erbij, ...eruit],
  };
}

/** Dezelfde soort Graphic met andere cijfers: wie er het meest op vooruit of achteruit gaat. */
function cijferverschil(oud: Graphic, nieuw: Graphic): Deel | null {
  const [van, naar] = [cijfersVan(oud), cijfersVan(nieuw)];
  if (oud.sjabloon !== nieuw.sjabloon || !van || !naar || onderdeelVan(van.set) !== onderdeelVan(naar.set)) return null;
  const partijen = new Map([...van.partijen, ...naar.partijen].map((p) => [p.sleutel, p]));
  if ("partij" in oud && "partij" in nieuw && oud.partij !== nieuw.partij) {
    const [a, b] = [partijen.get(oud.partij ?? ""), partijen.get(nieuw.partij ?? "")];
    if (!b) return null;
    const zetels = naar.set.zetels[b.sleutel] ?? 0;
    return { kop: a ? `${b.kort} in plaats van ${a.kort}` : `${b.kort} uitgelicht`, onder: `${zetels} ${zetels === 1 ? "zetel" : "zetels"}`, partijen: [b] };
  }
  const anders = [...partijen.values()]
    .map((p) => ({ p, delta: (naar.set.zetels[p.sleutel] ?? 0) - (van.set.zetels[p.sleutel] ?? 0) }))
    .filter((v) => v.delta !== 0)
    .sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta) || b.delta - a.delta);
  const andereSet = van.set.id !== naar.set.id;
  const onder = andereSet ? `Van ${van.set.label} naar ${naar.set.label}` : undefined;
  if (anders.length === 0) return andereSet ? { kop: `Zelfde zetels, nu ${naar.set.label}`, partijen: [] } : null;
  const genoemd = anders.slice(0, anders.length > NOEM + 1 ? NOEM : NOEM + 1);
  const rest = anders.length - genoemd.length;
  return {
    kop: [...genoemd.map(({ p, delta }) => `${p.kort} ${verschilTekst(delta)}`), rest > 0 && `en ${rest} andere`].filter(Boolean).join(" · "),
    onder: onder ?? "Nieuwe cijfers",
    partijen: genoemd.map((v) => v.p),
  };
}

/** Welke soort Graphic er in de plaats van welke komt, zonder te herhalen wat er al boven staat. */
function wisselnaam(naam: string, titel: string, weg: string | undefined): string | undefined {
  if (!weg || weg === naam) return naam === titel ? undefined : naam;
  return naam === titel ? `In plaats van ${weg}` : `${naam} in plaats van ${weg}`;
}

/** Wat Bijwerken aan de Graphic op tv verandert: die houdt haar cijfers tot de Regie ze live zet. */
function bijwerkverschil(stand: Stand): Deel | null {
  const live = stand.ether?.graphic;
  const c = live && cijfersVan(live);
  const set = c && stand.cijfers.sets.find((s) => s.id === c.set.id);
  if (!live || !set) return null;
  const straks = { ...live, cijfers: { ...c, set } } as Graphic;
  const [oud, nieuw] = [alsCoalitie(live), alsCoalitie(straks)];
  return (oud && nieuw && coalitieverschil(stand, oud, nieuw)) || cijferverschil(live, straks);
}

function cameradeel(stand: Stand, { live, volgende, verandert }: Lagen): string {
  if (!verandert.includes("camera")) return live.camera.isRit || stand.camera.vrij ? "Camera loopt door" : "Camera blijft staan";
  const { plek, letter, isRit } = volgende.camera;
  if (stand.camera.overgang === "Knippen") return `Knip naar ${plek}`;
  if (stand.camera.overgang === "Overvloeien" || takeWordtFade(stand, letter)) return `Fade naar ${plek}`;
  return isRit ? `Camera begint aan ${plek}` : `Camera beweegt naar ${plek}`;
}

/** De regel naast Take. Staat er niets klaar, dan wat er nu live is. */
export function takeUitleg(stand: Stand): Takeuitleg {
  if (!ietsKlaar(stand)) {
    if (kanBijwerken(stand)) {
      const deel = bijwerkverschil(stand);
      return { kop: deel?.kop ?? "Nieuwe cijfers", onder: "Binnen, maar nog niet op tv", partijen: deel?.partijen.map(({ kort, kleur }) => ({ kort, kleur })) ?? [], klaar: false };
    }
    const live = liveTekst(stand);
    return { kop: live ? `${live.titel} staat live` : "Er staat niets live", onder: "Kies wat je hierna wilt laten zien", partijen: [], klaar: false };
  }
  const lagen = leesLagen(stand);
  const { live, volgende, verandert } = lagen;
  const nieuw = (l: (typeof verandert)[number]) => verandert.includes(l);
  const camera = cameradeel(stand, lagen);
  const titel = volgendeTekst(stand)?.titel ?? "";

  let hoofd: Deel | null = null;
  if (nieuw("graphic") && stand.klaar && volgende.graphic) {
    const [oud, komt] = [stand.ether?.graphic, stand.klaar.graphic];
    const [coalitieNu, coalitieStraks] = [alsCoalitie(oud), alsCoalitie(komt)];
    const naam = sjabloonNaam(komt, stand.sjablonen);
    hoofd =
      (coalitieNu && coalitieStraks && coalitieverschil(stand, coalitieNu, coalitieStraks)) ||
      (oud && cijferverschil(oud, komt)) ||
      (oud
        ? { kop: `Naar ${titel}`, onder: wisselnaam(naam, titel, live.graphic?.sjabloon), partijen: [] }
        : { kop: `${titel} komt in beeld`, onder: naam === titel ? undefined : naam, partijen: [] });
  }
  const ook = [
    !volgende.graphic && live.graphic && `${live.graphic.sjabloon} gaat uit beeld`,
    nieuw("ar") && (volgende.ar?.naam ?? "Zonder AR"),
    nieuw("kaartbeeld") && volgende.kaartbeeld && !volgende.kaartbeeld.vanGraphic && `Kaart: ${volgende.kaartbeeld.naam}`,
    nieuw("stoelen") && (!volgende.stoelen ? "Stoelen zonder kleur" : !volgende.stoelen.vanGraphic && `Stoelen: ${volgende.stoelen.naam}`),
  ].filter((t): t is string => !!t);
  if (!hoofd && ook.length > 0) {
    // de belangrijkste laag eerst; wat er weggaat hoort eronder
    const eerste = ook.find((t) => !t.endsWith("uit beeld")) ?? ook[0];
    hoofd = { kop: eerste, partijen: [] };
    ook.splice(ook.indexOf(eerste), 1);
  }
  if (!hoofd) return { kop: camera, onder: "Alleen de camera", partijen: [], klaar: true };
  return {
    kop: hoofd.kop,
    onder: [hoofd.onder, ...ook, camera].filter(Boolean).join(" · "),
    partijen: hoofd.partijen.map(({ kort, kleur }) => ({ kort, kleur })).slice(0, NOEM + 1),
    klaar: true,
  };
}
