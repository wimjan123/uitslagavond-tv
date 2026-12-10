// De Videowand-lade in Regie (#74): de pil rechts in de transportbalk en wat de lade toont. De wand
// heeft een eigen onderdeel in de Stand (ADR 0001); de Regie kijkt mee, kiest Kaart of
// Meerderheid, stuurt Preview naar de wand en vergrendelt de aanraking.
import { onderdelen } from "../cijfers/onderdelen.ts";
import type { Opdracht } from "../typen/Opdracht";
import type { Stand } from "../typen/Stand";
import type { Videowand } from "../typen/Videowand";
import type { Wandstand } from "../typen/Wandstand";
import { NEDERLAND, kaartbeeldNaam, provincieVan, wereldVan } from "./kaart.ts";
import type { Renderermelding } from "./systeem.ts";

/** De standaard zoals de server hem heeft voor een Stand zonder `videowand`. */
export const GEEN_VIDEOWAND: Videowand = {
  stand: "Kaart",
  standpunt: NEDERLAND,
  kaartbeeld: { modus: "GrootstePartij", legenda: true, labels: true },
  aanraking_vergrendeld: false,
  sinds: 0,
};

export const WANDSTANDEN: readonly { id: Wandstand; naam: string }[] = [
  { id: "Kaart", naam: "Kaart" },
  { id: "Meerderheid", naam: "Meerderheid" },
];

type Wandbron = Pick<Stand, "uitzendmodus" | "videowand" | "standpunten" | "cijfers" | "kabinet">;

export interface Videowandstatus {
  /** De pil staat alleen in Provinciale Staten in de transportbalk. */
  zichtbaar: boolean;
  /** Een Videowand-renderer is verbonden; met zijn machines. */
  verbonden: boolean;
  machines: string[];
  /** Een Videowand-renderer met een andere versie is geweigerd. */
  geweigerd: boolean;
  vergrendeld: boolean;
  stand: Wandstand;
  /** Wat de wand nu toont, kort: "Kaart · Utrecht · Grootste partij". */
  samenvatting: string;
  /** De stip: groen verbonden, amber zonder wand, rood bij een geweigerde versie. */
  stip: "ok" | "warn" | "live";
}

export function videowand(stand: Pick<Stand, "videowand"> | undefined): Videowand {
  return stand?.videowand ?? GEEN_VIDEOWAND;
}

export function videowandStatus(stand: Wandbron | undefined, r: Renderermelding): Videowandstatus {
  const w = videowand(stand);
  const machines = r.verbonden.filter((m) => m.rol === "Videowand").map((m) => m.machine);
  const geweigerd = r.geweigerd.some((m) => m.rol === "Videowand");
  const verbonden = machines.length > 0;
  return {
    zichtbaar: stand?.uitzendmodus === "ProvincialeStaten",
    verbonden,
    machines,
    geweigerd,
    vergrendeld: w.aanraking_vergrendeld,
    stand: w.stand,
    samenvatting: stand ? samenvatting(stand, w) : "",
    stip: geweigerd ? "live" : verbonden ? "ok" : "warn",
  };
}

function samenvatting(stand: Wandbron, w: Videowand): string {
  if (w.stand === "Meerderheid") {
    const n = (w.partijen ?? stand.kabinet ?? []).length;
    return `Meerderheid · ${w.partijen ? `${n} ${n === 1 ? "partij" : "partijen"}` : "Kabinet"}`;
  }
  const o = provincieVan(stand, w.standpunt);
  const waar = o ? onderdelen[o].naam : "Heel Nederland";
  return `Kaart · ${waar} · ${kaartbeeldNaam(w.kaartbeeld, stand.cijfers.partijen)}`;
}

/** Of `Stuur Preview naar Videowand` iets heeft om te sturen (zoals de server beslist): een
 * Meerderheidsgraphic, een Kaart-Standpunt (los of van de klaargezette Graphic) of een Kaartbeeld. */
export function kanStuurPreview(stand: Pick<Stand, "uitzendmodus" | "klaar" | "klaar_kaartbeeld" | "standpunten" | "cameraritten" | "camera" | "cijfers"> | undefined): boolean {
  if (!stand || stand.uitzendmodus !== "ProvincialeStaten") return false;
  const g = stand.klaar?.graphic;
  if (g && (g.sjabloon === "Coalitie" || g.sjabloon === "Coalitiebalk")) return true;
  const kaart = (l: string | null | undefined) => !!l && stand.standpunten.some((s) => s.letter === l && s.wereld === "Kaart");
  if (kaart(stand.camera.klaar_standpunt)) return true;
  const letter = klaarLetter(stand);
  if (letter && wereldVan(stand, letter) === "Kaart") return true;
  return !!stand.klaar_kaartbeeld;
}

/** Het Standpunt van de klaargezette Graphic: eigen keuze, anders de Provincie van haar set. */
function klaarLetter(stand: Pick<Stand, "klaar" | "cijfers">): string | null {
  const k = stand.klaar;
  if (!k) return null;
  if (k.standpunt) return k.standpunt;
  const g = k.graphic;
  const set = "set" in g && g.set ? stand.cijfers.sets.find((s) => s.id === g.set) : undefined;
  return set?.onderdeel?.startsWith("PV") ? `kaart-${set.onderdeel}` : null;
}

export const zetStand = (stand: Wandstand): Opdracht => ({ soort: "ZetVideowandStand", stand });
export const vergrendel = (aan: boolean): Opdracht => ({ soort: "VergrendelVideowand", aan });
export const STUUR_PREVIEW: Opdracht = { soort: "StuurPreviewNaarVideowand" };
