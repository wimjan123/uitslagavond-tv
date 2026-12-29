import type { Cijfers } from "../typen/Cijfers";
import type { Cijferset } from "../typen/Cijferset";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Partij } from "../typen/Partij";
import type { Soort } from "../typen/Soort";

export const onderdelen = {
  TweedeKamer: { naam: "Tweede Kamer", zetels: 150 },
  EersteKamer: { naam: "Eerste Kamer", zetels: 75 },
  PV20: { naam: "Groningen", zetels: 43 },
  PV21: { naam: "Fryslân", zetels: 43 },
  PV22: { naam: "Drenthe", zetels: 43 },
  PV23: { naam: "Overijssel", zetels: 47 },
  PV24: { naam: "Flevoland", zetels: 41 },
  PV25: { naam: "Gelderland", zetels: 55 },
  PV26: { naam: "Utrecht", zetels: 49 },
  PV27: { naam: "Noord-Holland", zetels: 55 },
  PV28: { naam: "Zuid-Holland", zetels: 55 },
  PV29: { naam: "Zeeland", zetels: 39 },
  PV30: { naam: "Noord-Brabant", zetels: 55 },
  PV31: { naam: "Limburg", zetels: 47 },
} satisfies Record<Onderdeel, { naam: string; zetels: number }>;

export const provincies = Object.keys(onderdelen).filter((o): o is Onderdeel => o.startsWith("PV"));

export const DOORREKENING = "doorrekening";

export const bronsoorten = {
  peiling: { naam: "Peiling", rang: 0 },
  exitpoll: { naam: "Exitpoll", rang: 1 },
  prognose: { naam: "Prognose", rang: 3 },
  tussenstand: { naam: "Tussenstand", rang: 2 },
  voorlopige_uitslag: { naam: "Voorlopige uitslag", rang: 3 },
  uitslag: { naam: "Uitslag", rang: 4 },
  doorrekening: { naam: "Doorrekening", rang: 3 },
} satisfies Record<Soort, { naam: string; rang: number }>;

export function onderdeelVan(set?: Cijferset): Onderdeel {
  return set?.onderdeel ?? "TweedeKamer";
}

export function setsIn(cijfers: Pick<Cijfers, "sets">, onderdeel: Onderdeel): Cijferset[] {
  return cijfers.sets.filter((s) => onderdeelVan(s) === onderdeel);
}

/** Vergelijk één partij met een eerdere verkiezing of verwachting van hetzelfde onderdeel. */
export function vergelijkingenVoorPartij(sets: Cijferset[], set: string): Cijferset[] {
  return sets.filter((s) => s.id !== set && (s.historisch
    ? s.jaar != null
    : ["peiling", "exitpoll", "prognose", "doorrekening"].includes(s.soort)));
}

function heeftZetels(set: Cijferset): boolean {
  const z = set.zetels;
  for (const k in z) {
    if (z[k] > 0) return true;
  }
  return false;
}

/** De betrouwbaarste actuele set met cijfers (gelijk aan `Cijfers::hoogste_set`). */
export function hoogsteSet(sets: Cijferset[]): Cijferset | undefined {
  let beste: Cijferset | undefined;
  let besteRang = -1;
  let besteTijd = "";
  for (let i = 0; i < sets.length; i++) {
    const set = sets[i];
    // een net aangemaakte lege set telt niet mee
    if (set.historisch || !heeftZetels(set)) continue;
    const rang = bronsoorten[set.soort].rang;
    const tijd = set.tijd ?? "";
    if (!beste || rang > besteRang || (rang === besteRang && tijd >= besteTijd)) {
      beste = set;
      besteRang = rang;
      besteTijd = tijd;
    }
  }
  return beste;
}

export function zetelaantal(cijfers: Cijfers, onderdeel: Onderdeel): number {
  return cijfers.onderdelen?.[onderdeel]?.zetelaantal
    ?? (onderdeel === "TweedeKamer" ? cijfers.zaalzetels_tk : undefined)
    ?? onderdelen[onderdeel].zetels;
}

export function som(set: Cijferset): number {
  const z = set.zetels;
  let totaal = 0;
  for (const k in z) totaal += z[k];
  return totaal;
}

export function doetMee(partij: Partij, onderdeel: Onderdeel): boolean {
  return partij.doet_mee_in?.includes(onderdeel) ?? onderdeel === "TweedeKamer";
}

export function voorgangersIn(partij: Partij, onderdeel: Onderdeel): string[] {
  return doetMee(partij, onderdeel)
    ? partij.voorgangers_per_onderdeel?.[onderdeel] ?? partij.voorgangers
    : [];
}

export function vergelijkingsset(cijfers: Cijfers, onderdeel: Onderdeel): Cijferset | undefined {
  const id = cijfers.onderdelen?.[onderdeel]?.vergelijk_met
    ?? (onderdeel === "TweedeKamer" ? cijfers.vergelijk_met : null);
  const sets = cijfers.sets;
  if (id) {
    for (let i = 0; i < sets.length; i++) {
      const s = sets[i];
      if (onderdeelVan(s) === onderdeel && s.id === id) return s;
    }
    return undefined;
  }
  for (let i = sets.length - 1; i >= 0; i--) {
    const s = sets[i];
    if (onderdeelVan(s) === onderdeel && s.jaar === 2023 && s.soort === "uitslag") return s;
  }
  return undefined;
}

export function doorrekeningMelding(cijfers: Cijfers): string {
  const ontbrekend = cijfers.doorrekening ? Object.keys(cijfers.doorrekening.ontbrekend).length : provincies.length;
  if (ontbrekend > 0) return `Nog ${ontbrekend} ${ontbrekend === 1 ? "provincie" : "provincies"} zonder cijfers`;
  const prognose = cijfers.sets.find((s) => s.soort === "doorrekening");
  const onbeslist = prognose?.doorrekening?.onbeslist;
  if (onbeslist) {
    const namen = onbeslist.partijen.map((p) => prognose?.doorrekening?.namen[p] ?? p);
    const partijen = new Intl.ListFormat("nl").format(namen);
    return `${onbeslist.aantal} ${onbeslist.aantal === 1 ? "zetel" : "zetels"} onbeslist: gelijk tussen ${partijen}`;
  }
  return "Prognose Eerste Kamer beschikbaar";
}

export function provincialeDoorrekenbron(cijfers: Cijfers, provincie: Onderdeel) {
  const bron = cijfers.doorrekening?.bronnen[provincie];
  return {
    naam: bron ? bronsoorten[bron.soort].naam : cijfers.doorrekening?.ontbrekend[provincie] ?? "Geen actuele bron",
    set: bron?.set,
  };
}
