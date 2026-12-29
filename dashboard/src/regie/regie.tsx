// De toestand van één Werkplek: de verbinding, de Stand, de Renderers, de 720p beelden
// en het privé-Conceptbeeld per Werkplek (ADR 0001 / ADR 0005).
import { Beeldstroom } from "./beelden";
import { createContext, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { ReactNode } from "react";
import { diepGelijk } from "../gelijk";
import type { BerichtVanServer } from "../typen/BerichtVanServer";
import type { Bewerking } from "../typen/Bewerking";
import type { Camerabeeld } from "../typen/Camerabeeld";
import type { GenummerdeStand } from "../typen/GenummerdeStand";
import type { Graphic } from "../typen/Graphic";
import type { Opdracht } from "../typen/Opdracht";
import type { Rol } from "../typen/Rol";
import type { Sjabloon } from "../typen/Sjabloon";
import type { Stijl } from "../typen/Stijl";
import type { Stoelbeeld } from "../typen/Stoelbeeld";
import { Verbinding } from "../verbinding";
import { haalMiniatuur, Miniaturen, MiniaturenContext } from "./miniaturen";
import { GEEN_RENDERERS } from "./systeem";
import type { Renderermelding } from "./systeem";
import type { Antwoord, Monitor, Staat } from "../verbinding";
import type { BreakUiModus } from "../deck/breakUiFixture";

type BreakUiModule = typeof import("../deck/breakUiFixture");

class CameraStroom {
  private huidig: Camerabeeld | null = null;
  private luisteraars = new Set<() => void>();

  zet(beeld: Camerabeeld): void {
    this.huidig = beeld;
    for (const l of this.luisteraars) l();
  }

  lees = (): Camerabeeld | null => this.huidig;

  volg = (cb: () => void): (() => void) => {
    this.luisteraars.add(cb);
    return () => {
      this.luisteraars.delete(cb);
    };
  };
}

export interface Toegang {
  sleutel: string;
  werkplek: string;
  /** De tablet van de Presentator: de server laat hem alleen klaarzetten. */
  tablet?: boolean;
}

/** Een weigering van de server, bij de knop die hem kreeg. */
export interface Melding {
  bij: string;
  tekst: string;
}

export interface ConceptVraag {
  graphic?: Graphic;
  stoelbeeld?: Stoelbeeld;
  sjabloon?: Sjabloon;
  stijl?: Stijl;
}

export interface ConceptAntwoord {
  stoelkleuren: string[];
  fout?: string;
}

// Het dashboard neemt altijd de versie over die de Regie zag.
type Toon = Extract<Opdracht, { soort: "Toon" }>;
export type RegieOpdracht = Exclude<Opdracht, Toon> | Required<Toon>;

export interface Regie {
  sleutel: string;
  werkplek: string;
  staat: Staat;
  stand: GenummerdeStand | null;
  renderers: Rol[];
  rendererstatus: Renderermelding;
  bewerkingen: Bewerking[];
  melding: Melding | null;
  stuur(opdracht: RegieOpdracht, bij: string): Promise<Antwoord>;
  bewerk(set: string | null): void;
  stuurFoto(id: string, foto: Blob | null, bij: string): Promise<Antwoord>;
  haalFoto(id: string): Promise<string | null>;
  plaatsBestand(bestand: File, bij: string): Promise<string | null>;
  haalBestand(naam: string): Promise<string | null>;
  /** Haalt het laatste 720p 3D-Zaalbeeld op voor de Studio-editor en het Conceptbeeld. */
  haalZaalbeeld(monitor?: "ether" | "voorbeeld"): Promise<string | null>;
  /** Rekent een privé-Conceptbeeld uit op de server zonder de gedeelde Stand te raken. */
  haalConceptbeeld(vraag: ConceptVraag): Promise<ConceptAntwoord | null>;
  afmelden(): void;
}

const RegieContext = createContext<Regie | null>(null);
const CameraContext = createContext<CameraStroom | null>(null);
const GEEN_BEELDEN: Record<Monitor, boolean> = { Voorbeeld: false, Ether: false, Videowand: false };
const BeeldenContext = createContext(GEEN_BEELDEN);
const StroomContext = createContext(new Beeldstroom());

/** Van welke monitors er beeld is. Het beeld zelf toont {@link LiveBeeld}. */
export function useBeelden(): Record<Monitor, boolean> {
  return useContext(BeeldenContext);
}

export function useBeeldstroom(): Beeldstroom {
  return useContext(StroomContext);
}

export function useCamera(): Camerabeeld | null {
  const stroom = useContext(CameraContext);
  return useSyncExternalStore(
    stroom ? stroom.volg : () => () => {},
    stroom ? stroom.lees : () => null,
    () => null,
  );
}

export function useRegie(): Regie {
  const r = useContext(RegieContext);
  if (!r) throw new Error("useRegie buiten RegieBron");
  return r;
}

const MELDING_DUUR = 6000;

export function RegieBron({ toegang, afmelden, children }: { toegang: Toegang; afmelden: () => void; children: ReactNode }) {
  const [staat, setStaat] = useState<Staat>("verbinden");
  const [stand, setStand] = useState<GenummerdeStand | null>(null);
  const [rendererstatus, setRendererstatus] = useState<Renderermelding>(GEEN_RENDERERS);
  const [bewerkingen, setBewerkingen] = useState<Bewerking[]>([]);
  const [beelden, setBeelden] = useState(GEEN_BEELDEN);
  const [stroom] = useState(() => new Beeldstroom());
  const [cameraStroom] = useState(() => new CameraStroom());
  const [miniaturen] = useState(
    () =>
      new Miniaturen({
        zend: (wensen) => verbinding.current?.vraagMiniaturen(wensen),
        haal: (status) => haalMiniatuur(toegang.sleutel, status),
        laatLos: ({ url, film }) => [url, film?.url].forEach((u) => u && URL.revokeObjectURL(u)),
        nu: () => performance.now(),
        straks: (doe, ms) => void window.setTimeout(doe, ms),
      }),
  );
  const [melding, setMelding] = useState<Melding | null>(null);
  const [breakModule, setBreakModule] = useState<BreakUiModule | null>(null);
  const [breakModus, setBreakModus] = useState<BreakUiModus | null>(null);
  const verbinding = useRef<Verbinding | null>(null);
  const meldingTijd = useRef<number | undefined>(undefined);

  useEffect(() => {
    if (!import.meta.env.DEV) return;
    let actief = true;
    void import("../deck/breakUiFixture").then((mod) => {
      if (!actief) return;
      setBreakModule(mod);
      setBreakModus(mod.leesBreakUiModus());
    });
    return () => {
      actief = false;
    };
  }, []);

  useEffect(() => {
    const afzender = { soort: toegang.tablet ? "Tablet" : "Werkplek", naam: toegang.werkplek } as const;
    const v = new Verbinding(toegang.sleutel, afzender, {
      staat: (st) => {
        setStaat(st);
        if (st !== "verbonden") {
          setBewerkingen((oud) => (oud.length === 0 ? oud : []));
          setRendererstatus((oud) => (oud === GEEN_RENDERERS ? oud : GEEN_RENDERERS));
        }
      },
      bericht: (b) => {
        if (b.soort === "Stand") setStand({ volgnummer: b.volgnummer, stand: b.stand });
        else if (b.soort === "Renderers") {
          const nieuw: Renderermelding = { versie: b.versie, verbonden: b.verbonden, geweigerd: b.geweigerd };
          setRendererstatus((oud) => (diepGelijk(oud, nieuw) ? oud : nieuw));
        } else if (b.soort === "Bewerkingen") {
          setBewerkingen((oud) => (diepGelijk(oud, b.open) ? oud : b.open));
        } else if (b.soort === "Miniaturen") {
          miniaturen.neem(b.beelden);
        } else if (b.soort === "Camera") {
          const { soort: _, ...beeld } = b;
          cameraStroom.zet(beeld);
        }
      },
      beeld: (m, jpeg) => {
        stroom.neem(m, jpeg);
        setBeelden((oud) => (oud[m] === !!jpeg ? oud : { ...oud, [m]: !!jpeg }));
      },
    });
    verbinding.current = v;
    v.vraagMiniaturen(miniaturen.wensen());
    return () => v.stop();
  }, [toegang, stroom, cameraStroom, miniaturen]);

  const effectief = useMemo(() => {
    if (!import.meta.env.DEV || !breakModule || !stand || !breakModus || breakModus === "live") {
      return { stand, melding };
    }
    return breakModule.bouwBreakUiStand(stand, breakModus);
  }, [stand, melding, breakModus, breakModule]);

  const renderers = useMemo(() => [...new Set(rendererstatus.verbonden.map((r) => r.rol))], [rendererstatus]);
  const regie = useMemo<Regie>(
    () => ({
      sleutel: toegang.sleutel,
      werkplek: toegang.werkplek,
      staat,
      stand: effectief.stand,
      renderers,
      rendererstatus,
      bewerkingen,
      melding: effectief.melding,
      afmelden,
      bewerk: (set) => verbinding.current?.bewerk(set),
      async stuurFoto(id, foto, bij) {
        const a = await fotoVerzoek(toegang, id, foto);
        window.clearTimeout(meldingTijd.current);
        if (a.uitgevoerd) setMelding(null);
        else {
          setMelding({ bij, tekst: hoofdletter(a.reden) });
          meldingTijd.current = window.setTimeout(() => setMelding(null), MELDING_DUUR);
        }
        return a;
      },
      async haalFoto(id) {
        const r = await fetch(`/api/foto/${encodeURIComponent(id)}`, { headers: { Authorization: `Bearer ${toegang.sleutel}` } }).catch(() => null);
        return r?.ok ? URL.createObjectURL(await r.blob()) : null;
      },
      async plaatsBestand(bestand, bij) {
        const a = await bestandVerzoek(toegang, bestand);
        window.clearTimeout(meldingTijd.current);
        if (typeof a === "string") {
          setMelding(null);
          return a;
        }
        setMelding({ bij, tekst: hoofdletter(a.reden) });
        meldingTijd.current = window.setTimeout(() => setMelding(null), MELDING_DUUR);
        return null;
      },
      async haalBestand(naam) {
        const pad = naam.split("/").map(encodeURIComponent).join("/");
        const r = await fetch(`/api/bestand/${pad}`, { headers: { Authorization: `Bearer ${toegang.sleutel}` } }).catch(() => null);
        return r?.ok ? URL.createObjectURL(await r.blob()) : null;
      },
      async haalZaalbeeld(monitor = "ether") {
        const r = await fetch(`/api/zaalbeeld?monitor=${monitor}`, {
          headers: { Authorization: `Bearer ${toegang.sleutel}` },
        }).catch(() => null);
        if (!r || r.status !== 200) return null;
        return URL.createObjectURL(await r.blob());
      },
      async haalConceptbeeld(vraag) {
        try {
          const r = await fetch("/api/conceptbeeld", {
            method: "POST",
            headers: {
              Authorization: `Bearer ${toegang.sleutel}`,
              "Content-Type": "application/json",
            },
            body: JSON.stringify(vraag),
          });
          const data = (await r.json().catch(() => null)) as ConceptAntwoord | null;
          if (!data) return null;
          return data;
        } catch {
          return null;
        }
      },
      async stuur(opdracht, bij) {
        const v = verbinding.current;
        const a = v ? await v.stuur(opdracht) : { uitgevoerd: false as const, reden: "Geen verbinding met de server" };
        if (a.uitgevoerd) {
          // alleen de melding van deze plek is achterhaald
          setMelding((m) => (m?.bij === bij ? null : m));
        } else {
          window.clearTimeout(meldingTijd.current);
          setMelding({ bij, tekst: hoofdletter(a.reden) });
          meldingTijd.current = window.setTimeout(() => setMelding(null), MELDING_DUUR);
        }
        return a;
      },
    }),
    [toegang, staat, effectief, renderers, rendererstatus, bewerkingen, afmelden],
  );
  return (
    <RegieContext.Provider value={regie}>
      <CameraContext.Provider value={cameraStroom}>
        <MiniaturenContext.Provider value={miniaturen}>
          <StroomContext.Provider value={stroom}><BeeldenContext.Provider value={beelden}>{children}</BeeldenContext.Provider></StroomContext.Provider>
        </MiniaturenContext.Provider>
        {import.meta.env.DEV && breakModule && breakModus !== null && (
          <div
            role="group"
            aria-label="Break-UI dataset schakelaar"
            style={{
              position: "fixed",
              bottom: 48,
              left: "50%",
              transform: "translateX(-50%)",
              zIndex: 9999,
              display: "inline-flex",
              alignItems: "center",
              gap: 2,
              padding: 3,
              borderRadius: 999,
              background: "#262626",
              border: "1px solid rgba(255,255,255,0.22)",
              boxShadow: "0 6px 20px rgba(0,0,0,0.45)",
              fontFamily: "system-ui, -apple-system, sans-serif",
              fontSize: 12,
            }}
          >
            {breakModule.BREAK_UI_MODI.map((m) => (
              <button
                key={m.id}
                type="button"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => {
                  setBreakModus(m.id);
                  breakModule.zetBreakUiModusInUrl(m.id);
                }}
                style={{
                  border: 0,
                  borderRadius: 999,
                  padding: "4px 10px",
                  fontSize: 12,
                  fontWeight: breakModus === m.id ? 600 : 400,
                  background: breakModus === m.id ? "#ffffff" : "transparent",
                  color: breakModus === m.id ? "#111111" : "#d4d4d4",
                  cursor: "pointer",
                  whiteSpace: "nowrap",
                }}
              >
                {m.label}
              </button>
            ))}
          </div>
        )}
      </CameraContext.Provider>
    </RegieContext.Provider>
  );
}

async function fotoVerzoek(toegang: Toegang, id: string, foto: Blob | null): Promise<Antwoord> {
  try {
    const r = await fetch(`/api/foto/${encodeURIComponent(id)}`, {
      method: foto ? "PUT" : "DELETE",
      headers: { Authorization: `Bearer ${toegang.sleutel}`, "X-Afzender": toegang.werkplek },
      body: foto,
    });
    const b = (await r.json().catch(() => null)) as BerichtVanServer | null;
    if (b?.soort === "Uitgevoerd") return { uitgevoerd: true, volgnummer: b.volgnummer };
    if (b?.soort === "Geweigerd") return { uitgevoerd: false, reden: b.reden };
    return { uitgevoerd: false, reden: r.status === 404 ? "onbekende persoon" : `de server antwoordt ${r.status}` };
  } catch {
    return { uitgevoerd: false, reden: "Geen verbinding met de server" };
  }
}

async function bestandVerzoek(toegang: Toegang, bestand: File): Promise<string | { reden: string }> {
  try {
    const r = await fetch(`/api/bestand?naam=${encodeURIComponent(bestand.name)}`, {
      method: "POST",
      headers: { Authorization: `Bearer ${toegang.sleutel}`, "X-Afzender": toegang.werkplek },
      body: bestand,
    });
    const b = (await r.json().catch(() => null)) as { naam?: string; reden?: string } | null;
    if (r.ok && b?.naam) return b.naam;
    return { reden: b?.reden ?? (r.status === 413 ? "het bestand is te groot" : `de server antwoordt ${r.status}`) };
  } catch {
    return { reden: "Geen verbinding met de server" };
  }
}

function hoofdletter(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}
