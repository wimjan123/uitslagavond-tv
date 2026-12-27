// Welke lagen er op Volgende (Voorbeeld) en Live (Ether) staan, welke daarvan voorgaat, hoe ze heten en
// welke Take verandert. Elk scherm maakt er zijn eigen woorden van; dit is de enige plek die het uit de
// losse velden van de Stand afleidt, met dezelfde regels als `Opdracht::Toon` op de server (ADR 0005).
import { onderdelen } from "../cijfers/onderdelen.ts";
import { diepGelijk } from "../gelijk.ts";
import { graphicTekst, klaarGraphicStandpunt, sjabloonId, sjabloonNaam } from "../graphic.ts";
import type { Arbeeld } from "../typen/Arbeeld";
import type { Graphic } from "../typen/Graphic";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Sjabloon } from "../typen/Sjabloon";
import type { Stand } from "../typen/Stand";
import type { Stoelbeeld } from "../typen/Stoelbeeld";
import type { Wereld } from "../typen/Wereld";
import { geldendSjabloon, gewijzigdSjabloon } from "../vormgeving/sjablonen.ts";
import { arNaam } from "./ar.ts";
import { cameraNaam, plekNaam } from "./camerarit.ts";
import { BLIJF, kaartbeeldNaam, wereldVan } from "./kaart.ts";
import { provincieVanGraphic } from "./provinciebalk.ts";

export type Laagsoort = "graphic" | "stoelen" | "kaartbeeld" | "ar" | "camera";

export interface Laag {
  naam: string;
  /** Of de camera in de wereld van deze laag staat: buiten de Zaal houden de Stoelen hun kleur, maar je ziet ze niet. */
  inBeeld: boolean;
  /** De Graphic kleurt deze laag zelf; anders is het een los Stoelbeeld, Kaartbeeld of AR-paneel. */
  vanGraphic: boolean;
}

export interface Graphiclaag {
  /** De naam van het Sjabloon. */
  sjabloon: string;
  /** Wat de Graphic toont, kort. Kan leeg zijn. */
  tekst: string;
  /** De Provincie waar de Graphic over gaat. */
  provincie: string | null;
}

export interface Cameralaag {
  letter: string;
  /** De plek met de toets ervoor, zoals "Q · Rondje". */
  naam: string;
  /** De plek zonder toets. */
  plek: string;
  isRit: boolean;
}

/** Eén kant, Volgende of Live. Een laag die er niet is, is `null`. */
export interface Beeld {
  /** De wereld waarin de camera staat, ook bij de Vrije camera. */
  wereld: Wereld;
  camera: Cameralaag;
  graphic: Graphiclaag | null;
  ar: Laag | null;
  kaartbeeld: Laag | null;
  stoelen: Laag | null;
  /** De laag die de kijker als eerste ziet, of `null` als alleen de Zaal, de Kaart of de Studio te zien is. */
  voorop: Exclude<Laagsoort, "camera"> | null;
}

export interface Lagen {
  live: Beeld;
  /** Hoe Live er na Take uitziet. */
  volgende: Beeld;
  /** Wat Take verandert, ook als hij een laag weghaalt (dan is die op Volgende `null`). */
  verandert: Laagsoort[];
}

function graphicVerandert(s: Stand): boolean {
  if (!s.klaar) return false;
  const zelfde = !!s.ether && s.klaar.id === s.ether.id && s.klaar.versie === s.ether.versie;
  return !(zelfde && diepGelijk(s.ether?.stijl, s.stijl) && zelfdeSjabloon(s));
}

function zelfdeSjabloon(s: Stand): boolean {
  const kopie = s.ether?.sjabloon;
  // een Sjabloon dat de omroep niet kan bewerken, zoals Provincie in staven, verandert nooit
  const nu = kopie && geldendSjabloon(s.sjablonen, kopie.id);
  return !kopie || !nu || !gewijzigdSjabloon(kopie, nu);
}

/** Of Take iets te doen heeft (gelijk aan `Stand::kan_tonen`). Dezelfde vaste camera opnieuw kiezen telt
 * mee, al verandert daar niets te zien. */
export function ietsKlaar(s: Stand | undefined): boolean {
  if (!s) return false;
  return graphicVerandert(s) || !!s.klaar_stoelbeeld || !!s.klaar_kaartbeeld || !!s.klaar_ar || !!s.camera.klaar_standpunt;
}

/** Hoe een Graphic de Stoelen kleurt (gelijk aan `Graphic::stoelkleuren_in`): de naam van de kleuren,
 * `"uit"`, of `null` als de Stoelen houden wat ze hadden. */
function stoelenVanGraphic(g: Graphic, sjabloon: Sjabloon | undefined, provincie: boolean): string | null {
  if (provincie) return null;
  const zetels = "cijfers" in g ? g.cijfers?.set.label : undefined;
  switch (sjabloon?.stoelen ?? "Gegevens") {
    case "Gegevens":
      return "uitslag" in g ? "Stemming" : (zetels ?? null);
    case "PartijUitgelicht":
      return "partij" in g && g.partij ? (zetels ?? null) : null;
    case "StoelUitgelicht":
      return "Stoel uitgelicht";
    case "Uit":
      return "uit";
    case "Houden":
      return null;
  }
}

/** Het Kaartbeeld dat met een Graphic meekomt (gelijk aan `Graphic::kaartbeeld_in`). */
function kaartVanGraphic(g: Graphic, sjabloon: Sjabloon | undefined, provincie: boolean): Kaartbeeld | null {
  const partij = "partij" in g ? g.partij : undefined;
  if (!provincie || !partij || (g.sjabloon !== "PartijUitgelicht" && sjabloon?.stoelen !== "PartijUitgelicht")) return null;
  return { modus: "Partijsterkte", partij, legenda: true, labels: true };
}

interface GelezenGraphic {
  laag: Graphiclaag;
  stoelen: string | null;
  kaart: Kaartbeeld | null;
}

function leesGraphic(s: Stand, g: Graphic, eigenSjabloon?: Sjabloon): GelezenGraphic {
  const sjabloon = eigenSjabloon ?? geldendSjabloon(s.sjablonen, sjabloonId(g));
  const provincie = provincieVanGraphic(g, s.cijfers);
  return {
    laag: { sjabloon: sjabloonNaam(g, s.sjablonen), tekst: graphicTekst(g), provincie: provincie && onderdelen[provincie].naam },
    stoelen: stoelenVanGraphic(g, sjabloon, !!provincie),
    kaart: kaartVanGraphic(g, sjabloon, !!provincie),
  };
}

type Kleuring = Pick<Laag, "naam" | "vanGraphic"> | null;
const losseStoelen = (b: Stoelbeeld): Kleuring =>
  b.bron.soort === "Uit" ? null : { naam: b.label?.trim() || "Gekleurd", vanGraphic: false };
const stoelenMet = (naam: string): Kleuring => (naam === "uit" ? null : { naam, vanGraphic: true });

function liveStoelen(s: Stand, graphic: GelezenGraphic | null): Kleuring {
  if (s.stoelkleuren.length === 0) return null;
  if (s.ether_stoelbeeld) return losseStoelen(s.ether_stoelbeeld);
  // na Uit beeld houden de Stoelen de kleuren van een Graphic die er niet meer is
  return (graphic?.stoelen && stoelenMet(graphic.stoelen)) || { naam: "Gekleurd", vanGraphic: false };
}

function maakBeeld(camera: Cameralaag, wereld: Wereld, graphic: Graphiclaag | null, ar: Kleuring, kaart: Kleuring, stoelen: Kleuring): Beeld {
  const laag = (k: Kleuring, van: Wereld): Laag | null => k && { ...k, inBeeld: wereld === van };
  const beeld = { wereld, camera, graphic, ar: laag(ar, "Studio"), kaartbeeld: laag(kaart, "Kaart"), stoelen: laag(stoelen, "Zaal") };
  const voorop = beeld.graphic ? "graphic" : (["ar", "kaartbeeld", "stoelen"] as const).find((l) => beeld[l]?.inBeeld);
  return { ...beeld, voorop: voorop ?? null };
}

export function leesLagen(s: Stand): Lagen {
  const partijen = s.cijfers.partijen;
  const paneel = (ar: Arbeeld | undefined): Kleuring => (ar && ar.soort !== "Leeg" ? { naam: arNaam(ar, partijen), vanGraphic: false } : null);
  const kaart = (kb: Kaartbeeld | null | undefined, vanGraphic: boolean): Kleuring => (kb ? { naam: kaartbeeldNaam(kb, partijen), vanGraphic } : null);
  const plek = (letter: string): Cameralaag => ({ ...cameraNaam(s, letter), plek: plekNaam(s, letter) });

  const nu = s.ether && leesGraphic(s, s.ether.graphic, s.ether.sjabloon);
  const liveCamera = s.camera.vrij
    ? { letter: s.camera.standpunt, naam: "Vrije camera", plek: "Vrije camera", isRit: false }
    : plek(s.camera.standpunt);
  const kb = s.ether_kaartbeeld;
  const kaartVanNu = !!kb && !!nu?.kaart && kb.modus === nu.kaart.modus && kb.partij === nu.kaart.partij && !kb.label;
  const livePaneel = paneel(s.ether_ar);
  const liveKaart = kaart(kb, kaartVanNu);
  const stoelenNu = liveStoelen(s, nu);
  const live = maakBeeld(liveCamera, wereldVan(s, s.camera.standpunt), nu && nu.laag, livePaneel, liveKaart, stoelenNu);

  const nieuw = s.klaar && graphicVerandert(s) ? leesGraphic(s, s.klaar.graphic) : null;
  // een los klaargezette camera gaat voor die van de Graphic, en die telt alleen als Take de Graphic toont
  const doel = s.camera.klaar_standpunt ?? (nieuw && klaarGraphicStandpunt(s)) ?? BLIJF;
  const doelcamera = doel === BLIJF ? null : plek(doel);
  const wereld = wereldVan(s, doel);
  const graphicWeg = !nieuw && !!s.klaar_ar;
  const paneelWeg = !!doelcamera && wereld !== "Studio";
  // wat van een Graphic kwam die Take weghaalt of vervangt, blijft staan maar hoort niet meer bij een Graphic
  const blijft = (k: Kleuring): Kleuring => k && { ...k, vanGraphic: k.vanGraphic && !nieuw && !graphicWeg };

  const volgende = maakBeeld(
    doelcamera ?? liveCamera,
    wereld,
    nieuw ? nieuw.laag : graphicWeg ? null : live.graphic,
    s.klaar_ar ? paneel(s.klaar_ar) : paneelWeg ? null : livePaneel,
    s.klaar_kaartbeeld ? kaart(s.klaar_kaartbeeld, false) : nieuw?.kaart ? kaart(nieuw.kaart, true) : blijft(liveKaart),
    s.klaar_stoelbeeld ? losseStoelen(s.klaar_stoelbeeld) : nieuw?.stoelen ? stoelenMet(nieuw.stoelen) : blijft(stoelenNu),
  );
  const wijzigt: Record<Laagsoort, boolean> = {
    graphic: !!nieuw || (graphicWeg && !!s.ether),
    stoelen: !!s.klaar_stoelbeeld || !!nieuw?.stoelen,
    kaartbeeld: !!s.klaar_kaartbeeld || !!nieuw?.kaart,
    ar: !!s.klaar_ar || (paneelWeg && !!livePaneel),
    // een Camerarit begint opnieuw en de Vrije camera komt terug, ook als de letter gelijk blijft
    camera: !!doelcamera && (doel !== s.camera.standpunt || s.camera.vrij || doelcamera.isRit),
  };
  return { live, volgende, verandert: (Object.keys(wijzigt) as Laagsoort[]).filter((l) => wijzigt[l]) };
}
