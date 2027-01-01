// AR in de virtuele studio (Uitzendmodus Provinciale Staten): wat er op het paneel op de studiotafel
// staat, en vanaf welke studiocamera je het ziet.
import type { Arbeeld } from "../typen/Arbeeld";
import type { RendererOpMachine } from "../typen/RendererOpMachine";
import type { Stand } from "../typen/Stand";
import type { Standpunt } from "../typen/Standpunt";
import type { Studiobeweging } from "../typen/Studiobeweging";
import type { Studiotempo } from "../typen/Studiotempo";
import { diepGelijk } from "../gelijk.ts";
import { onderdelen } from "../cijfers/onderdelen.ts";
import { wereldVan } from "./kaart.ts";

const kortVan = (partijen: readonly { sleutel: string; kort: string }[] | undefined, sleutel: string) =>
  partijen?.find((p) => p.sleutel === sleutel)?.kort || sleutel;

export function arNaam(ar: Arbeeld, partijen?: readonly { sleutel: string; kort: string }[]): string {
  switch (ar.soort) {
    case "Zetellijn":
      return "Koplopers per provincie";
    case "ZetellijnEersteKamer":
      return "Eerste Kamer per partij";
    case "ZetellijnProvincie":
      return `Statenzetels ${onderdelen[ar.provincie].naam}`;
    case "ZetellijnKabinet":
      return "Zetellijn kabinet";
    case "ZetellijnMet":
      return `Zetellijn kabinet met ${kortVan(partijen, ar.partij)}`;
    case "Leeg":
      return "Studio zonder AR";
    case "Nederland":
      return "AR: Nederland";
    case "Provincie":
      return `AR: ${onderdelen[ar.provincie].naam}`;
    case "ProvincieVerschil":
      return `AR: ${onderdelen[ar.provincie].naam}, winst en verlies`;
    case "Partijsterkte":
      return `AR: sterkte ${kortVan(partijen, ar.partij)}`;
    case "Partijverschil":
      return `AR: winst en verlies ${kortVan(partijen, ar.partij)}`;
    case "Binnen":
      return "AR: voortgang telling";
    case "EersteKamerZaal":
      return "AR: zetelverdeling Eerste Kamer";
    case "EersteKamerStaven":
      return "AR: Eerste Kamer in staven";
    case "Kabinet":
      return "AR: kabinetsmeerderheid";
    case "KabinetMet":
      return `AR: kabinet met ${kortVan(partijen, ar.partij)}`;
  }
}

export const gelijkAr = (a: Arbeeld | undefined, b: Arbeeld | undefined): boolean => diepGelijk(a, b);

/** Of er land op het paneel staat, dat naar volledig beeld kan vliegen (gelijk aan `Arbeeld::kaartbeeld`). */
const heeftLand = (ar: Arbeeld | undefined): boolean =>
  !ar || !["EersteKamerZaal", "EersteKamerStaven", "Kabinet", "KabinetMet"].includes(ar.soort);

/** Wat Live nu in de studio toont; buiten de studio niets. */
export function liveAr(stand: Pick<Stand, "ether_ar" | "camera" | "standpunten" | "cameraritten">): Arbeeld | undefined {
  if (wereldVan(stand, stand.camera.standpunt) !== "Studio") return undefined;
  return stand.ether_ar ?? { soort: "Leeg" };
}

export const studiocameras = (stand: Pick<Stand, "standpunten">): Standpunt[] =>
  stand.standpunten.filter((s) => s.wereld === "Studio");

/** Wat een vaste studiocamera doet zolang hij in beeld is. */
export const STUDIOBEWEGINGEN: readonly { beweging: Studiobeweging; naam: string; uitleg: string }[] = [
  { beweging: "Stil", naam: "Stil", uitleg: "De camera blijft staan in het kader dat hij nu heeft" },
  { beweging: "In", naam: "Langzaam in", uitleg: "Zoomt heel langzaam in en blijft daarna staan" },
  { beweging: "Uit", naam: "Langzaam uit", uitleg: "Zoomt heel langzaam uit en blijft daarna staan" },
];

export const STUDIOTEMPOS: readonly { tempo: Studiotempo; naam: string }[] = [
  { tempo: "Rustig", naam: "Rustig" },
  { tempo: "Gewoon", naam: "Gewoon" },
  { tempo: "Vlot", naam: "Vlot" },
];

/** `true` voor volledig beeld, `false` voor terug en `null` als de knop niet beschikbaar is.
 * De Zetellijn blijft op dezelfde camera in de studio, ook in volledig beeld. */
export function kanVolledig(stand: Pick<Stand, "studio" | "ether_ar" | "zetellijn_volledig" | "camera" | "standpunten" | "cameraritten">): boolean | null {
  if (!stand.studio) return null;
  const wereld = wereldVan(stand, stand.camera.standpunt);
  if (wereld === "Studio" && stand.ether_ar?.soort.startsWith("Zetellijn")) {
    if (!stand.studio.ledwand || feedVan(stand.camera.standpunt) !== null) return null;
    return !stand.zetellijn_volledig;
  }
  return wereld === "Studio" ? (heeftLand(stand.ether_ar) ? true : null) : wereld === "Kaart" ? false : null;
}

/** Het nummer van een camera met bewegend beeld, die de Renderer op beeld volgt. */
export function feedVan(letter: string | null | undefined): number | null {
  const m = letter?.match(/^camera-(\d+)$/);
  return m ? Number(m[1]) : null;
}

export interface Trackingtekst {
  tekst: string;
  soort: "goed" | "let-op" | "fout";
}

/** Hoe goed de Renderers de camera van Live volgen; `null` zonder camera met bewegend beeld. De
 * Live-renderer telt, en anders die van het voorbeeld in het dashboard. */
export function trackingLive(stand: Pick<Stand, "camera">, verbonden: readonly RendererOpMachine[]): Trackingtekst | null {
  const camera = feedVan(stand.camera.standpunt);
  if (camera === null) return null;
  const melding = (["Ether", "Reserve", "Voorbeeld"] as const)
    .map((rol) => verbonden.find((r) => r.rol === rol && r.tracking?.camera === camera)?.tracking)
    .find((t) => t);
  if (!melding) return { tekst: "Tracking start", soort: "let-op" };
  if (melding.stand === "Vast") return { tekst: `Tracking vast, ${melding.punten} punten`, soort: "goed" };
  if (melding.stand === "Onzeker") return { tekst: "Tracking onzeker", soort: "let-op" };
  return { tekst: "Camera kwijt, het paneel is weg", soort: "fout" };
}

/** De studiocamera die Take kiest: de klaargezette, anders die van Live. */
export function studiocamera(stand: Pick<Stand, "camera" | "standpunten" | "cameraritten">): string | undefined {
  return [stand.camera.klaar_standpunt, stand.camera.standpunt].find((l) => !!l && wereldVan(stand, l) === "Studio") ?? undefined;
}
