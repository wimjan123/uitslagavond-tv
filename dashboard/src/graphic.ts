// Namen en tijden van Graphics, zoals het dashboard ze toont.
import type { BewerktSjabloon } from "./typen/BewerktSjabloon";
import type { Duidingsoort } from "./typen/Duidingsoort";
import type { Graphic } from "./typen/Graphic";
import type { Stand } from "./typen/Stand";
import type { Stemmingsuitslag } from "./typen/Stemmingsuitslag";
import { diepGelijk } from "./gelijk.ts";
import { coalitieTekst } from "./coalitie/coalitie.ts";
import { provincieVanGraphic } from "./regie/provinciebalk.ts";
import { hoogsteSet, provincies, setsIn } from "./cijfers/onderdelen.ts";
import { geldendSjabloon } from "./vormgeving/sjablonen.ts";
import type { Onderdeel } from "./typen/Onderdeel";
import type { Cijfers } from "./typen/Cijfers";

/** De uitleg bij de prognose van de Eerste Kamer (gelijk aan `Duidingsoort` op de server). */
export const DUIDINGEN: Record<Duidingsoort, { naam: string; sjabloon: string; uitleg: string }> = {
  LaatsteZetel: { naam: "De laatste zetel", sjabloon: "laatste-zetel", uitleg: "Wie hem net krijgt en wie net niet" },
  KabinetPlusEen: { naam: "Kabinet plus één partij", sjabloon: "kabinet-plus-een", uitleg: "Met wie haalt het kabinet 38" },
  Provinciegewicht: { naam: "Zo zwaar telt elke provincie", sjabloon: "provinciegewicht", uitleg: "Aandeel in de Eerste Kamer" },
  Zekerheid: { naam: "Waar de prognose op steunt", sjabloon: "zekerheid", uitleg: "Exitpoll, tussenstand of uitslag" },
};

/** De naam van het Sjabloon. Een eigen Sjabloon heet zoals in `sjablonen` (de bewerkte Sjablonen van de Stand). */
export function sjabloonNaam(g: Graphic, sjablonen: readonly BewerktSjabloon[] = []): string {
  switch (g.sjabloon) {
    case "Eigen":
      return sjablonen.find((b) => b.sjabloon.id === g.id)?.sjabloon.naam ?? "Eigen Sjabloon";
    case "Analyse":
      switch (g.keuze.beeld) {
        case "Open": return "Voortgang telling · Nog open";
        case "Vergelijk": return "Partij uitgelicht · Vergelijking";
        case "Stromen": return "Kiezersstromen";
        case "Coalitiekaart": return "Coalitiekaart";
        case "Sleutelpartij": return "Sleutelpartij";
        case "Blok": return "Politiek blok";
        case "Restzetel": return "Laatste restzetel";
        case "Marge": return "Onzekerheidsmarge";
        case "Gemeenten": return "Gemeenten vergelijken";
        case "Terugblik": return "Terugblik";
        case "Hoogte": return "Hoogte naar stemmen per km²";
        case "Oppervlak": return "Oppervlak naar stemmen";
      }
    case "Titelkaart":
      return "Titelkaart";
    case "UitslagStemming":
      return "Stemmingsuitslag in de zaal";
    case "HoofdelijkeStemming":
      return "Hoofdelijke stemming";
    case "FractiesVoorEnTegen":
      return "Fracties voor en tegen";
    case "Zetelverdeling":
      return "Zetelverdeling in de Zaal";
    case "Persoonskaart":
      return "Persoonskaart";
    case "Zetelbalk":
      return "Zetelbalk";
    case "TweeSets":
      return "Twee sets naast elkaar";
    case "UitslagPerPartij":
      return "Uitslag per Partij";
    case "WinstEnVerlies":
      return "Winst en verlies";
    case "PartijUitgelicht":
      return "Partij uitgelicht";
    case "Coalitie":
      return g.cijfers?.coalitiecontext ? "Meerderheid in de Zaal" : "Coalitie in de Zaal";
    case "Coalitiebalk":
      return g.cijfers?.coalitiecontext ? "Meerderheidsbalk" : "Coalitiebalk";
    case "Kabinetsstand":
      return "Meerderheid in beide Kamers";
    case "Duiding":
      return DUIDINGEN[g.soort].naam;
  }
}

/** Het `id` van het Sjabloon van de Graphic (gelijk aan `Graphic::sjabloon_id`). */
export function sjabloonId(g: Graphic): string {
  switch (g.sjabloon) {
    case "Eigen":
      return g.id;
    case "UitslagStemming":
      return "uitslag-stemming";
    case "HoofdelijkeStemming":
      return "hoofdelijke-stemming";
    case "FractiesVoorEnTegen":
      return "fracties-voor-en-tegen";
    case "TweeSets":
      return "twee-sets";
    case "UitslagPerPartij":
      return "uitslag-per-partij";
    case "WinstEnVerlies":
      return "winst-en-verlies";
    case "PartijUitgelicht":
      return "partij-uitgelicht";
    case "Duiding":
      return DUIDINGEN[g.soort].sjabloon;
    default:
      return g.sjabloon.toLowerCase();
  }
}

/** De drie Sjablonen voor Stemmingen: dezelfde uitslag, een andere vorm. */
export const STEMMINGSJABLONEN = ["UitslagStemming", "FractiesVoorEnTegen", "HoofdelijkeStemming"] as const;
export type Stemmingsjabloon = (typeof STEMMINGSJABLONEN)[number];

/** Dezelfde uitslag in een ander Sjabloon voor Stemmingen. */
export function alsStemmingsjabloon(u: Stemmingsuitslag, sjabloon: Stemmingsjabloon): Graphic {
  return { sjabloon, uitslag: u };
}

/** Het id van de Stemming waar de Graphic over gaat (gelijk aan `Graphic::stemming`). */
export function stemmingVan(g: Graphic | undefined): string | null {
  return g && "uitslag" in g ? g.uitslag.stemming : null;
}

/** Het Standpunt van de klaargezette Graphic (`KlaargezetteGraphic::standpunt` op de server): de
 * eigen keuze, bij een Provincie haar Kaart-Standpunt, anders dat van het (bewerkte) Sjabloon.
 * `null` als er geen Graphic klaarstaat. */
export function klaarGraphicStandpunt(stand: Pick<Stand, "klaar" | "cijfers"> & Partial<Pick<Stand, "sjablonen">>): string | null {
  const k = stand.klaar;
  if (!k) return null;
  if (k.standpunt) return k.standpunt;
  if (provincieVanGraphic(k.graphic, stand.cijfers)) return standaardStandpunt(k.graphic, stand.cijfers);
  return (
    k.standpunt_van_sjabloon ??
    geldendSjabloon(stand.sjablonen ?? [], sjabloonId(k.graphic))?.standpunt ??
    standaardStandpunt(k.graphic)
  );
}

/** Waar de camera bij Take naartoe gaat: het klaargezette Standpunt, anders dat van de
 * klaargezette Graphic of Preset, anders blijft hij staan (`blijf`). */
export function takeStandpunt(stand: Pick<Stand, "camera" | "klaar" | "cijfers"> & Partial<Pick<Stand, "sjablonen">>): string {
  return stand.camera.klaar_standpunt ?? klaarGraphicStandpunt(stand) ?? "blijf";
}

/** De letter van het standaard Standpunt van het Sjabloon (gelijk aan `Graphic::standaard_standpunt`).
 * Met `cijfers`: een Graphic met een set van een Provincie staat op het Kaart-Standpunt van die
 * Provincie. */
export function standaardStandpunt(g: Graphic, cijfers?: Pick<Cijfers, "sets">): string {
  const provincie = provincieVanGraphic(g, cijfers ?? { sets: [] });
  if (provincie) return `kaart-${provincie}`;
  switch (g.sjabloon) {
    case "Analyse":
    case "Titelkaart":
    case "UitslagStemming":
    case "Zetelverdeling":
    case "Zetelbalk":
    case "TweeSets":
    case "UitslagPerPartij":
    case "WinstEnVerlies":
    case "Coalitie":
    case "Coalitiebalk":
    case "Kabinetsstand":
    case "Eigen":
      return "A";
    case "PartijUitgelicht":
      return "aanschuiven";
    case "Persoonskaart": {
      const stoel = g.gegevens?.stoel;
      return stoel ? `stoel-${stoel.vak}-${stoel.rij}-${stoel.nummer}` : "S";
    }
    case "HoofdelijkeStemming":
    case "FractiesVoorEnTegen":
    case "Duiding":
      return "G";
  }
}

/** Wat de Graphic toont, kort, voor naast de naam van het Sjabloon. */
export function graphicTekst(g: Graphic): string {
  switch (g.sjabloon) {
    case "Analyse": return g.beeld?.kop ?? g.keuze.beeld;
    case "Titelkaart":
      return g.kop;
    case "UitslagStemming":
    case "HoofdelijkeStemming":
    case "FractiesVoorEnTegen":
      // Voorlopig: de Kamerleden staan op een Stoel die het systeem op kieslijstvolgorde koos.
      return g.uitslag.voorlopig ? `${g.uitslag.titel} (voorlopig)` : g.uitslag.titel;
    case "Zetelverdeling":
    case "Zetelbalk":
    case "UitslagPerPartij":
    case "Kabinetsstand":
      return g.cijfers?.set.label ?? g.set;
    case "Persoonskaart":
      return g.gegevens?.naam ?? g.wie.id;
    case "TweeSets":
      return g.cijfers ? `${g.cijfers.vorige?.label ?? g.set} en ${g.cijfers.set.label}` : `${g.set} en ${g.tweede}`;
    case "WinstEnVerlies":
      return g.cijfers ? `${g.cijfers.set.label} tegenover ${g.cijfers.vorige?.label ?? ""}` : g.set;
    case "PartijUitgelicht": {
      const p = g.cijfers?.partijen.find((q) => q.sleutel === g.partij);
      return `${p?.kort ?? g.partij} in ${g.cijfers?.set.label ?? g.set}`;
    }
    case "Coalitie":
    case "Coalitiebalk":
      return coalitieTekst(g);
    case "Duiding":
      return g.inhoud?.regel ?? "";
    case "Eigen":
      return Object.values(g.velden).find((v) => v?.trim()) ?? "";
  }
}

/** Of er nieuwere cijfers zijn dan die waarmee de Graphic is ingevuld (gelijk aan `Stand::nieuwere_cijfers`). */
export function nieuwereCijfers(s: Stand, g: Graphic): boolean {
  if (g.sjabloon === "Duiding") return duidingVerouderd(s, g);
  const c = "cijfers" in g ? g.cijfers : undefined;
  if (!c) return false;
  if ((g.sjabloon === "Coalitie" || g.sjabloon === "Coalitiebalk") && c.coalitiecontext) {
    const oud = g.zonder_tk_context ? c.coalitiecontext.koppelingen : c.coalitiecontext;
    const nu = g.zonder_tk_context ? s.coalitiecontext?.koppelingen : s.coalitiecontext;
    if (!diepGelijk(oud, nu)) return true;
  }
  // een Kabinetsteller houdt het Kabinet en de Tweede Kamer van zijn klaarzetten vast
  if (c.kabinet && (!diepGelijk(c.kabinet, s.kabinet ?? [])
    || !diepGelijk(c.coalitiecontext ?? null, s.coalitiecontext ?? null))) return true;
  const sets = c.vorige ? [c.vorige, c.set] : [c.set];
  return sets.some((set) => s.cijfers.sets.some((x) => x.id === set.id && x.versie > set.versie));
}

/** Of een Duiding andere cijfers heeft dan de Stand van nu. De server rekent de rijen precies uit; hier
 * telt waar ze van afhangen: de set, en per Provincie de soort cijfers. */
function duidingVerouderd(s: Stand, g: Extract<Graphic, { sjabloon: "Duiding" }>): boolean {
  if (!g.inhoud) return false;
  return !diepGelijk(g.inhoud.stempel, duidingstempel(s, g.soort));
}

/** Gelijk aan `Stand::duidingstempel`. */
export function duidingstempel(s: Pick<Stand, "cijfers" | "kabinet">, soort: Duidingsoort): string {
  const ek = hoogsteSet(setsIn(s.cijfers, "EersteKamer"));
  const provincie = (o: Onderdeel) => `${o}:${s.cijfers.doorrekening?.bronnen[o]?.soort ?? ""}`;
  switch (soort) {
    case "LaatsteZetel":
    case "KabinetPlusEen":
      return [ek?.id ?? "", ek?.versie ?? 0, ...(soort === "KabinetPlusEen" ? s.kabinet ?? [] : [])].join(" ");
    case "Provinciegewicht":
      return provincies.map((o) => `${o}:${s.cijfers.doorrekening?.stemwaarden[o] ?? 0}`).join(" ");
    case "Zekerheid":
      return provincies.map(provincie).join(" ");
  }
}

/** De plaats van een Partij van links naar rechts in de Uitslagindeling (gelijk aan `Volgorde::plaats`). */
export function plaatsInUitslagindeling(s: Stand, sleutel: string | undefined): number {
  const i = sleutel === undefined ? -1 : s.uitslagindeling.partijen.indexOf(sleutel);
  return i < 0 ? s.uitslagindeling.partijen.length : i;
}

/** Een tijd als "20.58", zoals de Regie hem leest. */
export function uurMinuut(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}.${String(d.getMinutes()).padStart(2, "0")}`;
}
