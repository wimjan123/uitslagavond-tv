// Het Inspectorconcept: wat er in de Inspector van Voorbereiden openstaat. Laden, wijzigen, tonen en
// verzenden staan hier bij elkaar, want ze moeten elkaars omgekeerde zijn: laad je een Preset en
// bewaar je hem zonder iets te wijzigen, dan is hij gelijk. Daarom gaat wat je niet aanraakt letterlijk
// terug zoals het geladen is, ook als de Inspector er geen veld voor heeft.
import { DOORREKENING, doorrekeningMelding, hoogsteSet, onderdelen, setsIn } from "../cijfers/onderdelen.ts";
import { diepGelijk } from "../gelijk.ts";
import { sjabloonId, sjabloonNaam, standaardStandpunt } from "../graphic.ts";
import { kabinetsregel, kabinetstelling, kanKabinetsteller } from "../kabinet/kabinetsteller.ts";
import { naamVan, stoelVan } from "../persoonskaart/persoonskaart.ts";
import { BLIJF, BOVEN_HET_PANEEL, cameraKeuzes, cameraProfielVanGraphic, gerichteBewegingNaam, passendeCameraKeuzes } from "../regie/camerarit.ts";
import type { Camerakeus } from "../regie/camerarit.ts";
import { onderdeelVanGraphic, onderdelenVoorSjabloon, provincieKlik, provincieVanGraphic } from "../regie/provinciebalk.ts";
import { zichtbareWerkruimtes } from "../regie/uitzendmodus.ts";
import type { Pagina } from "../regie/uitzendmodus.ts";
import { benodigd, geldendSjabloon } from "../vormgeving/sjablonen.ts";
import { presetInhoud } from "./presets.ts";
import type { CameraProfiel } from "../typen/CameraProfiel";
import type { Duidingsoort } from "../typen/Duidingsoort";
import type { Graphic } from "../typen/Graphic";
import type { Indeling } from "../typen/Indeling";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Opdracht } from "../typen/Opdracht";
import type { OvergangSoort } from "../typen/OvergangSoort";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Wie } from "../typen/Wie";

/** Een keuze in de Sjabloonkiezer van de Inspector. */
export type Sjabloonkeuze =
  | "Titelkaart"
  | "Zetelverdeling"
  | "Zetelbalk"
  | "UitslagPerPartij"
  | "WinstEnVerlies"
  | "TweeSets"
  | "PartijUitgelicht"
  | "Persoonskaart"
  | "Kabinetsstand"
  | `duiding:${Duidingsoort}`
  | `eigen:${string}`;

/** Wat het concept van de Stand nodig heeft. */
export type Inspectorstand = Pick<
  Stand,
  | "uitzendmodus" | "cijfers" | "standpunten" | "cameraritten" | "zaalplattegrond" | "sjablonen" | "personen"
  | "persoonskaart_extra" | "kamer" | "stoelenplan" | "kabinet" | "coalitiecontext"
>;

interface Graphicvelden {
  sjabloon: Sjabloonkeuze;
  kop: string;
  regel: string;
  onderdeel: Onderdeel;
  set: string;
  tweede: string;
  partij: string;
  restzetel: boolean;
  kabinetsteller: boolean;
  verloopgrafiek: boolean;
  indeling: Indeling;
  wieSoort: Wie["soort"];
  wie: string;
  eigen: Record<string, string>;
}

interface Velden extends Graphicvelden {
  naam: string;
  /** `sjabloon`: geen eigen keuze. De camera volgt het Sjabloon, of blijft lopen als er geen Graphic is. */
  camera: "blijf" | "kies" | "sjabloon";
  standpunt: string;
  overgang: OvergangSoort | "";
  fadeMs: number;
}

/** Een wijziging in de Inspector: alleen de velden die veranderen, ook binnen `eigen`. */
export type Wijziging = Partial<Velden>;

/** Wat er geladen is, letterlijk. Zonder `nummer` is het nog geen Preset. */
type Bron = Partial<ReturnType<typeof presetInhoud>> & { nummer?: number; zonderGraphic?: boolean };

/** Alleen te maken en te wijzigen met de functies hieronder. */
export interface Inspectorconcept {
  readonly bron: Bron;
  readonly velden: Readonly<Velden>;
  readonly aangeraakt: ReadonlySet<keyof Velden>;
}

const ANDERE_VELDEN: ReadonlySet<keyof Velden> = new Set(["naam", "camera", "standpunt", "overgang", "fadeMs"]);

/** Bij deze Sjablonen schakelt de camera meteen mee naar een passende beweging. */
const CAMERA_BIJ_SJABLOON: { [S in Sjabloonkeuze]?: string } = {
  PartijUitgelicht: "aanschuiven",
  Persoonskaart: "stoel-shot",
  Zetelverdeling: "zaal-opbouw",
  Zetelbalk: BOVEN_HET_PANEEL,
  TweeSets: BOVEN_HET_PANEEL,
};

/** De Inspector bij het openen: een lege Titelkaart over de lopende camera. */
export function beginConcept(): Inspectorconcept {
  return {
    bron: {},
    velden: {
      sjabloon: "Titelkaart", kop: "", regel: "", onderdeel: "EersteKamer", set: "", tweede: "", partij: "",
      restzetel: false, kabinetsteller: false, verloopgrafiek: true, indeling: "Uitslagindeling",
      wieSoort: "Kamerlid", wie: "", eigen: {},
      naam: "", camera: "blijf", standpunt: "A", overgang: "", fadeMs: 600,
    },
    aangeraakt: new Set(),
  };
}

/** Een nieuwe Graphic. De laatst gekozen set, Partij en persoon blijven staan voor het volgende Sjabloon. */
export function nieuwConcept(c: Inspectorconcept): Inspectorconcept {
  return {
    bron: {},
    velden: { ...c.velden, naam: "", sjabloon: "Titelkaart", kop: "", regel: "", camera: "blijf", overgang: "" },
    aangeraakt: new Set(),
  };
}

/** Houdt de open Preset vast bij een nieuwe Stand. Na verslepen krijgen Presets een ander nummer; is de open Preset
 * gewist, dan blijft zijn inhoud staan als nieuwe Preset. `vorige` zijn de Presets van de Stand ervoor. */
export function volgPresets(c: Inspectorconcept, vorige: readonly Preset[], nu: readonly Preset[]): Inspectorconcept {
  const { nummer } = c.bron;
  const was = vorige.find((p) => p.nummer === nummer);
  if (nummer === undefined || !was) return c;
  const isWas = (p: Preset) => diepGelijk({ ...p, nummer }, was);
  const opNummer = nu.find((p) => p.nummer === nummer);
  if (opNummer && isWas(opNummer)) return c;
  // niet verplaatst, maar wel een ander op zijn plek: dan is de Preset zelf bijgewerkt
  const nieuw = nu.find(isWas) ?? opNummer;
  return { ...c, bron: { ...c.bron, nummer: nieuw?.nummer } };
}

/** Opent een Preset om hem te bewerken. */
export function laadPreset(c: Inspectorconcept, stand: Inspectorstand, p: Preset): Inspectorconcept {
  return laad(c, stand, { ...presetInhoud(p), nummer: p.nummer, zonderGraphic: p.zonder_graphic }, p.naam);
}

/** Opent wat de provinciebalk klaarzet: de uitslag van een Provincie, of alleen de zoom. */
export function laadProvincie(c: Inspectorconcept, stand: Inspectorstand, onderdeel: Onderdeel | null): Inspectorconcept {
  const klik = provincieKlik(stand, onderdeel);
  const { overgang, overvloei_ms } = overgangVan(c);
  const uit = laad(c, stand, { ...klik, zonderGraphic: !klik.graphic, overgang, overvloei_ms });
  return onderdeel ? { ...uit, velden: { ...uit.velden, onderdeel } } : uit;
}

function laad(c: Inspectorconcept, stand: Inspectorstand, bron: Bron, naam = ""): Inspectorconcept {
  const velden: Velden = { ...c.velden, naam, overgang: bron.overgang ?? "", fadeMs: bron.overvloei_ms ?? 600 };
  if (bron.standpunt === BLIJF) velden.camera = "blijf";
  else if (bron.standpunt) Object.assign(velden, { camera: "kies", standpunt: bron.standpunt });
  else Object.assign(velden, { camera: "sjabloon", standpunt: "" });
  if (bron.graphic) {
    const o = stand.uitzendmodus === "ProvincialeStaten" ? onderdeelVanGraphic(bron.graphic, stand.cijfers) : null;
    if (o && o !== "TweedeKamer") velden.onderdeel = o;
    velden.restzetel = "restzetel_voetnoot" in bron.graphic && !!bron.graphic.restzetel_voetnoot;
    velden.kabinetsteller = "kabinetsteller" in bron.graphic && !!bron.graphic.kabinetsteller;
    Object.assign(velden, veldenVan(bron.graphic));
  }
  return { bron, velden, aangeraakt: new Set() };
}

/** De velden van een Graphic; een soort zonder formulier heeft er geen. */
function veldenVan(g: Graphic): Partial<Graphicvelden> {
  switch (g.sjabloon) {
    case "Analyse": return {};
    case "Titelkaart":
      return { sjabloon: g.sjabloon, kop: g.kop, regel: g.regel };
    case "Zetelverdeling":
      return { sjabloon: g.sjabloon, set: g.set, indeling: g.indeling };
    case "Zetelbalk":
    case "UitslagPerPartij":
    case "Kabinetsstand":
      return { sjabloon: g.sjabloon, set: g.set };
    case "WinstEnVerlies":
      return { sjabloon: g.sjabloon, set: g.set, tweede: g.vergelijk_met ?? "" };
    case "TweeSets":
      return { sjabloon: g.sjabloon, set: g.set, tweede: g.tweede };
    case "PartijUitgelicht":
      return { sjabloon: g.sjabloon, set: g.set, partij: g.partij, verloopgrafiek: !g.zonder_verloopgrafiek };
    case "Persoonskaart":
      return { sjabloon: g.sjabloon, wieSoort: g.wie.soort, wie: g.wie.id, regel: g.regel };
    case "Duiding":
      return { sjabloon: `duiding:${g.soort}` };
    case "Eigen":
      return { sjabloon: `eigen:${g.id}`, eigen: g.velden, ...(g.set && { set: g.set }), ...(g.partij && { partij: g.partij }) };
    case "Coalitie":
    case "Coalitiebalk":
    case "UitslagStemming":
    case "HoofdelijkeStemming":
    case "FractiesVoorEnTegen":
      return {};
  }
}

/** Waar je een Graphic zonder formulier wel samenstelt. */
function werkruimteVan(g: Graphic): Pagina | null {
  switch (g.sjabloon) {
    case "Analyse":
    case "Duiding":
      return "avond";
    case "Coalitie":
    case "Coalitiebalk":
      return "coalitie";
    case "UitslagStemming":
    case "HoofdelijkeStemming":
    case "FractiesVoorEnTegen":
      return "stemmingen";
    default:
      return null;
  }
}

/** Past een of meer velden aan, met wat daarbij hoort: een Sjabloon kiest zijn camera, een onderdeel begint weer
 * bij zijn beste set. */
export function wijzig(c: Inspectorconcept, stand: Inspectorstand, w: Wijziging): Inspectorconcept {
  const mee: Wijziging = {};
  const camera = w.sjabloon && CAMERA_BIJ_SJABLOON[w.sjabloon];
  if (camera) Object.assign(mee, { camera: "kies", standpunt: camera });
  if (w.standpunt) mee.camera = "kies";
  if (w.onderdeel) Object.assign(mee, { set: "", tweede: "" });
  if (w.wieSoort) mee.wie = "";
  const alles = { ...mee, ...w };
  if (w.eigen) alles.eigen = { ...c.velden.eigen, ...w.eigen };
  const uit: Inspectorconcept = {
    bron: c.bron,
    velden: { ...c.velden, ...alles },
    aangeraakt: new Set([...c.aangeraakt, ...(Object.keys(alles) as (keyof Velden)[])]),
  };
  if (w.camera !== "kies" || w.standpunt) return uit;
  return { ...uit, velden: { ...uit.velden, standpunt: reken(uit, stand).standpunt } };
}

/** De geladen Graphic zolang niemand haar aanraakt. Zonder formulier kan alleen een ander Sjabloon haar vervangen. */
function ongewijzigd(c: Inspectorconcept): Graphic | undefined {
  const g = c.bron.graphic;
  if (!g) return undefined;
  if (werkruimteVan(g) && !c.aangeraakt.has("sjabloon")) return g;
  return [...c.aangeraakt].every((v) => ANDERE_VELDEN.has(v)) ? g : undefined;
}

/** De geladen Graphic als het Sjabloon nog hetzelfde is, zonder wat de server bij klaarzetten invult: zo houdt
 * een wijziging ook de velden die het formulier niet toont. */
function geladen<S extends Graphic["sjabloon"]>(c: Inspectorconcept, sjabloon: S, id?: string): Extract<Graphic, { sjabloon: S }> | undefined {
  const g = c.bron.graphic;
  if (g?.sjabloon !== sjabloon || (g.sjabloon === "Eigen" && g.id !== id)) return undefined;
  const rest: Record<string, unknown> = { ...g };
  delete rest.cijfers;
  delete rest.gegevens;
  delete rest.inhoud;
  return rest as Extract<Graphic, { sjabloon: S }>;
}

/** De keuzes van nu, met de terugval voor wat niet (meer) bestaat, en de Graphic en camera die daaruit volgen. */
function reken(c: Inspectorconcept, stand: Inspectorstand) {
  const v = c.velden;
  const vast = ongewijzigd(c);
  const ps = stand.uitzendmodus === "ProvincialeStaten";
  const aangeboden = onderdelenVoorSjabloon(v.sjabloon);
  const onderdeel: Onderdeel = !ps ? "TweedeKamer" : aangeboden.includes(v.onderdeel) ? v.onderdeel : "EersteKamer";
  const sets = setsIn(stand.cijfers, onderdeel);
  const mag = sets.some((s) => s.id === v.set)
    || (ps && onderdeel === "EersteKamer" && v.set === DOORREKENING)
    || (!ps && v.sjabloon === "Zetelverdeling" && v.set === "huidige-kamer");
  const beste = ((ps ? hoogsteSet(sets) : undefined) ?? sets[0])?.id ?? "";
  const set = vast && "set" in vast ? vast.set ?? "" : mag ? v.set : beste;
  const andere = sets.filter((s) => s.id !== set);
  const vergelijking = andere.find((s) => s.id === v.tweede)?.id;
  const partij = v.partij || stand.cijfers.partijen[0]?.sleutel || "";
  const wieSoort: Wie["soort"] = ps ? "Eigen" : v.wieSoort;
  const wie = v.wie || (wieSoort === "Eigen" ? stand.personen : stand.kamer.kamerleden)[0]?.id || "";
  const eigenSjabloon = v.sjabloon.startsWith("eigen:") ? geldendSjabloon(stand.sjablonen, v.sjabloon.slice("eigen:".length)) : undefined;
  const nodig = eigenSjabloon ? benodigd(eigenSjabloon) : null;
  const teller = kanKabinetsteller(stand, set);
  const keuzes = { set, tweede: vergelijking ?? andere[0]?.id ?? set, vergelijking, partij, wie: { soort: wieSoort, id: wie }, teller, nodig };
  const graphic = c.bron.zonderGraphic ? undefined : vast ?? ingevuld(c, stand, keuzes);
  return { ...keuzes, vast, ps, aangeboden, onderdeel, sets, andere, graphic, ...cameraVan(c, stand, graphic, vast) };
}

interface Keuzes {
  set: string;
  tweede: string;
  vergelijking: string | undefined;
  partij: string;
  wie: Wie;
  teller: boolean;
  nodig: ReturnType<typeof benodigd> | null;
}

/** De Graphic uit de velden: de omgekeerde weg van `veldenVan`. */
function ingevuld(c: Inspectorconcept, stand: Inspectorstand, k: Keuzes): Graphic {
  const { sjabloon, ...v } = c.velden;
  const restzetel_voetnoot = (k.set === DOORREKENING && v.restzetel) || undefined;
  const kabinetsteller = (k.teller && v.kabinetsteller) || undefined;
  switch (sjabloon) {
    case "Titelkaart":
      return { ...geladen(c, sjabloon), sjabloon, kop: v.kop.trim() || "Titelkaart", regel: v.regel };
    case "Zetelverdeling":
      return { namen: true, zetels: true, ...geladen(c, sjabloon), sjabloon, set: k.set, indeling: v.indeling, restzetel_voetnoot, kabinetsteller };
    case "Zetelbalk":
      return { ...geladen(c, sjabloon), sjabloon, set: k.set, restzetel_voetnoot, kabinetsteller };
    case "UitslagPerPartij":
      return { ...geladen(c, sjabloon), sjabloon, set: k.set, restzetel_voetnoot };
    case "Kabinetsstand":
      return { ...geladen(c, sjabloon), sjabloon, set: k.set };
    case "WinstEnVerlies":
      return { ...geladen(c, sjabloon), sjabloon, set: k.set, vergelijk_met: k.vergelijking };
    case "TweeSets":
      return { ...geladen(c, sjabloon), sjabloon, set: k.set, tweede: k.tweede };
    case "PartijUitgelicht":
      return { ...geladen(c, sjabloon), sjabloon, set: k.set, partij: k.partij, zonder_verloopgrafiek: !v.verloopgrafiek || undefined };
    case "Persoonskaart":
      return { extra: stand.persoonskaart_extra, ...geladen(c, sjabloon), sjabloon, wie: k.wie, regel: v.regel };
  }
  if (sjabloon.startsWith("duiding:")) return { sjabloon: "Duiding", soort: sjabloon.slice("duiding:".length) as Duidingsoort };
  const id = sjabloon.slice("eigen:".length);
  const oud = geladen(c, "Eigen", id);
  // een geladen Graphic krijgt er alleen een set of Partij bij als haar Sjabloon erom vraagt
  return {
    sjabloon: "Eigen",
    id,
    velden: v.eigen,
    set: !oud || k.nodig?.set ? k.set || undefined : oud.set,
    partij: !oud || k.nodig?.partij ? k.partij || undefined : oud.partij,
  };
}

/** De camera's die bij de Graphic passen, en de keuze daaruit: past die niet, dan die van het Sjabloon. */
function cameraVan(c: Inspectorconcept, stand: Inspectorstand, graphic: Graphic | undefined, vast: Graphic | undefined) {
  const heeftStoel = graphic?.sjabloon === "Persoonskaart" && graphic.wie.soort === "Kamerlid" && !!stoelVan(stand, graphic.wie.id);
  const profiel: CameraProfiel = graphic ? cameraProfielVanGraphic(graphic, stand.sjablonen, heeftStoel, stand.cijfers) : "Algemeen";
  const opties = passendeCameraKeuzes(stand.standpunten, stand.cameraritten, profiel, stand.zaalplattegrond).filter((o) => o.letter !== BLIJF);
  const past = (letter: string | undefined) => opties.some((o) => o.letter === letter);
  // de camera van een geladen Preset blijft te kiezen, ook als hij niet in de lijst staat (zoals een Provincie
  // bij een los Kaartbeeld, of een beweging met ingevulde Stoelen)
  const eigen = c.bron.standpunt;
  if (eigen && eigen !== BLIJF && !past(eigen) && (vast || c.bron.zonderGraphic)) opties.push(cameraMet(stand, eigen));
  const standaard = () => {
    if (graphic) {
      // bij een Provincie geldt het Standpunt van het Sjabloon niet: dat staat in de Zaal
      const vanSjabloon = provincieVanGraphic(graphic, stand.cijfers) ? undefined : geldendSjabloon(stand.sjablonen, sjabloonId(graphic))?.standpunt;
      if (vanSjabloon && past(vanSjabloon)) return vanSjabloon;
      const basis = standaardStandpunt(graphic, stand.cijfers);
      if (basis.startsWith("stoel-")) return "stoel-shot";
      if (past(basis)) return basis;
    }
    return opties[0]?.letter ?? "A";
  };
  return { profiel, opties, standpunt: past(c.velden.standpunt) ? c.velden.standpunt : standaard() };
}

function cameraMet(stand: Inspectorstand, letter: string): Camerakeus {
  const naam = gerichteBewegingNaam(letter, stand.zaalplattegrond) ?? letter;
  return cameraKeuzes(stand.standpunten, stand.cameraritten).find((k) => k.letter === letter)
    ?? { letter, toets: null, naam, tekst: naam, soort: "Standpunt" };
}

function overgangVan(c: Inspectorconcept): Pick<Bron, "overgang" | "overvloei_ms"> {
  const { overgang, fadeMs } = c.velden;
  if (!c.aangeraakt.has("overgang") && !c.aangeraakt.has("fadeMs")) return { overgang: c.bron.overgang, overvloei_ms: c.bron.overvloei_ms };
  return { overgang: overgang || undefined, overvloei_ms: overgang === "Overvloeien" ? fadeMs : undefined };
}

/** Alles wat een Preset klaarzet, zoals het concept nu is. */
function inhoudVan(c: Inspectorconcept, stand: Inspectorstand): Omit<Bron, "nummer" | "zonderGraphic"> {
  const { nummer: _nummer, zonderGraphic: _zonderGraphic, ...rest } = c.bron;
  const { graphic, standpunt } = reken(c, stand);
  const camera = { blijf: BLIJF, kies: standpunt, sjabloon: undefined }[c.velden.camera];
  return {
    ...rest,
    graphic,
    standpunt: camera,
    ...overgangVan(c),
  };
}

/** De Opdracht achter Bewaar: de open Preset bijwerken, of een nieuwe maken. `null`: er is niets om te bewaren. */
export function bewaren(c: Inspectorconcept, stand: Inspectorstand): Extract<Opdracht, { soort: "BewerkPreset" | "BewaarPresetUitgebreid" }> | null {
  const naam = c.velden.naam.trim() || undefined;
  const inhoud = inhoudVan(c, stand);
  const { nummer } = c.bron;
  if (nummer !== undefined) return { soort: "BewerkPreset", nummer, naam, ...inhoud, zonder_graphic: !!c.bron.zonderGraphic };
  if (!inhoud.graphic && !inhoud.stoelbeeld && inhoud.standpunt === BLIJF) return null;
  return { soort: "BewaarPresetUitgebreid", naam, ...inhoud };
}

type Klaarzetten = Extract<
  Opdracht,
  { soort: "ZetPresetKlaar" | "ZetArKlaar" | "ZetOvergang" | "ZetStoelbeeldKlaar" | "ZetKaartbeeldKlaar" | "ZetKlaar" | "ZetCameraKlaar" }
>;

/** De Opdrachten achter Zet klaar, in volgorde. */
export function klaarzetten(c: Inspectorconcept, stand: Inspectorstand): Klaarzetten[] {
  const { ar, nummer } = c.bron;
  if (ar) return [nummer !== undefined ? { soort: "ZetPresetKlaar", nummer } : { soort: "ZetArKlaar", ar, standpunt: c.bron.standpunt }];
  const { graphic, standpunt, stoelbeeld, kaartbeeld, overgang, overvloei_ms } = inhoudVan(c, stand);
  const uit: Klaarzetten[] = [];
  if (overgang) uit.push({ soort: "ZetOvergang", overgang, overvloei_ms });
  if (stoelbeeld) uit.push({ soort: "ZetStoelbeeldKlaar", stoelbeeld });
  if (kaartbeeld) uit.push({ soort: "ZetKaartbeeldKlaar", kaartbeeld });
  uit.push(graphic ? { soort: "ZetKlaar", graphic, standpunt } : { soort: "ZetCameraKlaar", letter: standpunt ?? BLIJF });
  return uit;
}

export interface Keuzelijst<Id extends string = string> {
  waarde: Id;
  /** `uit`: staat er nu, maar is niet (meer) te kiezen. */
  opties: { id: Id; naam: string; uit?: boolean }[];
}

/** Wat de Inspector toont. Een veld dat niet bij dit concept hoort, is `null`. */
export interface Inspectorbeeld {
  /** Het nummer van de open Preset, of `null` bij een nieuwe Graphic. */
  nummer: number | null;
  naam: string;
  /** Wat je hier niet kunt bewerken, en waar wel. */
  uitleg: string | null;
  heeftGraphic: boolean;
  sjabloon: Sjabloonkeuze | null;
  titel: { kop: string; regel: string } | null;
  onderdeel: Keuzelijst<Onderdeel> | null;
  set: (Keuzelijst & { melding: string | null }) | null;
  restzetel: { aan: boolean } | null;
  kabinetsteller: { aan: boolean; telling: string } | null;
  kabinetsstand: { telling: string } | null;
  indeling: Keuzelijst<Indeling> | null;
  tweede: (Keuzelijst & { label: string }) | null;
  partij: Keuzelijst | null;
  verloopgrafiek: { aan: boolean } | null;
  persoon: (Keuzelijst & { soort: Wie["soort"]; alleenEigen: boolean; regel: string }) | null;
  eigenVelden: { naam: string; waarde: string }[];
  /** `null` bij een AR-beeld: dat heeft zijn eigen studiocamera. */
  camera: { modus: Velden["camera"]; profiel: CameraProfiel; keuze: string; opties: Camerakeus[] } | null;
  overgang: OvergangSoort | "";
  /** Leeg: de Preset legt geen duur vast. */
  fadeMs: number | undefined;
  /** Er is nog geen persoon gekozen: Bewaar en Zet klaar kunnen niet. */
  onvolledig: boolean;
}

export function bekijk(c: Inspectorconcept, stand: Inspectorstand): Inspectorbeeld {
  const v = c.velden;
  const r = reken(c, stand);
  const g = r.graphic;
  const elders = g ? werkruimteVan(g) !== null : false;
  const soort = elders ? undefined : g?.sjabloon;
  const metSet = soort === "Eigen" ? !!r.nodig?.set : !!soort && MET_SET.has(soort);
  const eigenLabel = g && "cijfers" in g ? g.cijfers?.set.label : undefined;
  const { cijfers } = stand;
  const stelling = r.teller ? kabinetstelling(stand, r.set) : null;
  const telling = stelling ? kabinetsregel(stelling) : null;
  const setkeuzes = r.sets.map((s) => ({ id: s.id, naam: s.label }));
  const tweede = g?.sjabloon === "TweeSets" ? g.tweede : g?.sjabloon === "WinstEnVerlies" ? g.vergelijk_met ?? "" : null;
  const vanGraphic = r.ps && r.vast ? onderdeelVanGraphic(r.vast, cijfers) : null;
  const onderdeel = vanGraphic ?? r.onderdeel;
  const doorrekeningMist = r.set === DOORREKENING && !r.sets.some((s) => s.id === DOORREKENING);
  return {
    nummer: c.bron.nummer ?? null,
    naam: v.naam,
    uitleg: uitlegBij(c, stand, g),
    heeftGraphic: !c.bron.zonderGraphic,
    sjabloon: g && !elders ? v.sjabloon : null,
    titel: soort === "Titelkaart" ? { kop: v.kop, regel: v.regel } : null,
    onderdeel: metSet && r.ps ? lijst(onderdeel, r.aangeboden.map((id) => ({ id, naam: onderdelen[id].naam })), onderdelen[onderdeel].naam) : null,
    set: metSet
      ? {
          ...lijst(
            r.set,
            soort === "Zetelverdeling" && !r.ps ? [...setkeuzes, { id: "huidige-kamer", naam: "Huidige Kamer" }] : setkeuzes,
            r.set === DOORREKENING ? "Prognose Eerste Kamer" : r.set ? cijfers.sets.find((s) => s.id === r.set)?.label ?? eigenLabel ?? r.set : "Nog geen cijferset",
          ),
          melding: doorrekeningMist ? doorrekeningMelding(cijfers) : r.ps && r.sets.length === 0 ? `Nog geen cijfers voor ${onderdelen[onderdeel].naam}` : null,
        }
      : null,
    restzetel: r.set === DOORREKENING && (soort === "Zetelverdeling" || soort === "Zetelbalk" || soort === "UitslagPerPartij") ? { aan: v.restzetel } : null,
    kabinetsteller: r.teller && (soort === "Zetelverdeling" || soort === "Zetelbalk") ? { aan: v.kabinetsteller, telling: telling ?? GEEN_KABINET } : null,
    kabinetsstand: soort === "Kabinetsstand" ? { telling: telling ? `${telling} · verschil tegen de vergelijkingsset` : GEEN_KABINET } : null,
    indeling: soort === "Zetelverdeling"
      ? {
          waarde: v.indeling,
          opties: r.ps
            ? [{ id: "Uitslagindeling", naam: "Groot naar klein" }, { id: "VasteUitslagvolgorde", naam: "Vaste volgorde" }]
            : [{ id: "Uitslagindeling", naam: "Uitslagindeling" }, { id: "Stoelenplan", naam: "Stoelenplan" }],
        }
      : null,
    tweede: tweede === null
      ? null
      : {
          label: soort === "TweeSets" ? "Tweede set" : "Vergelijk met",
          ...lijst(
            tweede,
            [...(soort === "WinstEnVerlies" ? [{ id: "", naam: "Standaard vergelijkingsset" }] : []), ...r.andere.map((s) => ({ id: s.id, naam: s.label }))],
            cijfers.sets.find((s) => s.id === tweede)?.label ?? tweede,
          ),
        },
    partij: soort === "PartijUitgelicht" || (soort === "Eigen" && r.nodig?.partij)
      ? lijst(r.partij, cijfers.partijen.map((p) => ({ id: p.sleutel, naam: `${p.kort || p.naam} · ${p.naam}` })), r.partij)
      : null,
    verloopgrafiek: soort === "PartijUitgelicht" ? { aan: v.verloopgrafiek } : null,
    persoon: g?.sjabloon === "Persoonskaart"
      ? {
          soort: r.wie.soort,
          alleenEigen: r.ps,
          regel: v.regel,
          ...lijst(
            r.wie.id,
            r.wie.soort === "Eigen" ? stand.personen.map((p) => ({ id: p.id, naam: p.naam })) : stand.kamer.kamerleden.map((k) => ({ id: k.id, naam: naamVan(k) })),
            g.gegevens?.naam ?? (r.wie.id || "Nog geen persoon"),
          ),
        }
      : null,
    eigenVelden: soort === "Eigen" ? (r.nodig?.velden ?? []).map((naam) => ({ naam, waarde: v.eigen[naam] ?? "" })) : [],
    camera: c.bron.ar ? null : { modus: v.camera === "sjabloon" && !g ? "blijf" : v.camera, profiel: r.profiel, keuze: r.standpunt, opties: r.opties },
    overgang: v.overgang,
    fadeMs: overgangVan(c).overvloei_ms,
    onvolledig: r.ps && g?.sjabloon === "Persoonskaart" && !stand.personen.some((p) => p.id === r.wie.id),
  };
}

const MET_SET: ReadonlySet<Graphic["sjabloon"]> = new Set([
  "Zetelverdeling", "Zetelbalk", "UitslagPerPartij", "WinstEnVerlies", "TweeSets", "PartijUitgelicht", "Kabinetsstand",
]);

const GEEN_KABINET = "Leg eerst het Kabinet vast onder Meerderheid";

/** Een keuzelijst die altijd toont wat er staat, ook als dat er niet meer in zit. */
function lijst<Id extends string>(waarde: Id, opties: Keuzelijst<Id>["opties"], naam: string): Keuzelijst<Id> {
  return { waarde, opties: opties.some((o) => o.id === waarde) ? opties : [{ id: waarde, naam, uit: true }, ...opties] };
}

function uitlegBij(c: Inspectorconcept, stand: Inspectorstand, g: Graphic | undefined): string | null {
  if (c.bron.ar) return "Deze favoriet zet een beeld op de tafel in de studio, met zijn eigen studiocamera. Een ander beeld of een andere camera kies je op het scherm AR.";
  const bij = (id: Pagina) => zichtbareWerkruimtes(stand.uitzendmodus).find((w) => w.id === id)?.naam ?? "Stemmingen";
  const uit: string[] = [];
  const elders = g && werkruimteVan(g);
  if (elders) {
    const plek = g.sjabloon === "Analyse" && g.keuze.beeld === "Open" ? "Uitzending > Nederland"
      : g.sjabloon === "Analyse" && g.keuze.beeld === "Vergelijk" ? "Partij uitgelicht" : bij(elders);
    uit.push(`${sjabloonNaam(g, stand.sjablonen)} stel je samen bij ${plek}. Hier kies je alleen de camera, de overgang en de naam. Kies je een ander Sjabloon, dan vervangt dat deze Graphic.`);
  }
  const { stoelbeeld, kaartbeeld } = c.bron;
  if (stoelbeeld || kaartbeeld) {
    const wat = [stoelbeeld && "de stoelen", kaartbeeld && "de kaart"].filter(Boolean).join(" en ");
    uit.push(`Deze Preset kleurt ${wat}. Die kleuren verander je bij ${bij("zaal")}, hier blijven ze zoals ze zijn.`);
  }
  return uit.join(" ") || null;
}
