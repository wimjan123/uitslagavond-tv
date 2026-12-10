// De schets van een Graphic op een Provincie: die staat over de Kaart (#70), dus de schets toont
// de Kaart met de opgetilde Provincie in plaats van de Stoelen van de Zaal.
import { provincieVanGraphic } from "../regie/provinciebalk.ts";
import type { Graphic } from "../typen/Graphic";
import type { Onderdeel } from "../typen/Onderdeel";

/** De Provincie waarop de Graphic staat, uit haar eigen cijfers; `null` in de Zaal. */
export function schetsProvincie(g: Graphic): Onderdeel | null {
  return provincieVanGraphic(g, { sets: [] });
}
