// uitslagavond-tv — DaVinci Deck Shell:
// - Twin 720p Preview & Live viewers bovenaan (ingeklapt in Studio-modus)
// - Horizontale OBS/DaVinci Transportbalk eronder
// - Actieve werkruimte in het midden (Regie, Zaal & Camera, Stemmingen, Coalitie, Cijfers, Studio)
// - DaVinci onderste paginabalk + Systeem slide-over lade vanuit de statuspil
// - Pop-out monitor-venster op /monitors
import { useEffect, useState } from "react";
import { BarChart3, Camera, Layers, Palette, PieChart, Vote } from "lucide-react";
import { RegieBron, useRegie } from "./regie/regie";
import type { Toegang } from "./regie/regie";
import { voerUit } from "./regie/take";
import { actieVoorToets, doelVan } from "./regie/toetsen";
import { Monitoren } from "./deck/Monitoren";
import { TransportBalk } from "./deck/TransportBalk";
import { RegieWerkruimte } from "./deck/RegieWerkruimte";
import { ZaalCameraWerkruimte } from "./deck/ZaalCameraWerkruimte";
import { ZaalKaartWerkruimte } from "./deck/ZaalKaartWerkruimte";
import { StemmingenWerkruimte } from "./deck/StemmingenWerkruimte";
import { CoalitieWerkruimte } from "./deck/CoalitieWerkruimte";
import { MeerderheidWerkruimte } from "./deck/MeerderheidWerkruimte";
import { CijfersWerkruimte } from "./deck/CijfersWerkruimte";
import { StudioWerkruimte } from "./deck/StudioWerkruimte";
import { SysteemDrawer } from "./deck/SysteemDrawer";
import { VideowandLade } from "./deck/VideowandLade";
import { zichtbareWerkruimtes, type Pagina } from "./regie/uitzendmodus";

const PAGINA_ICONEN = {
  regie: Layers,
  zaal: Camera,
  stemmingen: Vote,
  coalitie: PieChart,
  cijfers: BarChart3,
  studio: Palette,
};

const OPSLAG = "uitslagavond.toegang";
const HOOGTE_KEY = "uitslagavond.monitorHoogte";

function leesToegang(): Toegang | null {
  try {
    const t = JSON.parse(localStorage.getItem(OPSLAG) ?? "null") as Toegang | null;
    if (t?.sleutel && t.werkplek) return t;
  } catch {
    // negeer ongeldige JSON
  }
  const sleutel = sessionStorage.getItem("uitslagavond.sleutel") || localStorage.getItem("uitslagavond.sleutel") || "";
  const werkplek = localStorage.getItem("uitslagavond.werkplek") || "";
  return sleutel && werkplek ? { sleutel, werkplek } : null;
}

export function App({ popoutMonitors = false }: { popoutMonitors?: boolean }) {
  const [toegang, setToegang] = useState<Toegang | null>(leesToegang);

  function meldAan(t: Toegang) {
    localStorage.setItem(OPSLAG, JSON.stringify(t));
    setToegang(t);
  }

  function afmelden() {
    localStorage.removeItem(OPSLAG);
    sessionStorage.removeItem("uitslagavond.sleutel");
    localStorage.removeItem("uitslagavond.sleutel");
    setToegang(null);
  }

  if (!toegang) {
    return <AanmeldScherm standaardWerkplek="Regie links" opAanmelden={meldAan} />;
  }

  return (
    <RegieBron toegang={toegang} afmelden={afmelden}>
      {popoutMonitors ? <PopoutMonitoren /> : <DeckShell />}
    </RegieBron>
  );
}

function PopoutMonitoren() {
  return (
    <div className="popout-shell">
      <Monitoren hoogte={600} opHoogte={() => {}} popout />
    </div>
  );
}

function DeckShell() {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const [gekozenPagina, setPagina] = useState<Pagina>("regie");
  const paginaTabs = zichtbareWerkruimtes(stand?.uitzendmodus);
  const pagina = paginaTabs.some((tab) => tab.id === gekozenPagina) ? gekozenPagina : "regie";
  const ps = stand?.uitzendmodus === "ProvincialeStaten";
  const [systeemOpen, setSysteemOpen] = useState(false);
  const [videowandOpen, setVideowandOpen] = useState(false);
  const [monitorHoogte, setMonitorHoogte] = useState<number>(() => {
    const opgeslagen = Number(localStorage.getItem(HOOGTE_KEY));
    if (Number.isFinite(opgeslagen) && opgeslagen >= 190 && opgeslagen <= 700) return opgeslagen;
    return Math.round(Math.min(360, Math.max(240, window.innerHeight * 0.36)));
  });

  function wijzigHoogte(h: number) {
    setMonitorHoogte(h);
    localStorage.setItem(HOOGTE_KEY, String(h));
  }

  // Globale sneltoetsen (Spatie = Take, X = Take out, Z = Kleur uit, 1-9 = Presets, A-H/Q-U/J-L = Camera, Ctrl+Z = Undo)
  // Enter triggert NOOIT Take.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const actie = actieVoorToets({
        key: e.key,
        shiftKey: e.shiftKey,
        ctrlKey: e.ctrlKey,
        metaKey: e.metaKey,
        altKey: e.altKey,
        doel: doelVan(e.target),
      });
      if (!actie) return;
      e.preventDefault();
      voerUit(regie, actie);
    };
    const updateTypt = () => {
      document.body.classList.toggle("typt", doelVan(document.activeElement) === "tekstveld");
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("focusin", updateTypt);
    window.addEventListener("focusout", updateTypt);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("focusin", updateTypt);
      window.removeEventListener("focusout", updateTypt);
    };
  }, [regie]);

  const inStudio = pagina === "studio";

  return (
    <div className="deck-shell">
      {!inStudio && (
        <>
          <Monitoren hoogte={monitorHoogte} opHoogte={wijzigHoogte} />
          <TransportBalk opOpenSysteem={() => setSysteemOpen(true)} opOpenVideowand={() => setVideowandOpen(true)} />
        </>
      )}

      <main className="deck-main" key={stand?.uitzendmodus}>
        {pagina === "regie" && <RegieWerkruimte opGaNaarZaal={() => setPagina("zaal")} />}
        {pagina === "zaal" && (ps ? <ZaalKaartWerkruimte /> : <ZaalCameraWerkruimte />)}
        {pagina === "stemmingen" && <StemmingenWerkruimte />}
        {pagina === "coalitie" && (ps
          ? <MeerderheidWerkruimte />
          : <CoalitieWerkruimte />)}
        {pagina === "cijfers" && <CijfersWerkruimte />}
        {pagina === "studio" && <StudioWerkruimte opTerug={() => setPagina("regie")} />}
      </main>

      {/* DaVinci onderste paginabalk */}
      <nav className="page-bar" aria-label="Werkruimtes">
        {paginaTabs.map(({ id, naam }) => {
          const Icoon = PAGINA_ICONEN[id];
          return (
            <button
              key={id}
              type="button"
              className={`page-tab${pagina === id ? " active" : ""}`}
              aria-current={pagina === id ? "page" : undefined}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setPagina(id)}
            >
              <Icoon size={14} />
              <span>{naam}</span>
              {id === "regie" && stand && stand.presets.length > 0 && (
                <span className="page-tab-badge">{stand.presets.length}</span>
              )}
            </button>
          );
        })}
      </nav>

      {systeemOpen && <SysteemDrawer opSluit={() => setSysteemOpen(false)} />}
      {videowandOpen && <VideowandLade opSluit={() => setVideowandOpen(false)} />}
    </div>
  );
}

function AanmeldScherm({
  standaardWerkplek,
  opAanmelden,
}: {
  standaardWerkplek: string;
  opAanmelden: (t: Toegang) => void;
}) {
  const [werkplek, setWerkplek] = useState(standaardWerkplek);
  const [sleutel, setSleutel] = useState("");

  function verstuur(e: React.FormEvent) {
    e.preventDefault();
    if (!werkplek.trim() || !sleutel.trim()) return;
    opAanmelden({ werkplek: werkplek.trim(), sleutel: sleutel.trim() });
  }

  return (
    <div className="login-screen">
      <form className="login-card" onSubmit={verstuur}>
        <div>
          <h1 style={{ fontSize: 18, fontWeight: 700 }}>uitslagavond-tv</h1>
          <p style={{ fontSize: 12.5, color: "var(--text-2)", marginTop: 3 }}>Regie-werkplek aanmelden</p>
        </div>
        <div className="field">
          <label htmlFor="login-werkplek">Werkplek</label>
          <input
            id="login-werkplek"
            className="input"
            value={werkplek}
            onChange={(e) => setWerkplek(e.target.value)}
            placeholder="Bijv. Regie links"
            autoFocus
          />
        </div>
        <div className="field">
          <label htmlFor="login-sleutel">Gedeelde sleutel</label>
          <input
            id="login-sleutel"
            className="input"
            type="password"
            value={sleutel}
            onChange={(e) => setSleutel(e.target.value)}
            placeholder="Sleutel van de server"
          />
        </div>
        <button type="submit" className="btn lg amber" disabled={!werkplek.trim() || !sleutel.trim()}>
          Verbinden
        </button>
      </form>
    </div>
  );
}
