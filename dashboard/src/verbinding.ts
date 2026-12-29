// De WebSocket naar de server. Valt de verbinding weg, dan probeert hij het elke seconde opnieuw.
import type { Afzender } from "./typen/Afzender";
import type { BerichtAanServer } from "./typen/BerichtAanServer";
import type { BerichtVanServer } from "./typen/BerichtVanServer";
import type { Miniatuurwens } from "./typen/Miniatuurwens";
import type { Opdracht } from "./typen/Opdracht";

export type Staat = "verbinden" | "verbonden" | "geen verbinding" | "geweigerd";

/** De monitors van de multiviewer waarvoor de Renderer met rol Voorbeeld kleine beelden stuurt. */
export type Monitor = "Voorbeeld" | "Ether" | "Videowand";
// Gelijk aan `Monitor::byte` in crates/gedeeld.
const MONITOR_BYTE: Monitor[] = ["Voorbeeld", "Ether", "Videowand"];

/** Het antwoord van de server op één Opdracht; bij uitvoeren met het volgnummer van de nieuwe Stand. */
export type Antwoord = { uitgevoerd: true; volgnummer: number } | { uitgevoerd: false; reden: string };

export interface Luisteraar {
  staat(s: Staat): void;
  bericht(b: BerichtVanServer): void;
  /** Een nieuw klein beeld (JPEG), of `null` als er geen beeld is. */
  beeld(m: Monitor, jpeg: Blob | null): void;
}

/** De server stuurt een Werkplek doorlopend de camera. Is het zo lang stil, dan is de verbinding
 * weg, ook als de browser dat niet meldt (een losse kabel, een laptop die sliep). */
export const STILTE_MS = 4000;

export class Verbinding {
  private ws: WebSocket | null = null;
  private gestopt = false;
  private poging: number | undefined;
  private waker: number | undefined;
  private laatsteBericht = 0;
  // De server beantwoordt Opdrachten één voor één, in volgorde.
  private wachtend: ((a: Antwoord) => void)[] = [];
  // De set die deze Werkplek open heeft in Cijfers; na een nieuwe verbinding meldt hij die opnieuw.
  private bewerkt: string | null = null;
  // Van welke keuzes deze Werkplek een klein beeld toont; ook dat meldt hij na een nieuwe verbinding opnieuw.
  private wensen: Miniatuurwens[] = [];

  constructor(
    private sleutel: string,
    /** Een Werkplek van de Regie, of de tablet van de Presentator. */
    private afzender: Afzender,
    private luisteraar: Luisteraar,
  ) {
    this.verbind();
  }

  /** Stuurt een Opdracht en geeft het antwoord van de server. */
  stuur(opdracht: Opdracht): Promise<Antwoord> {
    if (this.ws?.readyState !== WebSocket.OPEN) {
      return Promise.resolve({ uitgevoerd: false, reden: "Geen verbinding met de server" });
    }
    this.zend({ soort: "Opdracht", opdracht });
    return new Promise((klaar) => this.wachtend.push(klaar));
  }

  /** Meldt welke set deze Werkplek open heeft in het onderdeel Cijfers, of geen. */
  bewerk(set: string | null): void {
    if (set === this.bewerkt) return;
    this.bewerkt = set;
    if (this.ws?.readyState === WebSocket.OPEN) this.zend({ soort: "Bewerk", set: set ?? undefined });
  }

  /** Meldt van welke keuzes deze Werkplek een klein beeld toont. */
  vraagMiniaturen(wensen: Miniatuurwens[]): void {
    this.wensen = wensen;
    if (this.ws?.readyState === WebSocket.OPEN) this.zend({ soort: "Miniaturen", wensen });
  }

  stop(): void {
    this.gestopt = true;
    window.clearTimeout(this.poging);
    window.clearInterval(this.waker);
    this.ws?.close();
  }

  private zend(b: BerichtAanServer): void {
    this.ws?.send(JSON.stringify(b));
  }

  private beantwoord(a: Antwoord): void {
    this.wachtend.shift()?.(a);
  }

  private ontvang(data: unknown): void {
    if (data instanceof ArrayBuffer) {
      if (data.byteLength === 0) return;
      const monitor = MONITOR_BYTE[new Uint8Array(data, 0, 1)[0]];
      if (!monitor) return;
      this.luisteraar.beeld(monitor, data.byteLength > 1 ? new Blob([new Uint8Array(data, 1)], { type: "image/jpeg" }) : null);
      return;
    }
    const b = JSON.parse(data as string) as BerichtVanServer;
    if (b.soort === "Uitgevoerd") this.beantwoord({ uitgevoerd: true, volgnummer: b.volgnummer });
    else if (b.soort === "Geweigerd") this.beantwoord({ uitgevoerd: false, reden: b.reden });
    this.luisteraar.bericht(b);
  }

  private verbind(): void {
    const protocol = location.protocol === "https:" ? "wss" : "ws";
    const url = `${protocol}://${location.host}/ws?sleutel=${encodeURIComponent(this.sleutel)}`;
    this.luisteraar.staat("verbinden");
    const ws = new WebSocket(url);
    ws.binaryType = "arraybuffer";
    this.ws = ws;
    let geopend = false;
    let weg = false;
    const verloren = () => {
      if (weg) return;
      weg = true;
      window.clearInterval(this.waker);
      for (const w of this.wachtend.splice(0)) w({ uitgevoerd: false, reden: "De verbinding viel weg" });
      for (const m of MONITOR_BYTE) this.luisteraar.beeld(m, null);
      if (this.gestopt) return;
      // Een verbinding die nooit openging: een verkeerde sleutel (401), of de server staat uit.
      this.luisteraar.staat(geopend ? "geen verbinding" : "geweigerd");
      this.poging = window.setTimeout(() => this.verbind(), 1000);
    };
    this.laatsteBericht = Date.now();
    this.waker = window.setInterval(() => {
      if (Date.now() - this.laatsteBericht < STILTE_MS) return;
      // de tablet krijgt geen camera: daar zegt stilte alleen iets zolang de verbinding niet open is
      if (geopend && this.afzender.soort !== "Werkplek") return;
      // sluiten wacht op antwoord van de andere kant, dus daar wachten we niet op
      ws.onopen = null;
      ws.onmessage = null;
      ws.close();
      verloren();
    }, 1000);
    ws.onopen = () => {
      geopend = true;
      this.laatsteBericht = Date.now();
      this.zend({ soort: "Hallo", afzender: this.afzender });
      if (this.bewerkt) this.zend({ soort: "Bewerk", set: this.bewerkt });
      if (this.wensen.length > 0) this.zend({ soort: "Miniaturen", wensen: this.wensen });
      this.luisteraar.staat("verbonden");
    };
    ws.onmessage = (e) => {
      this.laatsteBericht = Date.now();
      this.ontvang(e.data);
    };
    ws.onclose = verloren;
  }
}
