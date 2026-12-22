// AR in de virtuele studio (Uitzendmodus Provinciale Staten): wat er op het paneel op de studiotafel
// staat, en vanaf welke studiocamera je het ziet.
import type { Arbeeld } from "../typen/Arbeeld";
import type { Stand } from "../typen/Stand";
import type { Standpunt } from "../typen/Standpunt";
import { onderdelen } from "../cijfers/onderdelen.ts";
import { wereldVan } from "./kaart.ts";

export const arNaam = (ar: Arbeeld): string =>
  ar.soort === "Leeg" ? "Studio zonder AR" : ar.soort === "Nederland" ? "AR: Nederland" : `AR: ${onderdelen[ar.provincie].naam}`;

export const gelijkAr = (a: Arbeeld | undefined, b: Arbeeld | undefined): boolean =>
  (a?.soort === "Provincie" ? a.provincie : a?.soort) === (b?.soort === "Provincie" ? b.provincie : b?.soort);

/** Wat Live nu in de studio toont; buiten de studio niets. */
export function liveAr(stand: Pick<Stand, "ether_ar" | "camera" | "standpunten" | "cameraritten">): Arbeeld | undefined {
  if (wereldVan(stand, stand.camera.standpunt) !== "Studio") return undefined;
  return stand.ether_ar ?? { soort: "Leeg" };
}

export const studiocameras = (stand: Pick<Stand, "standpunten">): Standpunt[] =>
  stand.standpunten.filter((s) => s.wereld === "Studio");

/** De studiocamera die Take kiest: de klaargezette, anders die van Live. */
export function studiocamera(stand: Pick<Stand, "camera" | "standpunten" | "cameraritten">): string | undefined {
  return [stand.camera.klaar_standpunt, stand.camera.standpunt].find((l) => !!l && wereldVan(stand, l) === "Studio") ?? undefined;
}
