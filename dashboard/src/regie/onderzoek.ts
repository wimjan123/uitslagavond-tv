import type { Onderzoek } from "../typen/Onderzoek";

// Houd een ongeldig bestand bij de bestandskiezer. De server controleert de inhoud
// opnieuw en beslist welke analyses bij de ingelezen partijen beschikbaar zijn.
export function leesOnderzoek(tekst: string): Onderzoek {
  const invoer = JSON.parse(tekst);
  const naam = (v: unknown) => typeof v === "string" && v.trim().length > 0;
  if (
    !invoer ||
    ![invoer.van, invoer.naar, invoer.bron, invoer.methode, invoer.eenheid, invoer.datum].every(naam) ||
    typeof invoer.volledig !== "boolean" ||
    !Array.isArray(invoer.stromen) ||
    !invoer.stromen.every(
      (r: unknown) =>
        Array.isArray(r) &&
        r.length === 3 &&
        naam(r[0]) &&
        naam(r[1]) &&
        Number.isInteger(r[2]) &&
        r[2] >= 0 &&
        r[2] <= 0xffffffff,
    )
  ) {
    throw Error("Controleer de bron, verkiezingen en aantallen in het onderzoek.");
  }
  const posities = invoer.posities ?? {};
  const assen = invoer.assen ?? null;
  if (
    (assen !== null && (!Array.isArray(assen) || assen.length !== 2 || !assen.every(naam))) ||
    typeof posities !== "object" ||
    Array.isArray(posities) ||
    !Object.values(posities).every(
      (r) => Array.isArray(r) && r.length === 2 && r.every((v) => Number.isInteger(v) && Math.abs(v) <= 100),
    )
  ) {
    throw Error("Controleer de twee assen en de coördinaten van de partijen.");
  }
  return { ...invoer, assen, posities };
}
