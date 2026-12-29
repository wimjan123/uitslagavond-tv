// De Miniaturen: echte kleine beelden van wat een keuze klaarzet, getekend door de Renderer met rol Voorbeeld
// (crates/gedeeld/src/miniatuur.rs). Wie er een wil tonen, meldt de Opdracht achter de keuze. De server zegt welke
// sleutel daar nu bij hoort. Andere cijfers geven een andere sleutel, dus wat hier als bijgewerkt geldt, is dat ook.
import { createContext, useCallback, useContext, useSyncExternalStore } from "react";
import type { Miniatuurstatus } from "../typen/Miniatuurstatus";
import type { Miniatuurwens } from "../typen/Miniatuurwens";
import type { Opdracht } from "../typen/Opdracht";

export interface Plaatje {
  url: string;
  /** Alleen bij een beweging: alle beelden onder elkaar. */
  film?: { url: string; beelden: number };
}

/** Wat er bij een keuze te zien is. `oud`: het hoort bij de vorige cijfers of vormgeving, het nieuwe komt eraan. */
export interface Miniatuur {
  plaatje: Plaatje | null;
  oud: boolean;
}

const LEEG: Miniatuur = { plaatje: null, oud: false };
/** Zo lang blijft een oud beeld nog staan. Komt het nieuwe dan niet, dan is een schets met de cijfers van nu beter. */
export const GEDULD_MS = 12_000;
/** Zo lang houdt de server een keuze bij die niet meer in beeld is, zodat ze bij terugkomen klopt. */
export const NABLIJVEN_MS = 60_000;
/** Gelijk aan `MAX_WENSEN` in crates/gedeeld. */
export const MAX_WENSEN = 80;
const MAX_BEWAARD = 160;

interface Keuze {
  opdracht: Opdracht;
  kijkers: Set<() => void>;
  /** Wanneer de laatste kijker wegging. */
  weg?: number;
  status?: Miniatuurstatus;
  toont: Plaatje | null;
  /** Sinds wanneer het beeld niet meer bij de status past. */
  oudSinds?: number;
  nu: Miniatuur;
}

export interface Omgeving {
  zend(wensen: Miniatuurwens[]): void;
  haal(status: Miniatuurstatus): Promise<Plaatje | null>;
  laatLos(plaatje: Plaatje): void;
  nu(): number;
  straks(doe: () => void, ms: number): void;
}

export class Miniaturen {
  private keuzes = new Map<string, Keuze>();
  private plaatjes = new Map<string, Plaatje>();
  private onderweg = new Set<string>();
  private zendtStraks = false;
  private omgeving: Omgeving;

  constructor(omgeving: Omgeving) {
    this.omgeving = omgeving;
  }

  volg(id: string, opdracht: Opdracht, kijker: () => void): () => void {
    let k = this.keuzes.get(id);
    if (!k) {
      k = { opdracht, kijkers: new Set(), toont: null, nu: LEEG };
      this.keuzes.set(id, k);
      this.zendStraks();
    }
    const keuze = k;
    keuze.kijkers.add(kijker);
    keuze.weg = undefined;
    return () => {
      keuze.kijkers.delete(kijker);
      if (keuze.kijkers.size > 0) return;
      keuze.weg = this.omgeving.nu();
      this.omgeving.straks(() => this.ruimOp(), NABLIJVEN_MS + 50);
    };
  }

  lees(id: string): Miniatuur {
    return this.keuzes.get(id)?.nu ?? LEEG;
  }

  /** Alles wat nu gevraagd is; wat in beeld is eerst. Ook voor een nieuwe verbinding. */
  wensen(): Miniatuurwens[] {
    const alle = [...this.keuzes].map(([id, k]) => ({ id, opdracht: k.opdracht, weg: k.kijkers.size === 0 }));
    return [...alle.filter((k) => !k.weg), ...alle.filter((k) => k.weg)].slice(0, MAX_WENSEN).map(({ id, opdracht }) => ({ id, opdracht }));
  }

  neem(beelden: Miniatuurstatus[]): void {
    const nieuw = new Map(beelden.map((b) => [b.id, b]));
    for (const [id, k] of this.keuzes) {
      k.status = nieuw.get(id);
      this.werkBij(k);
    }
  }

  private werkBij(k: Keuze): void {
    const s = k.status;
    const goed = s && this.plaatjes.get(s.sleutel);
    if (goed) {
      // vooraan in de rij van wat mag blijven
      this.plaatjes.delete(s.sleutel);
      this.plaatjes.set(s.sleutel, goed);
      k.toont = goed;
      k.oudSinds = undefined;
    } else if (!s) {
      k.toont = null;
      k.oudSinds = undefined;
    } else {
      if (s.klaar) void this.haal(s);
      if (k.toont && k.oudSinds === undefined) {
        k.oudSinds = this.omgeving.nu();
        this.omgeving.straks(() => this.werkBij(k), GEDULD_MS + 50);
      }
      if (k.oudSinds !== undefined && this.omgeving.nu() - k.oudSinds >= GEDULD_MS) {
        k.toont = null;
        k.oudSinds = undefined;
      }
    }
    const nu = { plaatje: k.toont, oud: k.oudSinds !== undefined };
    if (nu.plaatje === k.nu.plaatje && nu.oud === k.nu.oud) return;
    k.nu = nu;
    for (const kijker of k.kijkers) kijker();
  }

  private async haal(s: Miniatuurstatus): Promise<void> {
    if (this.onderweg.has(s.sleutel)) return;
    this.onderweg.add(s.sleutel);
    const plaatje = await this.omgeving.haal(s).catch(() => null);
    this.onderweg.delete(s.sleutel);
    if (!plaatje) return;
    this.plaatjes.set(s.sleutel, plaatje);
    for (const k of this.keuzes.values()) if (k.status?.sleutel === s.sleutel) this.werkBij(k);
    this.ruimPlaatjesOp();
  }

  private ruimPlaatjesOp(): void {
    if (this.plaatjes.size <= MAX_BEWAARD) return;
    const nodig = new Set([...this.keuzes.values()].map((k) => k.toont));
    for (const [sleutel, p] of this.plaatjes) {
      if (this.plaatjes.size <= MAX_BEWAARD) return;
      if (nodig.has(p)) continue;
      this.plaatjes.delete(sleutel);
      this.omgeving.laatLos(p);
    }
  }

  private ruimOp(): void {
    const nu = this.omgeving.nu();
    let minder = false;
    for (const [id, k] of this.keuzes) {
      if (k.weg === undefined || nu - k.weg < NABLIJVEN_MS) continue;
      this.keuzes.delete(id);
      minder = true;
    }
    if (minder) this.zendStraks();
  }

  /** Een heel scherm meldt zich in één keer: dan is één bericht genoeg. */
  private zendStraks(): void {
    if (this.zendtStraks) return;
    this.zendtStraks = true;
    this.omgeving.straks(() => {
      this.zendtStraks = false;
      this.omgeving.zend(this.wensen());
    }, 15);
  }
}

/** Haalt een Miniatuur op; van een beweging ook het eerste beeld los, want de hele strook is zwaar om te tonen. */
export async function haalMiniatuur(sleutel: string, s: Miniatuurstatus): Promise<Plaatje | null> {
  const r = await fetch(`/api/miniatuur/${s.sleutel}`, { headers: { Authorization: `Bearer ${sleutel}` } });
  if (!r.ok) return null;
  const jpeg = await r.blob();
  const url = URL.createObjectURL(jpeg);
  if (s.beelden <= 1) return { url };
  const strook = await createImageBitmap(jpeg);
  const vlak = document.createElement("canvas");
  vlak.width = strook.width;
  vlak.height = strook.height / s.beelden;
  vlak.getContext("2d")?.drawImage(strook, 0, 0);
  strook.close();
  const eerste = await new Promise<Blob | null>((klaar) => vlak.toBlob(klaar, "image/jpeg", 0.9));
  return { url: eerste ? URL.createObjectURL(eerste) : url, film: { url, beelden: s.beelden } };
}

export const MiniaturenContext = createContext<Miniaturen | null>(null);
const GEEN_KIJKER = () => () => {};

/** De Miniatuur van wat deze Opdracht klaarzet. Zonder Opdracht, of buiten de regie, is er geen. */
export function useMiniatuur(opdracht: Opdracht | null): Miniatuur {
  const bron = useContext(MiniaturenContext);
  const id = opdracht && JSON.stringify(opdracht);
  const volg = useCallback(
    (kijker: () => void) => (bron && id ? bron.volg(id, JSON.parse(id) as Opdracht, kijker) : GEEN_KIJKER()),
    [bron, id],
  );
  return useSyncExternalStore(volg, () => (bron && id ? bron.lees(id) : LEEG));
}
