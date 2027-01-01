// Wat je op Uitzending en AR kunt kiezen: eerst het onderwerp (Nederland, een Kamer of een Provincie), dan een
// beeld dat daarbij past. Elke keuze zet in één klik het hele Voorbeeld klaar, met de cijfers van nu.
import { hoogsteSet, onderdelen, provincies, setsIn, vergelijkingenVoorPartij, vergelijkingsset } from "../cijfers/onderdelen.ts";
import { DUIDINGEN, sjabloonNaam } from "../graphic.ts";
import { diepGelijk } from "../gelijk.ts";
import { arNaam, feedVan, gelijkAr, liveAr, studiocamera } from "./ar.ts";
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
export type Tab = "Favorieten" | "Nederland" | "Provincies" | "Eerste Kamer" | "Tweede Kamer" | "Duiding" | "Camera";

export function keuzetabs(kant: Kant, modus: Stand["uitzendmodus"]): Tab[] {
  const tabs: Tab[] = ["Favorieten"];
  if (modus === "ProvincialeStaten") tabs.push("Nederland", "Provincies", "Eerste Kamer");
  else tabs.push("Tweede Kamer");
  if (kant === "uitzending") tabs.push("Duiding");
  return [...tabs, "Camera"];
}

/** Wat het kleine beeld van een keuze toont. */
export type Beeld = { graphic: Graphic } | { kaartbeeld: Kaartbeeld; provincie?: Onderdeel } | { ar: Arbeeld };

export interface Keuze {
  id: string;
  naam: string;
  uitleg: string;
  onderwerp: Onderwerp;
  beeld: Beeld;
  opdracht: Klaarzetten;
  /** Volgt de Partij die bij het beeld of de kaart gekozen is. */
  metPartij?: boolean;
  /** Andere weergaven van dezelfde vraag, met elk hun eigen miniatuur en opdracht. */
  vorm?: string;
  varianten?: Keuze[];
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

/** De inhoud van een keuze, zonder de ingevulde cijfers of de actuele set. */
function zelfdeInhoud(a: Graphic, b: Graphic): boolean {
  if (a.sjabloon !== b.sjabloon) return false;
  if (a.sjabloon === "Analyse" && b.sjabloon === "Analyse") return diepGelijk(a.keuze, b.keuze);
  if (a.sjabloon === "Coalitie" && b.sjabloon === "Coalitie") {
    return !!a.zonder_tk_context === !!b.zonder_tk_context && diepGelijk(a.partijen, b.partijen);
  }
  if ("partij" in a && "partij" in b) return a.partij === b.partij;
  if ("soort" in a && "soort" in b) return a.soort === b.soort;
  return true;
}

/** Of twee Graphics dezelfde keuze zijn, los van de cijfers die de server erin zette. */
export function zelfdeKeuze(a: Graphic | undefined, b: Graphic): boolean {
  if (!a || !zelfdeInhoud(a, b)) return false;
  if ("tweede" in a && "tweede" in b && a.tweede !== b.tweede) return false;
  return !("set" in a && "set" in b) || a.set === b.set;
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
    naam: modus === "Binnen" ? "Voortgang telling" : modus === "Partijsterkte" ? "Partijsterkte" : naam,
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
    const [voortgang] = kaartkeuze(stand, "Binnen", "Welke provincies zijn binnen?", undefined);
    voortgang.vorm = "Kaart";
    voortgang.varianten = [
      vanGraphic(stand, onderwerp, { sjabloon: "Analyse", keuze: { beeld: "Open" } }, "Nog geen zetelverdeling", {
        naam: voortgang.naam, vorm: "Nog open",
      }),
    ];
    return [
      ...kaartkeuze(stand, "GrootstePartij", "Per provincie", undefined),
      voortgang,
      ...kaartkeuze(stand, "Partijsterkte", "Zetels per provincie", partij),
      ...kaartkeuze(stand, "WinstEnVerlies", "Tegenover de vorige keer", partij),
    ];
  }
  const set = hoogsteSet(setsIn(stand.cijfers, onderwerp))?.id;
  const vorige = vergelijkingsset(stand.cijfers, onderwerp)?.id;
  const kamer = onderwerp === "EersteKamer" || onderwerp === "TweedeKamer";
  const uit: Keuze[] = [];
  const kies = (g: Graphic, uitleg: string, extra?: Partial<Keuze>) => vanGraphic(stand, onderwerp, g, uitleg, extra);
  if (!kamer) {
    // zonder cijfers alleen de provincie zelf
    const op = provinciesleutel(onderwerp);
    const graphic: Graphic | undefined = set ? { sjabloon: "UitslagPerPartij", set } : undefined;
    uit.push({
      id: `${onderwerp}:Provincie`,
      naam: graphic ? "Provincie in staven" : "Provincie op de kaart",
      uitleg: graphic ? "Zetels per partij" : "Nog geen cijfers",
      onderwerp,
      beeld: graphic ? { graphic } : { kaartbeeld: { modus: "GrootstePartij", legenda: false, labels: false }, provincie: onderwerp },
      opdracht: { soort: "ZetProvincieKlaar", provincie: onderwerp },
      klaar: graphic ? zelfdeKeuze(stand.klaar?.graphic, graphic) : !stand.klaar && stand.camera.klaar_standpunt === op,
      live: graphic ? zelfdeKeuze(stand.ether?.graphic, graphic) : !stand.ether && stand.camera.standpunt === op,
    });
  }
  if (!set) return uit;
  if (kamer) {
    const naam = "Zetelverdeling";
    uit.push(kies({ sjabloon: "Zetelverdeling", set, namen: true, zetels: true, indeling: "Uitslagindeling" }, "Partij voor partij in de zaal", {
      naam, vorm: "Zaal", varianten: [
        kies({ sjabloon: "Zetelbalk", set }, "Zetelbalk onderin", { naam, vorm: "Balk" }),
        kies({ sjabloon: "UitslagPerPartij", set }, "Zetels per partij", { naam, vorm: "Staven" }),
      ],
    }));
  }
  if (vorige && vorige !== set) {
    uit.push(kies({ sjabloon: "WinstEnVerlies", set }, "Tegenover de vorige keer"));
  }
  if (partij) {
    const vergelijkingen = vergelijkingenVoorPartij(setsIn(stand.cijfers, onderwerp), set)
      .map((s) => kies({ sjabloon: "Analyse", keuze: { beeld: "Vergelijk", set, partij, tegen: s.id } }, s.label, {
        id: `${onderwerp}:Vergelijk:${s.id}`, naam: "Partij uitgelicht", vorm: `Vergelijk met ${s.historisch ? s.jaar : s.label}`, metPartij: true,
      }));
    uit.push(kies({ sjabloon: "PartijUitgelicht", set, partij }, "Zetels van één partij", {
      metPartij: true, vorm: "Overzicht", varianten: vergelijkingen,
    }));
  }
  if (kamer && stand.kabinet?.length) {
    const naam = "Meerderheid";
    const ek = onderwerp === "EersteKamer";
    const varianten = ek ? [kies({ sjabloon: "Kabinetsstand", set }, "Kabinetsstand", { naam, vorm: "Beide Kamers" })] : [];
    uit.push(kies({ sjabloon: "Coalitie", set, partijen: stand.kabinet, zonder_tk_context: ek }, "Partijen in het kabinet", {
      naam, vorm: "Zaal", varianten,
    }));
  }
  return uit;
}

export function duidingKeuzes(stand: Stand): Keuze[] {
  if (stand.uitzendmodus !== "ProvincialeStaten") return [];
  const sets = setsIn(stand.cijfers, "EersteKamer");
  const prognose = sets.some((s) => s.soort === "doorrekening" && s.doorrekening?.laatste_restzetel);
  return DUIDINGSOORTEN
    .filter((soort) => soort !== "LaatsteZetel" || prognose)
    .filter((soort) => soort !== "KabinetPlusEen" || (hoogsteSet(sets) && stand.kabinet?.length))
    .map((soort) => vanGraphic(stand, "EersteKamer", { sjabloon: "Duiding", soort }, DUIDINGEN[soort].uitleg));
}

function arKeuze(stand: Stand, onderwerp: Onderwerp, ar: Arbeeld, naam: string, uitleg: string, metPartij = false): Keuze {
  const live = liveAr(stand);
  return {
    id: `ar:${onderwerp}:${ar.soort}`,
    naam, uitleg, onderwerp, beeld: { ar },
    opdracht: { soort: "ZetArKlaar", ar, standpunt: studiocamera(stand) },
    metPartij,
    klaar: !!stand.klaar_ar && gelijkAr(stand.klaar_ar, ar),
    live: !!live && gelijkAr(live, ar),
  };
}

export const studioZonderAr = (stand: Stand) =>
  arKeuze(stand, "Nederland", { soort: "Leeg" }, "Studio zonder AR", "Paneel weg na Take");

/** De beelden voor het scherm AR. */
export function arKeuzes(stand: Stand, onderwerp: Onderwerp, partij?: string): Keuze[] {
  const keuze = (ar: Arbeeld, naam: string, uitleg: string, metPartij = false) =>
    arKeuze(stand, onderwerp, ar, naam, uitleg, metPartij);
  const ek = hoogsteSet(setsIn(stand.cijfers, "EersteKamer"));
  const lijn = stand.studio?.ledwand && feedVan(studiocamera(stand)) === null;
  if (onderwerp === "Nederland") {
    return [
      ...(lijn ? [keuze({ soort: "Zetellijn" }, "Koplopers per provincie", "Alle twaalf provincies op de podiumrand")] : []),
      keuze({ soort: "Nederland" }, "Grootste partij", "Per provincie"),
      keuze({ soort: "Binnen" }, "Voortgang telling", "Welke provincies zijn binnen?"),
      ...(partij
        ? [
            keuze({ soort: "Partijsterkte", partij }, "Partijsterkte", "Zetels per provincie", true),
            keuze({ soort: "Partijverschil", partij }, "Winst en verlies", "Tegenover de vorige keer", true),
          ]
        : []),
    ];
  }
  if (onderwerp === "EersteKamer") {
    if (!ek) return [];
    return [
      ...(lijn ? [keuze({ soort: "ZetellijnEersteKamer" }, "Eerste Kamer per partij", "Landelijke zetelverdeling op de podiumrand")] : []),
      keuze({ soort: "EersteKamerZaal" }, "Zetelverdeling", "75 zetels"),
      ...(lijn && stand.kabinet?.length ? [
        keuze({ soort: "ZetellijnKabinet" }, "Zetellijn kabinet", "Hoe ver is het kabinet van 38 zetels?"),
        ...(partij && !stand.kabinet.includes(partij) && ek.zetels[partij] > 0
          ? [keuze({ soort: "ZetellijnMet", partij }, "Zetellijn met steun", "Telt de gekozen partij bij het kabinet op", true)]
          : []),
      ] : []),
      ...(stand.kabinet?.length ? [keuze({ soort: "Kabinet" }, "Kabinetsmeerderheid", "Op weg naar 38")] : []),
      ...(stand.kabinet?.length && partij
        ? [keuze({ soort: "KabinetMet", partij }, "Kabinet plus één partij",
            stand.kabinet.includes(partij) ? "Deze partij zit al in het kabinet" : "Haalt het kabinet het dan wel?", true)]
        : []),
    ];
  }
  if (onderwerp === "TweedeKamer") return [];
  const set = hoogsteSet(setsIn(stand.cijfers, onderwerp));
  const vorige = vergelijkingsset(stand.cijfers, onderwerp);
  return [
    ...(lijn && set ? [keuze({ soort: "ZetellijnProvincie", provincie: onderwerp }, "Statenzetels per partij", "Alle partijen met zetels op het podium, winst en verlies in volledig beeld")] : []),
    keuze({ soort: "Provincie", provincie: onderwerp }, "Uitslag", "De grootste partijen"),
    ...(set && vorige && set.id !== vorige.id ? [keuze({ soort: "ProvincieVerschil", provincie: onderwerp }, "Winst en verlies", "Tegenover de vorige keer")] : []),
  ];
}

export const keuzesVoor = (kant: Kant, stand: Stand, onderwerp: Onderwerp, partij?: string): Keuze[] =>
  kant === "ar" ? arKeuzes(stand, onderwerp, partij) : graphicKeuzes(stand, onderwerp, partij);

/** Bewaar de gekozen partij en weergave. Bij een vergelijking blijven de twee gekozen sets bij elkaar. */
export function alsFavoriet(k: Keuze, stand: Stand): Extract<Opdracht, { soort: "BewaarPresetUitgebreid" }> {
  const soort = "BewaarPresetUitgebreid";
  if ("ar" in k.beeld) {
    const { ar } = k.beeld;
    return { soort, ar, naam: arNaam(ar, stand.cijfers.partijen), standpunt: studiocamera(stand) };
  }
  const beeld = "graphic" in k.beeld ? k.beeld.graphic : k.beeld.kaartbeeld;
  const inhoud = "keuze" in beeld ? beeld.keuze : beeld;
  const partij = "partij" in inhoud && inhoud.partij;
  const kort = partij && (stand.cijfers.partijen.find((p) => p.sleutel === partij)?.kort || partij);
  const naam = [onderwerpNaam(k.onderwerp), k.naam, kort, k.varianten?.length ? undefined : k.vorm].filter(Boolean).join(" · ");
  if ("graphic" in k.beeld) return { soort, naam, graphic: k.beeld.graphic, nieuwste_cijfers: true };
  return { soort, naam, kaartbeeld: k.beeld.kaartbeeld, standpunt: k.beeld.provincie ? provinciesleutel(k.beeld.provincie) : NEDERLAND };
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
  return zelfdeInhoud(a, b) && onderdeel(a) === onderdeel(b);
}

/** Alles waar de zoektekst in voorkomt, over alle onderwerpen. Elk woord moet passen. */
export function zoekKeuzes(kant: Kant, stand: Stand, tekst: string): Keuze[] {
  const woorden = tekst.toLowerCase().split(/\s+/).filter(Boolean);
  if (woorden.length === 0) return [];
  return onderwerpen(stand).flatMap((o) => {
    const partijen = partijenBij(stand, o.id);
    const partij = partijen.find((p) => woorden.some((w) => p.kort.toLowerCase().startsWith(w) || p.sleutel === w)) ?? partijen[0];
    const keuzes = keuzesVoor(kant, stand, o.id, partij?.sleutel);
    if (kant === "uitzending" && o.id === "EersteKamer") keuzes.push(...duidingKeuzes(stand));
    if (kant === "ar" && o.id === "Nederland") keuzes.push(studioZonderAr(stand));
    const past = (k: Keuze) => {
      const bron = `${o.naam} ${k.naam} ${k.vorm ?? ""} ${k.uitleg} ${k.metPartij ? `${partij?.kort} ${partij?.naam}` : ""}`.toLowerCase();
      return woorden.every((w) => bron.includes(w));
    };
    return keuzes.flatMap((k) => past(k) ? [k] : k.varianten?.filter(past) ?? []);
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
