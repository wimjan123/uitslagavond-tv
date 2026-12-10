// De Kaart in Provinciale Staten: welke wereld (Zaal of Kaart) een camera toont, de middelste laag
// (Stoelen of Kaartbeeld) op de monitoren, de Fade-aanduiding bij een wereldwissel en de namen van
// de vier kleurmodi van het Kaartbeeld.
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Kaartmodus } from "../typen/Kaartmodus";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Stand } from "../typen/Stand";
import type { Wereld } from "../typen/Wereld";

export const BLIJF = "blijf";
export const NEDERLAND = "kaart-NL";
export const NEDERLAND_PANEEL = "kaart-NL-paneel";

export const KAARTMODI: readonly { id: Kaartmodus; naam: string; metPartij: boolean }[] = [
  { id: "GrootstePartij", naam: "Grootste partij", metPartij: false },
  { id: "Partijsterkte", naam: "Sterkte partij", metPartij: true },
  { id: "WinstEnVerlies", naam: "Winst en verlies", metPartij: true },
  { id: "Binnen", naam: "Binnen", metPartij: false },
];

type Camerastand = Pick<Stand, "standpunten" | "cameraritten" | "camera">;

/** De wereld van een Standpunt of Camerarit; onbekend of `blijf` is de wereld van Live. */
export function wereldVan(stand: Camerastand, letter: string | null | undefined): Wereld {
  const l = !letter || letter === BLIJF ? stand.camera.standpunt : letter;
  const sp = stand.standpunten.find((p) => p.letter === l);
  if (sp) return sp.wereld ?? "Zaal";
  const rit = stand.cameraritten.find((r) => r.letter === l);
  return rit?.wereld ?? "Zaal";
}

/** De opgetilde Provincie van een Kaart-Standpunt. */
export function provincieVan(stand: Pick<Stand, "standpunten">, letter: string | null | undefined): Onderdeel | null {
  return stand.standpunten.find((p) => p.letter === letter)?.provincie ?? null;
}

/** Het vaste Kaart-Standpunt van een Provincie. */
export function provinciesleutel(provincie: Onderdeel): string {
  return `kaart-${provincie}`;
}

/** De middelste laagchip: Stoelen bij de Zaal, Kaartbeeld bij de Kaart. */
export function middelsteLaag(stand: Camerastand, letter: string | null | undefined): "Stoelen" | "Kaartbeeld" {
  return wereldVan(stand, letter) === "Kaart" ? "Kaartbeeld" : "Stoelen";
}

/** De naam van een Kaartbeeld op de laagchip en in een Preset. */
export function kaartbeeldNaam(kb: Kaartbeeld, partijen: readonly { sleutel: string; kort: string }[]): string {
  if (kb.label?.trim()) return kb.label.trim();
  const modus = KAARTMODI.find((m) => m.id === kb.modus)?.naam ?? kb.modus;
  if (!kb.partij) return modus;
  const kort = partijen.find((p) => p.sleutel === kb.partij)?.kort || kb.partij;
  if (kb.modus === "Partijsterkte") return `Sterkte ${kort}`;
  return `${modus} ${kort}${kb.vergelijk_jaar ? ` sinds ${kb.vergelijk_jaar}` : ""}`;
}

/** Of een Kaartbeeld compleet is: Sterkte en Winst en verlies hebben een Partij nodig. */
export function kaartbeeldCompleet(kb: Kaartbeeld): boolean {
  return !KAARTMODI.find((m) => m.id === kb.modus)?.metPartij || !!kb.partij;
}

/**
 * Of Take straks van wereld wisselt terwijl de overgang op Bewegen staat: de server vloeit dan
 * automatisch over (Fade). Knippen en een gekozen Fade blijven zichzelf.
 */
export function takeWordtFade(stand: Camerastand, klaarLetter: string | null | undefined): boolean {
  if ((stand.camera.overgang ?? "Bewegen") !== "Bewegen") return false;
  if (!klaarLetter || klaarLetter === BLIJF) return false;
  return wereldVan(stand, klaarLetter) !== wereldVan(stand, stand.camera.standpunt);
}

/** Hoe lang de Take-knop de automatische Fade meldt. */
export const FADE_MELDING_MS = 2500;

/**
 * Of er sinds de vorige Stand een nieuwe wereldwissel met automatische Fade was. Bij de eerste
 * Stand (vorige onbekend) niet: dat is geen wissel die de Regie net deed.
 */
export function nieuweWereldwissel(vorige: number | undefined, nu: number | undefined): boolean {
  return vorige !== undefined && nu !== undefined && nu > vorige;
}
