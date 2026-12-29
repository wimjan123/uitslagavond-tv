// De schil van het dashboard: de schermen /uitzending, /ar, /redactie en /voorbereiden onder één
// balk. Voorbereiden bevat al het gereedschap: monitoren, transportbalk en de werkruimtes met de
// paginabalk onderin. /monitors is een los venster met alleen de monitoren.
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { Avond, Presentator } from "./deck/Avond";
import { ChartNoAxesCombined, BarChart3, Camera, Layers, Palette, PieChart, Vote } from "lucide-react";
import { RegieBron, useRegie } from "./regie/regie";
import type { Toegang } from "./regie/regie";
import { voerUit } from "./regie/take";
import { actieVoorToets, doelVan } from "./regie/toetsen";
import { Monitoren } from "./deck/Monitoren";
import { TransportBalk } from "./deck/TransportBalk";
import { SchermBalk, Storingsbalk } from "./deck/SchermBalk";
import { UitzendingScherm } from "./deck/UitzendingScherm";
import { Vangnet } from "./deck/Vangnet";
import { SCHERMEN, schermVanPad, toetsWerktIn, type Scherm } from "./regie/schermen";
import { zichtbareWerkruimtes, type Pagina } from "./regie/uitzendmodus";

const RegieWerkruimte = lazy(() => import("./deck/RegieWerkruimte").then((m) => ({ default: m.RegieWerkruimte })));
const ZaalCameraWerkruimte = lazy(() => import("./deck/ZaalCameraWerkruimte").then((m) => ({ default: m.ZaalCameraWerkruimte })));
const ZaalKaartWerkruimte = lazy(() => import("./deck/ZaalKaartWerkruimte").then((m) => ({ default: m.ZaalKaartWerkruimte })));
const StemmingenWerkruimte = lazy(() => import("./deck/StemmingenWerkruimte").then((m) => ({ default: m.StemmingenWerkruimte })));
const CoalitieWerkruimte = lazy(() => import("./deck/CoalitieWerkruimte").then((m) => ({ default: m.CoalitieWerkruimte })));
const MeerderheidWerkruimte = lazy(() => import("./deck/MeerderheidWerkruimte").then((m) => ({ default: m.MeerderheidWerkruimte })));
const CijfersWerkruimte = lazy(() => import("./deck/CijfersWerkruimte").then((m) => ({ default: m.CijfersWerkruimte })));
const StudioWerkruimte = lazy(() => import("./deck/StudioWerkruimte").then((m) => ({ default: m.StudioWerkruimte })));
const SysteemDrawer = lazy(() => import("./deck/SysteemDrawer").then((m) => ({ default: m.SysteemDrawer })));
const VideowandLade = lazy(() => import("./deck/VideowandLade").then((m) => ({ default: m.VideowandLade })));
const RedactieScherm = lazy(() => import("./deck/RedactieScherm").then((m) => ({ default: m.RedactieScherm })));

const LAAD_VAK = <div className="work-scroll" />;

const PAGINA_ICONEN = {
  regie: Layers,
  zaal: Camera,
  stemmingen: Vote,
  coalitie: PieChart,
  cijfers: BarChart3,
  avond: ChartNoAxesCombined,
  studio: Palette,
};

const OPSLAG = "uitslagavond.toegang";
const HOOGTE_KEY = "uitslagavond.monitorHoogte";
const SCHERM_KEY = "uitslagavond.scherm";

/** Het scherm van het adres, anders het laatste scherm van deze Werkplek, anders Uitzending. */
function beginScherm(): Scherm {
  return schermVanPad(location.pathname) ?? schermVanPad(localStorage.getItem(SCHERM_KEY) ?? "") ?? "uitzending";
}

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

  const meldAan = useCallback((t: Toegang) => {
    localStorage.setItem(OPSLAG, JSON.stringify(t));
    setToegang(t);
  }, []);

  const afmelden = useCallback(() => {
    localStorage.removeItem(OPSLAG);
    sessionStorage.removeItem("uitslagavond.sleutel");
    localStorage.removeItem("uitslagavond.sleutel");
    setToegang(null);
  }, []);

  if (!toegang) {
    return <AanmeldScherm standaardWerkplek="Regie links" opAanmelden={meldAan} />;
  }

  return (
    <RegieBron toegang={toegang} afmelden={afmelden}>
      {location.pathname === "/presentator" ? <Presentator /> : popoutMonitors ? <PopoutMonitoren /> : <DeckShell />}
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
  const [scherm, setScherm] = useState<Scherm>(beginScherm);
  const [voorbereidenOpen, setVoorbereidenOpen] = useState(scherm === "voorbereiden");
  const [systeemOpen, setSysteemOpen] = useState(false);
  const [videowandOpen, setVideowandOpen] = useState(false);

  useEffect(() => {
    if (scherm === "voorbereiden") setVoorbereidenOpen(true);
    localStorage.setItem(SCHERM_KEY, scherm);
    document.title = `${SCHERMEN.find((s) => s.id === scherm)?.naam} · uitslagavond-tv`;
    if (schermVanPad(location.pathname) !== scherm) history.pushState(null, "", `/${scherm}${location.search}`);
  }, [scherm]);

  useEffect(() => {
    const terug = () => setScherm(beginScherm());
    window.addEventListener("popstate", terug);
    return () => window.removeEventListener("popstate", terug);
  }, []);

  // Sneltoetsen: Spatie = Take, X = Uit beeld, 1 tot 9 = Presets. In Voorbereiden ook de camera en
  // de rest. Enter zet nooit iets live, en een toets die je vasthoudt telt één keer.
  const nu = useRef({ regie, scherm });
  nu.current = { regie, scherm };
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const { regie, scherm } = nu.current;
      const actie = actieVoorToets({
        key: e.key,
        shiftKey: e.shiftKey,
        ctrlKey: e.ctrlKey,
        metaKey: e.metaKey,
        altKey: e.altKey,
        doel: doelVan(e.target),
      });
      if (!actie || !toetsWerktIn(scherm, actie, regie.stand?.stand.presets)) return;
      e.preventDefault();
      if (!e.repeat) voerUit(regie, actie);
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
  }, []);

  return (
    <div className="deck-shell">
      <SchermBalk
        scherm={scherm}
        opScherm={setScherm}
        opSysteem={() => setSysteemOpen(true)}
        opVideowand={() => setVideowandOpen(true)}
      />
      <Storingsbalk />
      {(scherm === "uitzending" || scherm === "ar") && <Vangnet key={scherm}><UitzendingScherm kant={scherm} opVoorbereiden={() => setScherm("voorbereiden")} /></Vangnet>}
      {scherm === "redactie" && <Vangnet><Suspense fallback={LAAD_VAK}><RedactieScherm /></Suspense></Vangnet>}
      {(voorbereidenOpen || scherm === "voorbereiden") && <Voorbereiden zichtbaar={scherm === "voorbereiden"} />}
      {systeemOpen && <Suspense fallback={null}><SysteemDrawer opSluit={() => setSysteemOpen(false)} /></Suspense>}
      {videowandOpen && <Suspense fallback={null}><VideowandLade opSluit={() => setVideowandOpen(false)} /></Suspense>}
    </div>
  );
}

/** Deze werkruimtes luisteren zelf naar toetsen of melden wat er open staat: die stoppen buiten beeld. */
const STOPT_BUITEN_BEELD: readonly Pagina[] = ["cijfers", "studio", "stemmingen", "avond"];

/** Voorbereiden blijft achter de andere schermen bestaan, zodat een half ingevuld formulier er nog
 *  staat als de Regie even naar Uitzending gaat. */
function Voorbereiden({ zichtbaar }: { zichtbaar: boolean }) {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const [gekozenPagina, setPagina] = useState<Pagina>("regie");
  const paginaTabs = zichtbareWerkruimtes(stand?.uitzendmodus);
  const pagina = paginaTabs.some((tab) => tab.id === gekozenPagina) ? gekozenPagina : "regie";
  const ps = stand?.uitzendmodus === "ProvincialeStaten";
  const [monitorHoogte, setMonitorHoogte] = useState<number>(() => {
    const opgeslagen = Number(localStorage.getItem(HOOGTE_KEY));
    if (Number.isFinite(opgeslagen) && opgeslagen >= 190 && opgeslagen <= 700) return opgeslagen;
    return Math.round(Math.min(320, Math.max(220, window.innerHeight * 0.3)));
  });

  function wijzigHoogte(h: number) {
    setMonitorHoogte(h);
    localStorage.setItem(HOOGTE_KEY, String(h));
  }

  if (!zichtbaar && STOPT_BUITEN_BEELD.includes(pagina)) return null;
  const inStudio = pagina === "studio";

  return (
    <div className="voorbereiden" hidden={!zichtbaar}>
      {zichtbaar && !inStudio && (
        <>
          <Monitoren hoogte={monitorHoogte} opHoogte={wijzigHoogte} />
          <TransportBalk />
        </>
      )}

      <main className="deck-main" key={stand?.uitzendmodus}>
        <Vangnet key={pagina}>
          <Suspense fallback={LAAD_VAK}>
            {pagina === "regie" && <RegieWerkruimte opGaNaarZaal={() => setPagina("zaal")} />}
            {pagina === "zaal" && (ps ? <ZaalKaartWerkruimte /> : <ZaalCameraWerkruimte />)}
            {pagina === "stemmingen" && <StemmingenWerkruimte />}
            {pagina === "coalitie" && (ps ? <MeerderheidWerkruimte /> : <CoalitieWerkruimte />)}
            {pagina === "avond" && <Avond />}
            {pagina === "cijfers" && <CijfersWerkruimte />}
            {pagina === "studio" && <StudioWerkruimte opTerug={() => setPagina("regie")} />}
          </Suspense>
        </Vangnet>
      </main>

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
            </button>
          );
        })}
      </nav>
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
          <p style={{ fontSize: 14, color: "var(--text-2)", marginTop: 3 }}>Vul de naam van deze laptop in en de sleutel die je van de regie kreeg.</p>
        </div>
        <div className="field">
          <label htmlFor="login-werkplek">Naam van deze laptop</label>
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
          <label htmlFor="login-sleutel">Sleutel</label>
          <input
            id="login-sleutel"
            className="input"
            type="password"
            value={sleutel}
            onChange={(e) => setSleutel(e.target.value)}
            placeholder="Dezelfde voor iedereen"
          />
        </div>
        <button type="submit" className="btn lg amber" disabled={!werkplek.trim() || !sleutel.trim()}>
          Verbinden
        </button>
      </form>
    </div>
  );
}
