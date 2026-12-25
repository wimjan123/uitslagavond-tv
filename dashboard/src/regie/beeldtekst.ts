// Wat er op Volgende en Live staat, in woorden: de naam van de Preset of de Graphic, met eronder
// wat de camera, de Stoelen en de Kaart doen.
import { graphicTekst, sjabloonNaam, takeStandpunt } from "../graphic.ts";
import { presetTitel, statusVan } from "../presets/presets.ts";
import type { Graphic } from "../typen/Graphic";
import type { Stand } from "../typen/Stand";
import { BOVEN_HET_PANEEL, BOVEN_HET_PANEEL_NAAM, gerichteBewegingNaam, isGerichteRit } from "./camerarit.ts";
import { arNaam, liveAr } from "./ar.ts";
import { BLIJF, kaartbeeldNaam, wereldVan } from "./kaart.ts";
import { onderdelen } from "../cijfers/onderdelen.ts";
import { provincieVanGraphic } from "./provinciebalk.ts";
import { heeftIetsKlaar, klaarStaatInBeeld } from "./take.ts";

export function cameraNaam(stand: Stand, letter: string | undefined): { naam: string; isRit: boolean; letter: string } {
  const l = letter || stand.camera.standpunt;
  if (l === BLIJF) return { naam: "Camera loopt door", isRit: false, letter: l };
  if (l === BOVEN_HET_PANEEL) return { naam: BOVEN_HET_PANEEL_NAAM, isRit: false, letter: l };
  const gericht = gerichteBewegingNaam(l, stand.zaalplattegrond);
  if (gericht) return { naam: gericht, isRit: isGerichteRit(l), letter: l };
  const sp = stand.standpunten.find((p) => p.letter === l);
  // de Standpunten op de Kaart hebben geen toets, alleen een code die niemand iets zegt
  if (sp) return { naam: [sp.toets ?? (sp.letter.length === 1 && sp.letter), sp.naam].filter(Boolean).join(" · "), isRit: false, letter: l };
  const rit = stand.cameraritten.find((r) => r.letter === l);
  if (rit) return { naam: `${rit.toets ?? rit.letter} · ${rit.naam}`, isRit: true, letter: l };
  return { naam: l, isRit: false, letter: l };
}

/** De naam van een Standpunt of Camerarit zonder zijn toets. */
export function plekNaam(stand: Stand, letter: string): string {
  return [...stand.standpunten, ...stand.cameraritten].find((p) => p.letter === letter)?.naam ?? cameraNaam(stand, letter).naam;
}

/** Een Graphic over een Provincie heet naar die Provincie, want daar zoekt de Regie op. */
function graphicTitels(stand: Stand, g: Graphic | null | undefined): (string | null)[] {
  if (!g) return [];
  const provincie = provincieVanGraphic(g, stand.cijfers);
  return [provincie && onderdelen[provincie].naam, sjabloonNaam(g, stand.sjablonen), graphicTekst(g)];
}

export interface Beeldtekst {
  titel: string;
  onder: string;
}

function tekst(titels: (string | null | undefined | false)[]): Beeldtekst | null {
  const [titel, ...rest] = [...new Set(titels.filter((t): t is string => !!t))];
  return titel ? { titel, onder: rest.join(" · ") } : null;
}

/** Wat Take live zet, of `null` als er niets klaarstaat. */
export function volgendeTekst(stand: Stand): Beeldtekst | null {
  if (!heeftIetsKlaar(stand)) return null;
  const preset = stand.presets.find((p) => statusVan(p, stand).klaar);
  const graphic = stand.klaar && !klaarStaatInBeeld(stand) ? stand.klaar.graphic : null;
  const plek = takeStandpunt(stand);
  const stoelen = stand.klaar_stoelbeeld;
  const plekTekst = plek !== BLIJF && plek !== stand.camera.standpunt && plekNaam(stand, plek);
  const regels = tekst([
    preset && presetTitel(preset, stand),
    ...graphicTitels(stand, graphic),
    stand.klaar_ar && arNaam(stand.klaar_ar, stand.cijfers.partijen),
    stand.klaar_kaartbeeld && `Kaart: ${kaartbeeldNaam(stand.klaar_kaartbeeld, stand.cijfers.partijen)}`,
    stoelen && (stoelen.bron.soort === "Uit" ? "Stoelen zonder kleur" : `Stoelen: ${stoelen.label?.trim() || "gekleurd"}`),
  ]);
  if (!plekTekst || regels?.titel === plekTekst) return regels;
  if (!regels) return { titel: plekTekst, onder: "Alleen de camera" };
  return { ...regels, onder: [regels.onder, `Camera: ${plekTekst}`].filter(Boolean).join(" · ") };
}

/** Wat er nu live is, of `null` als alleen de Zaal of de Kaart te zien is. */
export function liveTekst(stand: Stand): Beeldtekst | null {
  const preset = stand.presets.find((p) => statusVan(p, stand).live);
  const graphic = stand.ether?.graphic;
  const ar = liveAr(stand);
  const opKaart = !stand.camera.vrij && wereldVan(stand, stand.camera.standpunt) === "Kaart";
  return tekst([
    preset && presetTitel(preset, stand),
    ...graphicTitels(stand, graphic),
    ar && arNaam(ar, stand.cijfers.partijen),
    ar && plekNaam(stand, stand.camera.standpunt),
    opKaart && stand.ether_kaartbeeld && `Kaart: ${kaartbeeldNaam(stand.ether_kaartbeeld, stand.cijfers.partijen)}`,
    !opKaart && !ar && stand.stoelkleuren.length > 0 && !graphic && "Gekleurde stoelen",
  ]);
}

/** Of er iets live is dat Alles uit weghaalt. */
export function ietsLive(stand: Stand): boolean {
  return !!stand.ether || stand.stoelkleuren.length > 0 || !!stand.ether_kaartbeeld || !!stand.ether_ar;
}
