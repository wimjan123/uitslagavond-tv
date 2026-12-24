// De kleine beelden van de Renderer met rol Voorbeeld: tot 60 per seconde per monitor. Ze gaan niet door
// React, want die tekent dan bij elk beeld het halve scherm opnieuw. Elke monitor tekent zelf op zijn
// canvas (LiveBeeld), en alleen het nieuwste beeld telt.
import type { Monitor } from "../verbinding";

type Teken = (beeld: ImageBitmap) => void;

function tabVerborgen(): boolean {
  return typeof document !== "undefined" && document.visibilityState === "hidden";
}

export class Beeldstroom {
  private luisteraars = new Map<Monitor, Set<Teken>>();
  private laatste = new Map<Monitor, Blob>();
  private bezig = new Set<Monitor>();
  private wacht = new Map<Monitor, Blob>();
  private aantalLuisteraars = 0;
  private onZichtbaar = () => {
    if (tabVerborgen()) return;
    for (const [m, set] of this.luisteraars) {
      if (!set.size) continue;
      const nu = this.laatste.get(m);
      if (nu) void this.teken(m, nu);
    }
  };

  private ontcijfer: (jpeg: Blob) => Promise<ImageBitmap>;

  constructor(ontcijfer: (jpeg: Blob) => Promise<ImageBitmap> = (jpeg) => createImageBitmap(jpeg)) {
    this.ontcijfer = ontcijfer;
  }

  /** Een nieuw beeld van de server, of `null` als er geen meer is. */
  neem(m: Monitor, jpeg: Blob | null): void {
    if (!jpeg) {
      this.laatste.delete(m);
      this.wacht.delete(m);
      return;
    }
    this.laatste.set(m, jpeg);
    if (!tabVerborgen() && this.luisteraars.get(m)?.size) void this.teken(m, jpeg);
  }

  /** Tekent vanaf nu elk nieuw beeld van deze monitor, te beginnen met het laatste. */
  volg(m: Monitor, teken: Teken): () => void {
    const set = this.luisteraars.get(m) ?? new Set();
    if (!set.has(teken)) {
      if (this.aantalLuisteraars === 0 && typeof document !== "undefined") {
        document.addEventListener("visibilitychange", this.onZichtbaar);
      }
      this.aantalLuisteraars++;
      set.add(teken);
    }
    this.luisteraars.set(m, set);
    const nu = this.laatste.get(m);
    if (nu && !tabVerborgen()) void this.teken(m, nu);
    return () => {
      if (!set.delete(teken)) return;
      this.aantalLuisteraars--;
      if (this.aantalLuisteraars === 0 && typeof document !== "undefined") {
        document.removeEventListener("visibilitychange", this.onZichtbaar);
      }
    };
  }

  /** Is het vorige beeld nog niet klaar, dan wacht alleen het nieuwste: zo loopt het nooit achter. */
  private async teken(m: Monitor, jpeg: Blob): Promise<void> {
    if (this.bezig.has(m)) {
      this.wacht.set(m, jpeg);
      return;
    }
    this.bezig.add(m);
    let nu: Blob | undefined = jpeg;
    while (nu) {
      try {
        const beeld: ImageBitmap = await this.ontcijfer(nu);
        for (const t of this.luisteraars.get(m) ?? []) t(beeld);
        beeld.close();
      } catch {
        // een kapot beeld: het volgende komt zo
      }
      nu = this.wacht.get(m);
      this.wacht.delete(m);
    }
    this.bezig.delete(m);
  }
}
