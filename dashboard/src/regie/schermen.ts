// De schermen van het dashboard: Uitzending en AR voor de regie, Redactie voor de cijfers en
// Voorbereiden met al het gereedschap. Elk scherm heeft een eigen adres, zodat een laptop er
// altijd mee opent. Er zijn geen rollen: iedereen kan overal heen.
import { nummerOp } from "../presets/presets.ts";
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
 * Wat een sneltoets in dit scherm doet, of `null`. Uitzending en AR kennen alleen toetsen die er als knop staan: een
 * verkeerde letter mag de camera van Live niet verplaatsen. Een cijfer kiest de favoriet op die plek van het scherm.
 * In Redactie werkt er geen enkele.
 */
export function actieIn(scherm: Scherm, actie: Actie): Actie | null {
  if (scherm === "voorbereiden") return actie;
  if (scherm === "redactie") return null;
  if (typeof actie === "object") return actie.soort === "Preset" ? { ...actie, nummer: nummerOp(scherm, actie.nummer) } : null;
  return ["Toon", "UitBeeld", "Bijwerken", "Herstel", "WisselVolledig"].includes(actie) ? actie : null;
}
