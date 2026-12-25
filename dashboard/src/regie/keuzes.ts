// Wat je op Uitzending en AR kunt kiezen: eerst het onderwerp (Nederland, een Kamer of een Provincie), dan een
// beeld dat daarbij past. Elke keuze zet in één klik het hele Voorbeeld klaar, met de cijfers van nu.
import { hoogsteSet, onderdelen, provincies, setsIn, vergelijkingsset } from "../cijfers/onderdelen.ts";
import { DUIDINGEN, sjabloonNaam } from "../graphic.ts";
import { diepGelijk } from "../gelijk.ts";
import { arNaam, gelijkAr, liveAr, studiocamera } from "./ar.ts";
import { KAARTMODI, NEDERLAND, provinciesleutel } from "./kaart.ts";
import type { Klaarzetten } from "./take.ts";
import type { Arbeeld } from "../typen/Arbeeld";
import type { Duidingsoort } from "../typen/Duidingsoort";
import type { Graphic } from "../typen/Graphic";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Kaartmodus } from "../typen/Kaartmodus";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Opdracht } from "../typen/Opdracht";
import type { Partij } from "../typen/Partij";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Zetelstand } from "../typen/Zetelstand";

export type Onderwerp = "Nederland" | Onderdeel;
export type Kant = "uitzending" | "ar";

/** Wat het kleine beeld van een keuze toont. */
export type Beeld = { graphic: Graphic } | { kaartbeeld: Kaartbeeld; provincie?: Onderdeel } | { ar: Arbeeld };

export interface Keuze {
  id: string;
  naam: string;
  uitleg: string;
  onderwerp: Onderwerp;
  beeld: Beeld;
  opdracht: Klaarzetten;
  /** Volgt de Partij die bovenaan gekozen is. */
  metPartij?: boolean;
  klaar: boolean;
  live: boolean;
}

export interface Onderwerpvak {
  id: Onderwerp;
  naam: string;
  /** "geen": nog geen cijfers. Nederland heeft geen eigen cijfers. */
  stip: "uitslag" | "voorlopig" | "geen" | null;
}

export function onderwerpen(stand: Pick<Stand, "uitzendmodus" | "cijfers">): Onderwerpvak[] {
  const vak = (o: Onderdeel): Onderwerpvak => {
    const set = hoogsteSet(setsIn(stand.cijfers, o));
    return { id: o, naam: onderdelen[o].naam, stip: !set ? "geen" : set.soort === "uitslag" ? "uitslag" : "voorlopig" };
  };
  if (stand.uitzendmodus !== "ProvincialeStaten") return [vak("TweedeKamer")];
  return [{ id: "Nederland", naam: "Nederland", stip: null }, vak("EersteKamer"), ...provincies.map(vak)];
}

export const onderwerpNaam = (o: Onderwerp): string => (o === "Nederland" ? "Nederland" : onderdelen[o].naam);

/** De Partijen die je bij dit onderwerp kunt uitlichten, de grootste eerst. */
export function partijenBij(stand: Pick<Stand, "cijfers">, onderwerp: Onderwerp): Partij[] {
  const zetels = new Map<string, number>();
  for (const o of onderwerp === "Nederland" ? provincies : [onderwerp]) {
    const set = hoogsteSet(setsIn(stand.cijfers, o));
    for (const [p, n] of Object.entries(set?.zetels ?? {})) zetels.set(p, (zetels.get(p) ?? 0) + (n ?? 0));
  }
  return stand.cijfers.partijen
    .filter((p) => (zetels.get(p.sleutel) ?? 0) > 0)
    .sort((a, b) => (zetels.get(b.sleutel) ?? 0) - (zetels.get(a.sleutel) ?? 0));
}

/** Of twee Graphics dezelfde keuze zijn, los van de cijfers die de server erin zette. */
export function zelfdeKeuze(a: Graphic | undefined, b: Graphic): boolean {
  if (!a || a.sjabloon !== b.sjabloon) return false;
  const deel = (g: Graphic) => ["set", "tweede", "partij", "soort"].map((k) => (g as unknown as Record<string, unknown>)[k]);
  return diepGelijk(deel(a), deel(b));
}

const DUIDINGSOORTEN = Object.keys(DUIDINGEN) as Duidingsoort[];

function vanGraphic(stand: Stand, onderwerp: Onderwerp, graphic: Graphic, uitleg: string, extra: Partial<Keuze> = {}): Keuze {
  return {
    id: `${onderwerp}:${graphic.sjabloon === "Duiding" ? graphic.soort : graphic.sjabloon}`,
    naam: sjabloonNaam(graphic),
    uitleg,
    onderwerp,
    beeld: { graphic },
    opdracht: { soort: "KiesGraphic", graphic },
    klaar: zelfdeKeuze(stand.klaar?.graphic, graphic),
    live: zelfdeKeuze(stand.ether?.graphic, graphic),
    ...extra,
  };
}

function kaartkeuze(stand: Stand, modus: Kaartmodus, uitleg: string, partij: string | undefined): Keuze[] {
  const { naam, metPartij } = KAARTMODI.find((m) => m.id === modus)!;
  if (metPartij && !partij) return [];
  const kaartbeeld: Kaartbeeld = { modus, partij: metPartij ? partij : undefined, legenda: true, labels: true };
  const is = (kb: Kaartbeeld | undefined) => !!kb && kb.modus === modus && (!metPartij || kb.partij === partij);
  return [{
    id: `Nederland:${modus}`,
    naam: modus === "Binnen" ? "Wat is binnen" : modus === "WinstEnVerlies" ? "Winst en verlies van één partij" : modus === "Partijsterkte" ? "Sterkte van één partij" : naam,
    uitleg,
    onderwerp: "Nederland",
    beeld: { kaartbeeld },
    opdracht: { soort: "ZetKaartKlaar", standpunt: NEDERLAND, kaartbeeld },
    metPartij,
    klaar: !stand.klaar && stand.camera.klaar_standpunt === NEDERLAND && is(stand.klaar_kaartbeeld),
    live: !stand.ether && !stand.camera.vrij && stand.camera.standpunt === NEDERLAND && is(stand.ether_kaartbeeld),
  }];
}

/** De beelden voor het scherm Uitzending. */
export function graphicKeuzes(stand: Stand, onderwerp: Onderwerp, partij?: string): Keuze[] {
  if (onderwerp === "Nederland") {
    return [
      ...kaartkeuze(stand, "GrootstePartij", "Per provincie", undefined),
      ...kaartkeuze(stand, "Binnen", "Welke provincies al cijfers hebben", undefined),
      ...kaartkeuze(stand, "Partijsterkte", "Waar de partij sterk is", partij),
      ...kaartkeuze(stand, "WinstEnVerlies", "Tegenover de vorige keer", partij),
    ];
  }
  const set = hoogsteSet(setsIn(stand.cijfers, onderwerp))?.id;
  const vorige = vergelijkingsset(stand.cijfers, onderwerp)?.id;
  const kamer = onderwerp === "EersteKamer" || onderwerp === "TweedeKamer";
  const uit: Keuze[] = [];
  const erbij = (graphic: Graphic, uitleg: string, extra?: Partial<Keuze>) => uit.push(vanGraphic(stand, onderwerp, graphic, uitleg, extra));
  if (!kamer) {
    // zonder cijfers alleen de provincie zelf
    const op = provinciesleutel(onderwerp);
    const graphic: Graphic | undefined = set ? { sjabloon: "UitslagPerPartij", set } : undefined;
    uit.push({
      id: `${onderwerp}:Provincie`,
      naam: graphic ? "Provincie in staven" : "Provincie op de kaart",
      uitleg: graphic ? "Uitslag met het verschil" : "Nog geen cijfers",
      onderwerp,
      beeld: graphic ? { graphic } : { kaartbeeld: { modus: "GrootstePartij", legenda: false, labels: false }, provincie: onderwerp },
      opdracht: { soort: "ZetProvincieKlaar", provincie: onderwerp },
      klaar: graphic ? zelfdeKeuze(stand.klaar?.graphic, graphic) : !stand.klaar && stand.camera.klaar_standpunt === op,
      live: graphic ? zelfdeKeuze(stand.ether?.graphic, graphic) : !stand.ether && stand.camera.standpunt === op,
    });
  }
  if (set) {
    if (kamer) erbij({ sjabloon: "Zetelverdeling", set, namen: true, zetels: true, indeling: "Uitslagindeling" }, "Elke partij om de beurt in de zaal");
    erbij({ sjabloon: "Zetelbalk", set }, "Balk onderin");
    if (kamer) erbij({ sjabloon: "UitslagPerPartij", set }, "Kolommen, met de vorige keer");
    if (vorige && vorige !== set) {
      erbij({ sjabloon: "WinstEnVerlies", set }, "Tegenover de vorige keer");
      erbij({ sjabloon: "TweeSets", set: vorige, tweede: set }, "De vorige keer erboven");
    }
    if (partij) erbij({ sjabloon: "PartijUitgelicht", set, partij }, "Met de vorige verkiezingen", { metPartij: true });
    const kabinet = stand.kabinet ?? [];
    if (kamer && kabinet.length > 0) {
      if (onderwerp === "EersteKamer") erbij({ sjabloon: "Kabinetsstand", set }, "Eerste en Tweede Kamer");
      erbij({ sjabloon: "Coalitie", set, partijen: kabinet }, "Op weg naar de meerderheid", onderwerp === "EersteKamer" ? { naam: "Meerderheid in de Zaal" } : {});
      erbij({ sjabloon: "Coalitiebalk", set, partijen: kabinet }, "Op weg naar de meerderheid", onderwerp === "EersteKamer" ? { naam: "Meerderheidsbalk" } : {});
    }
  }
  if (onderwerp === "EersteKamer") {
    const prognose = stand.cijfers.sets.some((s) => s.soort === "doorrekening" && s.doorrekening?.laatste_restzetel);
    for (const soort of DUIDINGSOORTEN) {
      if (soort === "LaatsteZetel" && !prognose) continue;
      if (soort === "KabinetPlusEen" && (!set || !stand.kabinet?.length)) continue;
      erbij({ sjabloon: "Duiding", soort }, DUIDINGEN[soort].uitleg);
    }
  }
  return uit;
}

/** De beelden voor het scherm AR. */
export function arKeuzes(stand: Stand, onderwerp: Onderwerp, partij?: string): Keuze[] {
  const camera = studiocamera(stand);
  const live = liveAr(stand);
  const keuze = (ar: Arbeeld, naam: string, uitleg: string, metPartij = false): Keuze => ({
    id: `ar:${onderwerp}:${ar.soort}`,
    naam,
    uitleg,
    onderwerp,
    beeld: { ar },
    opdracht: { soort: "ZetArKlaar", ar, standpunt: camera },
    metPartij,
    klaar: !!stand.klaar_ar && gelijkAr(stand.klaar_ar, ar),
    live: !!live && gelijkAr(live, ar),
  });
  if (onderwerp === "Nederland") {
    return [
      keuze({ soort: "Nederland" }, "Grootste partij", "Per provincie"),
      keuze({ soort: "Binnen" }, "Wat is binnen", "Welke provincies al cijfers hebben"),
      ...(partij
        ? [
            keuze({ soort: "Partijsterkte", partij }, "Sterkte van één partij", "Waar de partij sterk is", true),
            keuze({ soort: "Partijverschil", partij }, "Winst en verlies van één partij", "Tegenover de vorige keer", true),
          ]
        : []),
      keuze({ soort: "Leeg" }, "Studio zonder AR", "Het paneel zakt weg"),
    ];
  }
  if (onderwerp === "EersteKamer") {
    if (!hoogsteSet(setsIn(stand.cijfers, "EersteKamer"))) return [];
    return [
      keuze({ soort: "EersteKamerZaal" }, "Eerste Kamer in het klein", "75 stoelen op de tafel"),
      keuze({ soort: "EersteKamerStaven" }, "Eerste Kamer in staven", "De grootste partijen"),
      ...(stand.kabinet?.length ? [keuze({ soort: "Kabinet" }, "Kabinet en meerderheid", "Op weg naar 38")] : []),
    ];
  }
  if (onderwerp === "TweedeKamer") return [];
  const vorige = hoogsteSet(setsIn(stand.cijfers, onderwerp)) && vergelijkingsset(stand.cijfers, onderwerp);
  return [
    keuze({ soort: "Provincie", provincie: onderwerp }, "Uitslag", "De grootste partijen"),
    ...(vorige ? [keuze({ soort: "ProvincieVerschil", provincie: onderwerp }, "Winst en verlies", "Tegenover de vorige keer")] : []),
  ];
}

export const keuzesVoor = (kant: Kant, stand: Stand, onderwerp: Onderwerp, partij?: string): Keuze[] =>
  kant === "ar" ? arKeuzes(stand, onderwerp, partij) : graphicKeuzes(stand, onderwerp, partij);

/** Hoe je een keuze als favoriet bewaart. Een Graphic krijgt bij elke klik de nieuwste cijfers. */
export function alsFavoriet(k: Keuze, stand: Stand): Extract<Opdracht, { soort: "BewaarPresetUitgebreid" }> {
  const partij = k.metPartij && (("ar" in k.beeld && "partij" in k.beeld.ar && k.beeld.ar.partij)
    || ("kaartbeeld" in k.beeld && k.beeld.kaartbeeld.partij) || ("graphic" in k.beeld && "partij" in k.beeld.graphic && k.beeld.graphic.partij));
  const kort = partij && (stand.cijfers.partijen.find((p) => p.sleutel === partij)?.kort || partij);
  const naam = "ar" in k.beeld
    ? arNaam(k.beeld.ar, stand.cijfers.partijen)
    : [onderwerpNaam(k.onderwerp), k.naam, kort].filter(Boolean).join(" · ");
  const basis = { soort: "BewaarPresetUitgebreid", naam } as const;
  if ("ar" in k.beeld) return { ...basis, ar: k.beeld.ar, standpunt: studiocamera(stand) };
  if ("graphic" in k.beeld) return { ...basis, graphic: k.beeld.graphic, nieuwste_cijfers: true };
  return { ...basis, kaartbeeld: k.beeld.kaartbeeld, standpunt: k.beeld.provincie ? provinciesleutel(k.beeld.provincie) : NEDERLAND };
}

/** De favoriet die dit al bewaart, als die er is. */
export function favorietVan(k: Keuze, stand: Stand): Preset | undefined {
  const nieuw = alsFavoriet(k, stand);
  return stand.presets.find((p) => {
    if (nieuw.ar) return gelijkAr(p.ar, nieuw.ar);
    if (nieuw.graphic) return !!p.nieuwste_cijfers && !p.zonder_graphic && zelfdeOnderwerp(p.graphic, nieuw.graphic, stand);
    return !p.ar && !!p.zonder_graphic && p.standpunt === nieuw.standpunt && diepGelijk(p.kaartbeeld, nieuw.kaartbeeld);
  });
}

/** Een favoriet houdt de set van het bewaren; bij een nieuwere set telt het onderdeel. */
function zelfdeOnderwerp(a: Graphic, b: Graphic, stand: Pick<Stand, "cijfers">): boolean {
  const onderdeel = (g: Graphic) => {
    const id = "tweede" in g ? g.tweede : "set" in g ? g.set : undefined;
    return stand.cijfers.sets.find((s) => s.id === id)?.onderdeel;
  };
  const rest = (g: Graphic) => ({ sjabloon: g.sjabloon, partij: "partij" in g ? g.partij : undefined, soort: "soort" in g ? g.soort : undefined });
  return diepGelijk(rest(a), rest(b)) && onderdeel(a) === onderdeel(b);
}

/** Alles waar de zoektekst in voorkomt, over alle onderwerpen. Elk woord moet passen. */
export function zoekKeuzes(kant: Kant, stand: Stand, tekst: string): Keuze[] {
  const woorden = tekst.toLowerCase().split(/\s+/).filter(Boolean);
  if (woorden.length === 0) return [];
  return onderwerpen(stand).flatMap((o) => {
    const partij = partijenBij(stand, o.id).find((p) => woorden.some((w) => p.kort.toLowerCase().startsWith(w) || p.sleutel === w)) ?? partijenBij(stand, o.id)[0];
    return keuzesVoor(kant, stand, o.id, partij?.sleutel).filter((k) => {
      const bron = `${o.naam} ${k.naam} ${k.uitleg} ${k.metPartij ? `${partij?.kort} ${partij?.naam}` : ""}`.toLowerCase();
      return woorden.every((w) => bron.includes(w));
    });
  });
}

/** De cijfers voor het kleine beeld van een Graphic die de server nog niet invulde. */
export function metCijfers(stand: Stand, g: Graphic): Graphic {
  if ("cijfers" in g && g.cijfers) return g;
  const id = "tweede" in g ? g.tweede : "set" in g ? g.set : undefined;
  const set = stand.cijfers.sets.find((s) => s.id === id);
  if (!set) return g;
  const onderdeel = set.onderdeel ?? "TweedeKamer";
  const vorige = "tweede" in g ? stand.cijfers.sets.find((s) => s.id === g.set)
    : g.sjabloon === "WinstEnVerlies" || g.sjabloon === "UitslagPerPartij" || g.sjabloon === "Kabinetsstand" ? vergelijkingsset(stand.cijfers, onderdeel) : undefined;
  const cijfers: Zetelstand = {
    set,
    vorige,
    partijen: stand.cijfers.partijen
      .filter((p) => (set.zetels[p.sleutel] ?? 0) > 0 || (vorige?.zetels[p.sleutel] ?? 0) > 0)
      .sort((a, b) => (set.zetels[b.sleutel] ?? 0) - (set.zetels[a.sleutel] ?? 0)),
    zetelaantal: onderdelen[onderdeel].zetels,
    coalitiecontext: stand.coalitiecontext,
    kabinet: stand.kabinet,
  };
  return { ...g, cijfers } as Graphic;
}
