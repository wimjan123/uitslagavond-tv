// Eén Sjabloon bewerken: het concept, het gekozen Blok, ongedaan maken en slepen met magnetische
// lijnen. Elke functie geeft een nieuwe Editor terug. De lijst Blokken verandert alleen hier.
import type { Blok } from "../typen/Blok";
import type { Bloksoort } from "../typen/Bloksoort";
import type { Plek } from "../typen/Plek";
import type { Sjabloon } from "../typen/Sjabloon";
import { nieuwBlok } from "./sjablonen.ts";

/** Het beeld waarin een Plek ligt, in pixels. */
export const BEELD = { breedte: 1920, hoogte: 1080 } as const;
/** Zo dichtbij (in pixels van het beeld) klikt een gesleept Blok vast. */
const SNAP = 18;
const MAX_STAPPEN = 30;

/** Een Blok verslepen, of aan een hoek groter en kleiner maken. */
export type Greep = "plaats" | "nw" | "ne" | "sw" | "se";
export type Anker = "linksonder" | "onderin" | "rechts" | "midden";
/** De lijnen waar een gesleept Blok nu aan vastklikt. */
export interface Snaplijnen { x: number | null; y: number | null }

export interface Editor {
  readonly concept: Sjabloon;
  /** De plaats van het gekozen Blok in het concept. */
  readonly gekozen: number;
  readonly eerder: readonly Sjabloon[];
  readonly later: readonly Sjabloon[];
  readonly sleep: { readonly begin: Sjabloon; readonly blok: number; readonly greep: Greep; readonly lijnen: Snaplijnen } | null;
}

/** Begint met dit Sjabloon, zonder geschiedenis. */
export function openSjabloon(concept: Sjabloon): Editor {
  return { concept, gekozen: 0, eerder: [], later: [], sleep: null };
}

/** Legt een wijziging vast als één stap om ongedaan te maken. Een sleep die nog liep, is een eigen stap. */
function stap(e: Editor, wijzig: (s: Sjabloon) => Sjabloon): Editor {
  const los = laatBlokLos(e);
  const concept = wijzig(los.concept);
  if (concept === los.concept) return los;
  return { ...los, concept, eerder: [...los.eerder, los.concept].slice(-MAX_STAPPEN), later: [] };
}

export function ongedaan(e: Editor): Editor {
  const los = laatBlokLos(e);
  const vorige = los.eerder.at(-1);
  if (!vorige) return los;
  return { ...los, concept: vorige, eerder: los.eerder.slice(0, -1), later: [los.concept, ...los.later] };
}

export function herhaal(e: Editor): Editor {
  const los = laatBlokLos(e);
  const [volgende, ...later] = los.later;
  if (!volgende) return los;
  return { ...los, concept: volgende, eerder: [...los.eerder, los.concept], later };
}

export function kiesBlok(e: Editor, blok: number): Editor {
  return { ...e, gekozen: blok };
}

/** Zet een nieuw Blok vooraan in beeld en kiest het. */
export function voegBlokToe(e: Editor, soort: Bloksoort["blok"]): Editor {
  const nieuw = stap(e, (s) => ({ ...s, blokken: [...s.blokken, nieuwBlok(soort)] }));
  return kiesBlok(nieuw, nieuw.concept.blokken.length - 1);
}

/** De verwijzingen van een Vlak naar andere Blokken (om de tekst, bij een tekst) omgezet met `nieuw`;
 * `null` uit `nieuw`: de verwijzing valt weg. */
function verwijs(s: Sjabloon, nieuw: (i: number) => number | null): Sjabloon {
  const blokken = s.blokken.map((b) => {
    if (b.soort.blok !== "Vlak") return b;
    const soort = { ...b.soort };
    if (soort.om_tekst) {
      const blokken = soort.om_tekst.blokken.map(nieuw).filter((i): i is number => i !== null);
      soort.om_tekst = blokken.length ? { ...soort.om_tekst, blokken } : undefined;
    }
    if (soort.bij_tekst != null) soort.bij_tekst = nieuw(soort.bij_tekst) ?? undefined;
    return { ...b, soort };
  });
  return { ...s, blokken };
}

/** Haalt een Blok weg. Verwijzingen naar andere Blokken schuiven mee; die naar dit Blok vallen weg. */
export function wisBlok(e: Editor, blok: number): Editor {
  if (!e.concept.blokken[blok]) return e;
  const zonder = stap(e, (s) =>
    verwijs({ ...s, blokken: s.blokken.filter((_, i) => i !== blok) }, (i) => (i === blok ? null : i > blok ? i - 1 : i)));
  return kiesBlok(zonder, Math.max(0, blok - 1));
}

/** Legt een Blok op plaats `naar` (0 ligt achteraan) en kiest het. Verwijzingen schuiven mee. */
export function verplaatsBlok(e: Editor, van: number, naar: number): Editor {
  if (!e.concept.blokken[van] || !e.concept.blokken[naar] || van === naar) return e;
  const verplaatst = stap(e, (s) => {
    const blokken = [...s.blokken];
    const [blok] = blokken.splice(van, 1);
    blokken.splice(naar, 0, blok);
    return verwijs({ ...s, blokken }, (i) => {
      if (i === van) return naar;
      if (van < i && i <= naar) return i - 1;
      if (naar <= i && i < van) return i + 1;
      return i;
    });
  });
  return kiesBlok(verplaatst, naar);
}

/** Verandert velden van het Sjabloon zelf. De Blokken blijven zoals ze zijn. */
export function pasSjabloonAan(e: Editor, velden: (s: Sjabloon) => Partial<Omit<Sjabloon, "blokken">>): Editor {
  return stap(e, (s) => ({ ...s, ...velden(s), blokken: s.blokken }));
}

function metBlok(s: Sjabloon, blok: number, nieuw: Blok): Sjabloon {
  return { ...s, blokken: s.blokken.map((b, i) => (i === blok ? nieuw : b)) };
}

/** Verandert het gekozen Blok; `wijzig` krijgt een kopie en mag die aanpassen. */
export function pasBlokAan(e: Editor, wijzig: (b: Blok) => void): Editor {
  return stap(e, (s) => {
    if (!s.blokken[e.gekozen]) return s;
    const blok = structuredClone(s.blokken[e.gekozen]);
    wijzig(blok);
    return metBlok(s, e.gekozen, blok);
  });
}

/** Zet het gekozen Blok op een vaste plek binnen title safe. */
export function zetAnker(e: Editor, anker: Anker): Editor {
  return pasBlokAan(e, (b) => {
    const { breedte, hoogte } = b.plek;
    const onder = Math.max(54, 1026 - hoogte);
    const plekken: Record<Anker, Plek> = {
      linksonder: { x: 96, y: onder, breedte: Math.min(breedte, 1100), hoogte },
      onderin: { x: 96, y: onder, breedte: 1728, hoogte },
      rechts: { x: 1260, y: 96, breedte: 564, hoogte: 888 },
      midden: { x: Math.round((BEELD.breedte - breedte) / 2), y: Math.round((BEELD.hoogte - hoogte) / 2), breedte, hoogte },
    };
    b.plek = plekken[anker];
  });
}

/** Pakt een Blok vast en kiest het. */
export function pakBlok(e: Editor, blok: number, greep: Greep): Editor {
  const los = laatBlokLos(e);
  if (!los.concept.blokken[blok]) return los;
  return { ...los, gekozen: blok, sleep: { begin: los.concept, blok, greep, lijnen: { x: null, y: null } } };
}

/** Sleept het vastgepakte Blok; `dx` en `dy` zijn beeldpixels vanaf het punt waar het gepakt is. */
export function sleepBlok(e: Editor, dx: number, dy: number): Editor {
  if (!e.sleep) return e;
  const { begin, blok, greep } = e.sleep;
  const { plek, lijnen } = greep === "plaats" ? verschuif(begin, blok, dx, dy) : { plek: rek(begin.blokken[blok].plek, greep, dx, dy), lijnen: { x: null, y: null } };
  return { ...e, concept: metBlok(begin, blok, { ...begin.blokken[blok], plek }), sleep: { ...e.sleep, lijnen } };
}

/** Laat het Blok los. De hele sleep is één stap om ongedaan te maken. */
export function laatBlokLos(e: Editor): Editor {
  if (!e.sleep) return e;
  const { begin } = e.sleep;
  if (e.concept === begin) return { ...e, sleep: null };
  return { ...e, sleep: null, eerder: [...e.eerder, begin].slice(-MAX_STAPPEN), later: [] };
}

/** Verschoven Plek, vastgeklikt aan title safe, het midden of de rand van een ander Blok. */
function verschuif(s: Sjabloon, blok: number, dx: number, dy: number): { plek: Plek; lijnen: Snaplijnen } {
  const { plek } = s.blokken[blok];
  const anderen = s.blokken.filter((_, i) => i !== blok).map((b) => b.plek);
  const klik = (waarde: number, lijnen: number[]) => lijnen.find((l) => Math.abs(waarde - l) <= SNAP) ?? null;
  const x = klik(plek.x + dx, [96, 960, 1824, ...anderen.flatMap((p) => [p.x, p.x + p.breedte])]);
  const y = klik(plek.y + dy, [54, 540, 1026, ...anderen.flatMap((p) => [p.y, p.y + p.hoogte])]);
  return {
    plek: {
      ...plek,
      x: Math.max(0, Math.min(BEELD.breedte - plek.breedte, x ?? Math.round(plek.x + dx))),
      y: Math.max(0, Math.min(BEELD.hoogte - plek.hoogte, y ?? Math.round(plek.y + dy))),
    },
    lijnen: { x, y },
  };
}

/** Een Plek die aan één hoek groter of kleiner wordt; de hoek ertegenover blijft liggen. */
function rek(begin: Plek, greep: Exclude<Greep, "plaats">, dx: number, dy: number): Plek {
  const plek = { ...begin };
  if (greep.includes("e")) plek.breedte = Math.max(20, Math.min(BEELD.breedte - begin.x, Math.round(begin.breedte + dx)));
  if (greep.includes("s")) plek.hoogte = Math.max(10, Math.min(BEELD.hoogte - begin.y, Math.round(begin.hoogte + dy)));
  if (greep.includes("w")) {
    plek.x = Math.max(0, Math.min(begin.x + begin.breedte - 20, Math.round(begin.x + dx)));
    plek.breedte = begin.breedte + begin.x - plek.x;
  }
  if (greep.includes("n")) {
    plek.y = Math.max(0, Math.min(begin.y + begin.hoogte - 10, Math.round(begin.y + dy)));
    plek.hoogte = begin.hoogte + begin.y - plek.y;
  }
  return plek;
}
