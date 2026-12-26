// De schermen van het dashboard: Uitzending en AR voor de regie, Redactie voor de cijfers en
// Voorbereiden met al het gereedschap. Elk scherm heeft een eigen adres, zodat een laptop er
// altijd mee opent. Er zijn geen rollen: iedereen kan overal heen.
import { hoortBij } from "../presets/presets.ts";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Actie } from "./toetsen.ts";

export type Scherm = "uitzending" | "ar" | "redactie" | "voorbereiden";

export const SCHERMEN: readonly { id: Scherm; naam: string; uitleg: string }[] = [
  { id: "uitzending", naam: "Uitzending", uitleg: "Presets klaarzetten en live zetten" },
  { id: "ar", naam: "AR", uitleg: "Beelden op de tafel in de studio" },
  { id: "redactie", naam: "Redactie", uitleg: "Cijfers invullen en controleren" },
  { id: "voorbereiden", naam: "Voorbereiden", uitleg: "Presets maken, camera, vormgeving en alle andere instellingen" },
];

/** AR is er alleen in Provinciale Staten met een geladen studio. */
export function zichtbareSchermen(stand: Pick<Stand, "uitzendmodus" | "studio"> | undefined) {
  const ar = stand?.uitzendmodus === "ProvincialeStaten" && !!stand.studio;
  return SCHERMEN.filter((s) => s.id !== "ar" || ar);
}

/** Het scherm bij een adres zoals `/redactie`, of `null` bij een ander adres. */
export function schermVanPad(pad: string): Scherm | null {
  const naam = pad.replace(/^\/+|\/+$/g, "");
  return SCHERMEN.find((s) => s.id === naam)?.id ?? null;
}

/**
 * Of een sneltoets in dit scherm werkt. Uitzending en AR kennen alleen toetsen die er als knop staan: een
 * verkeerde letter mag de camera van Live niet verplaatsen. Een cijfer werkt alleen voor een favoriet die op dat
 * scherm staat. In Redactie werkt er geen enkele.
 */
export function toetsWerktIn(scherm: Scherm, actie: Actie, presets: Preset[] = []): boolean {
  if (scherm === "voorbereiden") return true;
  if (scherm === "redactie") return false;
  if (typeof actie === "object") {
    if (actie.soort !== "Preset") return false;
    const preset = presets.find((p) => p.nummer === actie.nummer);
    return !preset || hoortBij(scherm, preset);
  }
  return ["Toon", "UitBeeld", "Bijwerken", "Herstel", "WisselVolledig"].includes(actie);
}
