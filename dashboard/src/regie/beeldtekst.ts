// Wat er op Volgende en Live staat, in woorden: de naam van de Preset of de Graphic, met eronder
// wat de camera, de Stoelen en de Kaart doen.
import { presetTitel, statusVan } from "../presets/presets.ts";
import type { Stand } from "../typen/Stand";
import { arNaam } from "./ar.ts";
import { ietsKlaar, leesLagen } from "./lagen.ts";
import type { Beeld, Laag } from "./lagen.ts";

export interface Beeldtekst {
  titel: string;
  onder: string;
}

type Titel = string | null | undefined | false;

function tekst(titels: Titel[]): Beeldtekst | null {
  const [titel, ...rest] = [...new Set(titels.filter((t): t is string => !!t))];
  return titel ? { titel, onder: rest.join(" · ") } : null;
}

/** Een Graphic over een Provincie heet naar die Provincie, want daar zoekt de Regie op. */
const graphicTitels = ({ graphic: g }: Beeld): Titel[] => (g ? [g.provincie, g.sjabloon, g.tekst] : []);

/** De kleuren die bij de Graphic horen, noemt haar naam al. */
const los = (laag: Laag | null, soort: "Kaart" | "Stoelen"): Titel => laag && !laag.vanGraphic && `${soort}: ${laag.naam}`;

const ZONDER_AR = arNaam({ soort: "Leeg" });

/** Wat Take live zet, of `null` als er niets klaarstaat. */
export function volgendeTekst(stand: Stand): Beeldtekst | null {
  if (!ietsKlaar(stand)) return null;
  const { volgende, verandert } = leesLagen(stand);
  const nieuw = (l: (typeof verandert)[number]) => verandert.includes(l);
  const preset = stand.presets.find((p) => statusVan(p, stand).klaar);
  const plek = nieuw("camera") && volgende.camera.plek;
  const regels = tekst([
    preset && presetTitel(preset, stand),
    ...(nieuw("graphic") ? graphicTitels(volgende) : []),
    (nieuw("ar") || nieuw("camera")) && volgende.wereld === "Studio" && !volgende.ar && ZONDER_AR,
    nieuw("ar") && volgende.ar?.naam,
    nieuw("kaartbeeld") && los(volgende.kaartbeeld, "Kaart"),
    nieuw("stoelen") && (volgende.stoelen ? los(volgende.stoelen, "Stoelen") : "Stoelen zonder kleur"),
  ]);
  if (!plek || regels?.titel === plek) return regels;
  if (!regels) return { titel: plek, onder: "Alleen de camera" };
  return { ...regels, onder: [regels.onder, `Camera: ${plek}`].filter(Boolean).join(" · ") };
}

/** Wat er nu live is, of `null` als alleen de Zaal of de Kaart te zien is. */
export function liveTekst(stand: Stand): Beeldtekst | null {
  const { live } = leesLagen(stand);
  const preset = stand.presets.find((p) => statusVan(p, stand).live);
  const inStudio = live.wereld === "Studio";
  return tekst([
    preset && presetTitel(preset, stand),
    ...graphicTitels(live),
    inStudio && (live.ar?.naam ?? ZONDER_AR),
    inStudio && live.camera.plek,
    live.kaartbeeld?.inBeeld && los(live.kaartbeeld, "Kaart"),
    live.stoelen?.inBeeld && los(live.stoelen, "Stoelen"),
  ]);
}
