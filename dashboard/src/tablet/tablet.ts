// De logica van de Presentator-tablet (/tablet): welke tabs er zijn per Uitzendmodus, wat een tik
// op de Kaart klaarzet (#72) en welke cijfers de Meerderheid-tab toont. De tablet zet alleen klaar
// in het Voorbeeld; Take blijft bij de Regie (de server weigert het).
import { DOORREKENING, doetMee, hoogsteSet, provincies, setsIn } from "../cijfers/onderdelen.ts";
import { eersteKamerSets, kamerTegels, meerderheidskeuze, totalen } from "../coalitie/meerderheid.ts";
import type { KamerTegel } from "../coalitie/meerderheid.ts";
import type { Coalitiegraphic } from "../coalitie/coalitie.ts";
import { KAARTMODI, NEDERLAND, wereldVan } from "../regie/kaart.ts";
import type { Cijfers } from "../typen/Cijfers";
import type { Cijferset } from "../typen/Cijferset";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Kaartmodus } from "../typen/Kaartmodus";
import type { Opdracht } from "../typen/Opdracht";
import type { Stand } from "../typen/Stand";
import type { Uitzendmodus } from "../typen/Uitzendmodus";

export type TabletTab = "presets" | "coalitie" | "kaart" | "meerderheid";

const TWEEDE_KAMER: readonly { id: TabletTab; naam: string }[] = [
  { id: "presets", naam: "Presets" },
  { id: "coalitie", naam: "Coalitiebouwer" },
];
const PROVINCIALE_STATEN: readonly { id: TabletTab; naam: string }[] = [
  { id: "presets", naam: "Presets" },
  { id: "kaart", naam: "Kaart" },
  { id: "meerderheid", naam: "Meerderheid" },
];

/** De tabs van de tablet: twee in Tweede Kamer (ongewijzigd), drie in Provinciale Staten. */
export function tabletTabs(modus: Uitzendmodus | undefined) {
  return modus === "ProvincialeStaten" ? PROVINCIALE_STATEN : TWEEDE_KAMER;
}

/** De gekozen tab, of Presets als die tab in deze Uitzendmodus niet bestaat. */
export function geldigeTab(tab: TabletTab, modus: Uitzendmodus | undefined): TabletTab {
  return tabletTabs(modus).some((t) => t.id === tab) ? tab : "presets";
}

// ---------------------------------------------------------------------------------------------
// Kaart

/**
 * Het Kaartbeeld dat de tablet klaarzet. Legenda, labels en het vergelijkingsjaar komen van wat
 * de Regie al klaar of live had; een eigen label niet (dat hoort bij een andere kleurmodus).
 */
export function tabletKaartbeeld(basis: Kaartbeeld | null | undefined, modus: Kaartmodus, partij: string | null): Kaartbeeld {
  const metPartij = KAARTMODI.find((m) => m.id === modus)?.metPartij ?? false;
  const jaar = modus === "WinstEnVerlies" ? basis?.vergelijk_jaar : undefined;
  return {
    modus,
    ...(metPartij && partij ? { partij } : {}),
    ...(jaar ? { vergelijk_jaar: jaar } : {}),
    legenda: basis?.legenda ?? true,
    labels: basis?.labels ?? true,
  };
}

/** Eén tik op de Kaart: Standpunt en Kaartbeeld samen klaar in het Voorbeeld. */
export function kaartOpdracht(standpunt: string, kaartbeeld: Kaartbeeld): Opdracht {
  return { soort: "ZetKaartKlaar", standpunt, kaartbeeld };
}

/** De Partijen die in minstens één Provincie meedoen. */
export function kaartpartijen(cijfers: Pick<Cijfers, "partijen">) {
  return cijfers.partijen.filter((p) => provincies.some((o) => doetMee(p, o)));
}

/**
 * De Partij die Sterkte en Winst en verlies kiezen als de Presentator er nog geen koos: de meeste
 * Zetels opgeteld over de hoogste set van elke Provincie. Zonder cijfers de eerste kaartpartij.
 */
export function standaardKaartpartij(cijfers: Pick<Cijfers, "partijen" | "sets">): string | null {
  const kandidaten = kaartpartijen(cijfers);
  const zetels = new Map<string, number>();
  for (const o of provincies) {
    const set = hoogsteSet(setsIn(cijfers, o));
    for (const [p, aantal] of Object.entries(set?.zetels ?? {})) zetels.set(p, (zetels.get(p) ?? 0) + (aantal ?? 0));
  }
  let beste: string | null = null;
  let meeste = -1;
  for (const p of kandidaten) {
    const z = zetels.get(p.sleutel) ?? 0;
    if (z > meeste) {
      beste = p.sleutel;
      meeste = z;
    }
  }
  return beste;
}

export type Kaartkeuze = { standpunt: string; modus: Kaartmodus; partij: string | null };

type Kaartkeuzebron = Pick<Stand, "standpunten" | "cameraritten" | "camera" | "klaar_kaartbeeld" | "ether_kaartbeeld">;

/**
 * Waar de Kaart-tab mee begint: het Kaart-Standpunt dat klaarstaat, anders dat van Live, anders
 * Heel Nederland; de kleurmodus van het Kaartbeeld dat klaarstaat, anders dat van Live.
 */
export function tabletKaartkeuze(stand: Kaartkeuzebron): Kaartkeuze {
  const opKaart = (l: string | null | undefined) => !!l && l !== "blijf" && wereldVan(stand, l) === "Kaart";
  const klaar = stand.camera.klaar_standpunt;
  const live = stand.camera.vrij ? null : stand.camera.standpunt;
  const standpunt = opKaart(klaar) ? klaar! : opKaart(live) ? live! : NEDERLAND;
  const kb = stand.klaar_kaartbeeld ?? stand.ether_kaartbeeld;
  return { standpunt, modus: kb?.modus ?? "GrootstePartij", partij: kb?.partij ?? null };
}

/**
 * Wat de Kaart-tab toont en gebruikt. De Stand komt pas na een rondje langs de server terug; tot
 * dan geldt de eigen laatste tik, zodat twee snelle tikken (Heel Nederland, dan Binnen) op elkaar
 * voortbouwen. `bevestigd`: de server heeft de eigen tik, die mag weg.
 */
export function zichtbareKaartkeuze(server: Kaartkeuze, eigen: Kaartkeuze | null): { keuze: Kaartkeuze; bevestigd: boolean } {
  if (!eigen) return { keuze: server, bevestigd: false };
  const metPartij = KAARTMODI.find((m) => m.id === eigen.modus)?.metPartij ?? false;
  const gelijk = server.standpunt === eigen.standpunt && server.modus === eigen.modus && (!metPartij || server.partij === eigen.partij);
  return { keuze: eigen, bevestigd: gelijk };
}

// ---------------------------------------------------------------------------------------------
// Meerderheid

export type Meerderheidsbron = "doorrekening" | "direct" | "geen";

function meerderheidGraphic(bron: Stand["klaar"] | Stand["ether"]): Coalitiegraphic | undefined {
  const g = bron?.graphic;
  return g && (g.sjabloon === "Coalitie" || g.sjabloon === "Coalitiebalk") ? g : undefined;
}

export type TabletMeerderheid = {
  set: Cijferset | undefined;
  bron: Meerderheidsbron;
  tegels: KamerTegel[];
  gekozen: string[];
  telling: { ek: number; tk: number };
  /** Of er Tweede Kamer-cijfers zijn. */
  tk: boolean;
};

/**
 * Wat de Meerderheid-tab toont. De set is de Doorrekening zodra alle 12 Provincies binnen zijn
 * (de server levert hem dan), anders de directe Eerste Kamer-set van de Meerderheidsgraphic in
 * Preview of Live, anders de hoogste directe Eerste Kamer-set. De keuze is die van de Regie: de
 * Graphic in Preview, dan die in Live, dan de laatste selectie of het Kabinet.
 */
export function tabletMeerderheid(
  stand: Pick<Stand, "cijfers" | "klaar" | "ether" | "kabinet" | "coalitie_keuze" | "coalitiecontext">,
): TabletMeerderheid {
  const actief = meerderheidGraphic(stand.klaar) ?? meerderheidGraphic(stand.ether);
  const sets = eersteKamerSets(stand.cijfers);
  const doorrekening = sets.find((s) => s.soort === DOORREKENING);
  const direct = sets.filter((s) => s.soort !== DOORREKENING);
  const set = doorrekening ?? direct.find((s) => s.id === actief?.set) ?? hoogsteSet(direct) ?? direct[0];
  const bron: Meerderheidsbron = !set ? "geen" : set === doorrekening ? "doorrekening" : "direct";

  const snapshot = actief?.set === set?.id ? actief?.cijfers : undefined;
  const context = snapshot?.coalitiecontext ?? stand.coalitiecontext;
  const tk = context?.tweede_kamer;
  const info = new Map(stand.cijfers.partijen.map((p) => [p.sleutel, p]));
  for (const p of [...(snapshot?.partijen ?? []), ...(tk?.partijen ?? [])]) info.set(p.sleutel, p);
  const tegels = kamerTegels({
    partijen: [...info.values()],
    ek: (snapshot?.set ?? set)?.zetels,
    tk: tk?.set.zetels,
    koppelingen: context?.koppelingen,
  });
  const gekozen = meerderheidskeuze(stand, actief);
  return { set, bron, tegels, gekozen, telling: totalen(tegels, gekozen), tk: !!tk };
}
