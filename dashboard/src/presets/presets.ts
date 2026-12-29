// Presets in het dashboard: groep, stempels, filters en titels (ook voor Stoelbeeld-/camera-presets).
import { diepGelijk } from "../gelijk.ts";
import { graphicTekst, sjabloonNaam } from "../graphic.ts";
import { arNaam, gelijkAr, liveAr } from "../regie/ar.ts";
import { wereldVan } from "../regie/kaart.ts";
import type { Graphic } from "../typen/Graphic";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";

/** De vier groepen van de vaste Sjablonen (issue #6), in de volgorde van de filters. */
export const GROEPEN = ["Uitslagavond", "Coalitiebouwer", "Stemmingen", "Algemeen"] as const;
export type Groep = (typeof GROEPEN)[number];

export function groepVan(g: Graphic): Groep {
  switch (g.sjabloon) {
    case "Analyse":
    case "Titelkaart":
    case "Persoonskaart":
    case "Eigen":
      return "Algemeen";
    case "Zetelverdeling":
    case "Zetelbalk":
    case "TweeSets":
    case "UitslagPerPartij":
    case "WinstEnVerlies":
    case "PartijUitgelicht":
    case "Duiding":
      return "Uitslagavond";
    case "Coalitie":
    case "Coalitiebalk":
    case "Kabinetsstand":
      return "Coalitiebouwer";
    case "UitslagStemming":
    case "HoofdelijkeStemming":
    case "FractiesVoorEnTegen":
      return "Stemmingen";
  }
}

export function groepVanPreset(p: Preset): Groep {
  if (p.zonder_graphic) {
    if (p.stoelbeeld?.bron.soort === "Coalitie") return "Coalitiebouwer";
    if (p.stoelbeeld?.bron.soort === "Stemming") return "Stemmingen";
    if (p.stoelbeeld) return "Uitslagavond";
    return "Algemeen";
  }
  return groepVan(p.graphic);
}

export function presetTitel(p: Preset, stand?: Stand): string {
  if (p.naam?.trim()) return p.naam.trim();
  if (p.ar) return arNaam(p.ar, stand?.cijfers.partijen);
  if (p.zonder_graphic) {
    if (p.stoelbeeld?.label?.trim()) return p.stoelbeeld.label.trim();
    if (p.stoelbeeld) return "Stoelbeeld";
    return p.standpunt ? `Camera ${p.standpunt}` : `Preset ${nummerTekst(p)}`;
  }
  const tekst = graphicTekst(p.graphic).trim();
  return tekst || sjabloonNaam(p.graphic, stand?.sjablonen);
}

export interface PresetStatus {
  klaar: boolean;
  live: boolean;
  wasLiveOm: number | null;
}

function ongewijzigd(g: { id: number; versie: number } | null | undefined, als: number | undefined): boolean {
  return als !== undefined && !!g && g.id === als && g.versie === als;
}

export function statusVan(p: Preset, s: Stand): PresetStatus {
  if (p.ar) {
    const camera = p.standpunt;
    const klaar = !!s.klaar_ar && gelijkAr(s.klaar_ar, p.ar) && (!camera || s.camera.klaar_standpunt === camera);
    return { klaar, live: gelijkAr(liveAr(s), p.ar) && (!camera || s.camera.standpunt === camera), wasLiveOm: null };
  }
  if (p.zonder_graphic) {
    // elke laag van de Preset moet kloppen: twee Kaart-presets delen vaak hetzelfde Standpunt
    const stoelIn = (nu: Stand["klaar_stoelbeeld"]) => !p.stoelbeeld || diepGelijk(nu, p.stoelbeeld);
    const kaartIn = (nu: Stand["klaar_kaartbeeld"]) => !p.kaartbeeld || diepGelijk(nu, p.kaartbeeld);
    const kleurt = !!p.stoelbeeld || !!p.kaartbeeld;
    return {
      klaar:
        !s.klaar &&
        (kleurt || !!p.standpunt) &&
        stoelIn(s.klaar_stoelbeeld) &&
        kaartIn(s.klaar_kaartbeeld) &&
        (!p.standpunt || p.standpunt === "blijf" || s.camera.klaar_standpunt === p.standpunt),
      // het Kaartbeeld blijft bewaard als de camera weg is van de Kaart, maar dan is het niet live
      live: kleurt && (!p.kaartbeeld || wereldVan(s, s.camera.standpunt) === "Kaart") && stoelIn(s.ether_stoelbeeld) && kaartIn(s.ether_kaartbeeld),
      wasLiveOm: p.laatst_live_ms ?? null,
    };
  }
  return {
    klaar: ongewijzigd(s.klaar, p.klaargezet_als),
    live: ongewijzigd(s.ether, p.getoond_als),
    wasLiveOm: p.laatst_live_ms ?? null,
  };
}

/** Favorieten staan op het scherm waar ze bij horen: beelden in de studio op AR, al het andere op Uitzending. */
export function hoortBij(kant: "uitzending" | "ar", p: Preset): boolean {
  return !!p.ar === (kant === "ar");
}

/** AR-beelden tellen vanaf hier, zodat AR eigen cijfertoetsen heeft. Gelijk aan `AR_VANAF` in crates/gedeeld/src/presets.rs. */
const AR_VANAF = 1000;

/** Het nummer van de Preset op deze plek van dit scherm. */
export const nummerOp = (kant: "uitzending" | "ar", plek: number): number => (kant === "ar" ? AR_VANAF + plek : plek);

/** De plek op het eigen scherm: 1 tot en met 9 zijn ook de cijfertoetsen daar. */
export const plekVan = (p: Pick<Preset, "nummer">): number => (p.nummer > AR_VANAF ? p.nummer - AR_VANAF : p.nummer);

/** Het nummer waar Presets van beide schermen door elkaar staan. */
export const nummerTekst = (p: Pick<Preset, "nummer">): string => `${p.nummer > AR_VANAF ? "AR " : ""}${plekVan(p)}`;

export function filterPresets(lijst: Preset[], groep: Groep | null, opTablet: boolean): Preset[] {
  return lijst.filter((p) => (groep === null || groepVanPreset(p) === groep) && (!opTablet || p.op_tablet));
}

export function bewaardAls(lijst: Preset[], graphic: Graphic, standpunt: string | undefined): number | null {
  return lijst.find((p) => !p.zonder_graphic && diepGelijk(p.graphic, graphic) && (p.standpunt ?? null) === (standpunt ?? null))?.nummer ?? null;
}

/** Wat een Preset klaarzet, voor een Opdracht die hem opnieuw bewaart (hernoemen, dupliceren,
 *  terugzetten na wissen). Laat je een veld weg, dan wist de server het in de Preset. */
export function presetInhoud(p: Preset): Pick<Preset, "standpunt" | "stoelbeeld" | "kaartbeeld" | "ar" | "nieuwste_cijfers" | "overgang" | "overvloei_ms"> & { graphic: Graphic | undefined } {
  return {
    graphic: p.zonder_graphic ? undefined : p.graphic,
    standpunt: p.standpunt,
    stoelbeeld: p.stoelbeeld,
    kaartbeeld: p.kaartbeeld,
    ar: p.ar,
    nieuwste_cijfers: p.nieuwste_cijfers,
    overgang: p.overgang,
    overvloei_ms: p.overvloei_ms,
  };
}
