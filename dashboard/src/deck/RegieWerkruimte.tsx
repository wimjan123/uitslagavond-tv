// Regie-werkruimte (DaVinci Deck):
// Links: Media Pool (Presets) — visuele 16:9 kaarten + compacte lijst, directe zoekbalk,
//        drag-and-drop 1-9, en een Portal-contextmenu (nooit afgesneden!).
// Rechts: Directe Inspector — direct gekoppeld aan Preview (geen verwarrend 3e minischermpje):
//        standaard "Camera blijft lopen" zodat je een Graphic direct over een lopend pannetje legt.
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  Camera,
  ChevronDown,
  Copy,
  Edit3,
  LayoutGrid,
  List,
  MoreHorizontal,
  Pencil,
  Plus,
  Save,
  Search,
  Send,
  Sparkles,
  Tablet,
  Trash2,
} from "lucide-react";
import { sjabloonNaam } from "../graphic";
import { beginConcept, bekijk, bewaren, klaarzetten, laadPreset, laadProvincie, nieuwConcept, volgPresets, wijzig } from "../presets/inspectorconcept";
import type { Keuzelijst, Sjabloonkeuze, Wijziging } from "../presets/inspectorconcept";
import { filterPresets, GROEPEN, nummerTekst, presetInhoud, presetTitel, statusVan } from "../presets/presets";
import type { Groep } from "../presets/presets";
import { PresetBeeld } from "../presets/PresetBeeld";
import {
  BOVEN_HET_PANEEL,
  BOVEN_HET_PANEEL_NAAM,
  coalitieGroepNaam,
  gerichteBewegingNaam,
} from "../regie/camerarit";
import type { Camerakeus } from "../regie/camerarit";
import { biedHerstel } from "../regie/herstel";
import { Miniatuur } from "./Miniatuur";
import { TK_MEERDERHEID } from "../coalitie/meerderheid";
import { useRegie } from "../regie/regie";
import { useSvgkaart } from "../regie/svgkaart";
import { PRESETS, zetKeuzeKlaar } from "../regie/take";
import {
  PROVINCIEBALK,
  filterOpOnderdeel,
  onderdeelPillen,
  provincieStatus,
} from "../regie/provinciebalk";
import type { Onderdeelfilter } from "../regie/provinciebalk";
import type { Onderdeel } from "../typen/Onderdeel";
import { lijst as sjablonenLijst } from "../vormgeving/sjablonen";
import type { OvergangSoort } from "../typen/OvergangSoort";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Svgkaart } from "../typen/Svgkaart";

const BLIJF = "blijf";
const KLAAR_BIJ = "inspector";

const CAMERA_GROEPEN: { soort: Camerakeus["soort"]; label: string }[] = [
  { soort: "Partijbeweging", label: "Bewegingen naar de Partij" },
  { soort: "Stoelbeweging", label: "Bewegingen naar de Stoel" },
  { soort: "Zaalbeweging", label: "Zetelverdeling-bewegingen" },
  { soort: "Coalitiebeweging", label: "Coalitie & meerderheid" },
  { soort: "Paneelbeweging", label: "Bewegingen boven het paneel" },
  { soort: "Standpunt", label: "Standpunten" },
  { soort: "Camerarit", label: "Cameraritten" },
];

function cameraLabelKort(stand: Stand, letter: string | undefined): string {
  if (!letter) return "";
  if (letter === BLIJF) return "Loopt door";
  if (letter === BOVEN_HET_PANEEL) return BOVEN_HET_PANEEL_NAAM;
  const gericht = gerichteBewegingNaam(letter, stand.zaalplattegrond);
  if (gericht) return gericht;
  const sp = stand.standpunten.find((p) => p.letter === letter);
  if (sp) return sp.toets ?? (sp.letter.length === 1 ? sp.letter : sp.naam);
  const rit = stand.cameraritten.find((r) => r.letter === letter);
  if (rit) return rit.toets ?? rit.letter;
  return letter;
}

const VASTE_TEMPLATES: { id: Sjabloonkeuze; naam: string; groep: string }[] = [
  { id: "Titelkaart", naam: "Titelkaart", groep: "Naambalk" },
  { id: "Zetelverdeling", naam: "Zetelverdeling", groep: "Zaal, balk of staven" },
  { id: "WinstEnVerlies", naam: "Winst en verlies", groep: "Verschil" },
  { id: "PartijUitgelicht", naam: "Partij uitgelicht", groep: "Focus partij" },
  { id: "Persoonskaart", naam: "Persoonskaart", groep: "Kamerlid" },
  { id: "Kabinetsstand", naam: "Meerderheid", groep: "Kabinet in beide Kamers" },
];

const zetelvormen = [
  { id: "Zetelverdeling", naam: "Zaal" },
  { id: "Zetelbalk", naam: "Balk" },
  { id: "UitslagPerPartij", naam: "Staven" },
] as const;

interface MenuPositie {
  preset: Preset;
  titel: string;
  top: number;
  left: number;
}

export function RegieWerkruimte({ opGaNaarZaal }: { opGaNaarZaal: () => void }) {
  const regie = useRegie();
  const svgkaart = useSvgkaart(regie.sleutel);
  const stand = regie.stand?.stand;
  const ps = stand?.uitzendmodus === "ProvincialeStaten";

  // Media Pool UI state
  const [weergave, setWeergave] = useState<"kaarten" | "lijst">(() =>
    localStorage.getItem("deck-pool-view") === "lijst" ? "lijst" : "kaarten",
  );
  const [groep, setGroep] = useState<Groep | null>(null);
  const [onderdeelFilter, setOnderdeelFilter] = useState<Onderdeelfilter>(null);
  const [alleenTablet, setAlleenTablet] = useState(false);
  const [zoek, setZoek] = useState("");
  const [menuPos, setMenuPos] = useState<MenuPositie | null>(null);
  const [hernoemNr, setHernoemNr] = useState<number | null>(null);
  const [hernoemTekst, setHernoemTekst] = useState("");
  const [sleepNr, setSleepNr] = useState<number | null>(null);
  const [doelNr, setDoelNr] = useState<number | null>(null);

  // De Inspector: wat er openstaat, en wat hij daarvan toont
  const [concept, setConcept] = useState(beginConcept);
  const beeld = useMemo(() => (stand ? bekijk(concept, stand) : null), [concept, stand]);
  // verslepen of wissen, hier of op een andere Werkplek, geeft Presets een ander nummer
  const presets = stand?.presets;
  const vorigePresets = useRef(presets);
  useEffect(() => {
    const vorige = vorigePresets.current;
    vorigePresets.current = presets;
    if (vorige && presets) setConcept((c) => volgPresets(c, vorige, presets));
  }, [presets]);
  const [nieuwePersoon, setNieuwePersoon] = useState("");
  const [persoonOpslaan, setPersoonOpslaan] = useState(false);

  const portalRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    localStorage.setItem("deck-pool-view", weergave);
  }, [weergave]);

  useEffect(() => {
    if (!menuPos) return;
    const sluit = (e: MouseEvent) => {
      if (portalRef.current && !portalRef.current.contains(e.target as Node)) setMenuPos(null);
    };
    const sluitScroll = () => setMenuPos(null);
    window.addEventListener("mousedown", sluit);
    window.addEventListener("scroll", sluitScroll, true);
    window.addEventListener("resize", sluitScroll);
    return () => {
      window.removeEventListener("mousedown", sluit);
      window.removeEventListener("scroll", sluitScroll, true);
      window.removeEventListener("resize", sluitScroll);
    };
  }, [menuPos]);

  const eigenSjablonen = useMemo(() => {
    if (!stand) return [];
    return sjablonenLijst(stand.sjablonen).filter((r) => r.soort === "eigen").map((r) => r.sjabloon);
  }, [stand?.sjablonen]);

  const zichtbarePresets = useMemo(() => {
    if (!stand) return [];
    const basis = ps
      ? filterOpOnderdeel(filterPresets(stand.presets, null, alleenTablet), stand, onderdeelFilter)
      : filterPresets(stand.presets, groep, alleenTablet);
    const q = zoek.trim().toLowerCase();
    if (!q) return basis;
    return basis.filter(
      (p) =>
        presetTitel(p, stand).toLowerCase().includes(q) ||
        nummerTekst(p).toLowerCase() === q ||
        (!p.zonder_graphic && sjabloonNaam(p.graphic, stand.sjablonen).toLowerCase().includes(q)),
    );
  }, [stand?.presets, stand?.sjablonen, stand?.cijfers, stand?.standpunten, groep, onderdeelFilter, alleenTablet, zoek, ps]);

  const pillen = useMemo(
    () => (stand && ps ? onderdeelPillen(stand.presets, stand) : []),
    [stand?.presets, stand?.cijfers, stand?.standpunten, ps],
  );

  function zet(w: Wijziging) {
    if (stand) setConcept((c) => wijzig(c, stand, w));
  }

  function openMenuVoor(e: React.MouseEvent<HTMLButtonElement>, p: Preset, titel: string) {
    e.stopPropagation();
    const rect = e.currentTarget.getBoundingClientRect();
    const menuHoogte = 200;
    const menuBreedte = 216;
    const pastOnder = rect.bottom + menuHoogte < window.innerHeight - 12;
    const top = pastOnder ? rect.bottom + 4 : Math.max(8, rect.top - menuHoogte - 4);
    const left = Math.max(8, Math.min(window.innerWidth - menuBreedte - 8, rect.right - menuBreedte));
    setMenuPos({ preset: p, titel, top, left });
  }

  const presetActies = useRef({
    verplaats: (_van: number, _naar: number) => {},
    klik: (_p: Preset) => {},
    menu: (_e: React.MouseEvent<HTMLButtonElement>, _p: Preset, _titel: string) => {},
    hernoemKlaar: (_p: Preset) => {},
  });
  presetActies.current = { verplaats, klik: (p) => void klikPreset(p), menu: openMenuVoor, hernoemKlaar: (p) => void rondHernoemenAf(p) };

  const sleepNrRef = useRef<number | null>(null);
  sleepNrRef.current = sleepNr;
  const opSleepStart = useCallback((nr: number) => setSleepNr(nr), []);
  const opSleepOver = useCallback((nr: number) => setDoelNr(nr), []);
  const opSleepLeave = useCallback((nr: number) => setDoelNr((d) => (d === nr ? null : d)), []);
  const opDrop = useCallback((nr: number) => {
    const van = sleepNrRef.current;
    if (van !== null) presetActies.current.verplaats(van, nr);
    setSleepNr(null);
    setDoelNr(null);
  }, []);
  const opSleepEind = useCallback(() => {
    setSleepNr(null);
    setDoelNr(null);
  }, []);
  const opKaartKlik = useCallback((p: Preset) => presetActies.current.klik(p), []);
  const opKaartMenu = useCallback((e: React.MouseEvent<HTMLButtonElement>, p: Preset, titel: string) => presetActies.current.menu(e, p, titel), []);
  const opHernoemKlaar = useCallback((p: Preset) => presetActies.current.hernoemKlaar(p), []);
  const opHernoemAnnuleer = useCallback(() => setHernoemNr(null), []);

  function laadPresetInInspector(p: Preset) {
    if (stand) setConcept((c) => laadPreset(c, stand, p));
  }

  function startNieuw() {
    setConcept(nieuwConcept);
  }

  /** Eén klik op de provinciebalk: de betrouwbaarste set in staven op het Kaart-Standpunt in
   * Preview en open in de Inspector; zonder cijfers van 2027 (en bij NL) een neutrale zoom. */
  async function klikProvincie(o: Onderdeel | null) {
    if (!stand) return;
    setConcept((c) => laadProvincie(c, stand, o));
    await zetKeuzeKlaar(regie, { soort: "ZetProvincieKlaar", provincie: o ?? undefined });
  }

  async function klikPreset(p: Preset) {
    if (hernoemNr === p.nummer) return;
    laadPresetInInspector(p);
    await zetKeuzeKlaar(regie, { soort: "ZetPresetKlaar", nummer: p.nummer });
  }

  async function zetKlaarUitInspector() {
    if (!stand) return;
    for (const opdracht of klaarzetten(concept, stand)) {
      if (opdracht.soort === "ZetPresetKlaar" || opdracht.soort === "ZetArKlaar") await zetKeuzeKlaar(regie, opdracht);
      else await regie.stuur(opdracht, KLAAR_BIJ);
    }
  }

  async function bewaarUitInspector() {
    const opdracht = stand && bewaren(concept, stand);
    if (opdracht) await regie.stuur(opdracht, KLAAR_BIJ);
  }

  async function wisPresetMetUndo(p: Preset) {
    const a = await regie.stuur({ soort: "WisPreset", nummer: p.nummer }, PRESETS);
    if (!a.uitgevoerd) return;
    biedHerstel({
      tekst: "Preset gewist",
      wat: presetTitel(p, stand),
      knop: "Terugzetten",
      geldig: () => true,
      doe: (r) =>
        void r.stuur(
          {
            soort: "BewaarPresetUitgebreid",
            naam: p.naam,
            ...presetInhoud(p),
          },
          PRESETS,
        ),
    });
  }

  async function dupliceerPreset(p: Preset) {
    await regie.stuur(
      {
        soort: "BewaarPresetUitgebreid",
        naam: `${presetTitel(p, stand)} (kopie)`,
        ...presetInhoud(p),
      },
      PRESETS,
    );
  }

  async function rondHernoemenAf(p: Preset) {
    const nieuw = hernoemTekst.trim();
    setHernoemNr(null);
    await regie.stuur(
      {
        soort: "BewerkPreset",
        nummer: p.nummer,
        naam: nieuw || undefined,
        ...presetInhoud(p),
        zonder_graphic: !!p.zonder_graphic,
      },
      PRESETS,
    );
  }

  function verplaats(vanNummer: number, naarNummer: number) {
    if (vanNummer === naarNummer) return;
    void regie.stuur({ soort: "VerplaatsPreset", nummer: vanNummer, naar: naarNummer }, PRESETS);
  }

  if (!stand || !beeld) {
    return (
      <div className="work-scroll" style={{ display: "flex", alignItems: "center", justifyContent: "center", color: "var(--text-3)" }}>
        Wachten op server…
      </div>
    );
  }

  const { camera } = beeld;
  const zetels = zetelvormen.some((v) => beeld.sjabloon === v.id);
  const provincie = beeld.onderdeel?.waarde.startsWith("PV");

  return (
    <div className="regie-split">
      {/* LINKS: Media Pool (Presets) */}
      <section className="media-pool" aria-label="Media Pool Presets">
        <div className="pane-head">
          <div className="pane-title">
            <span>Presets</span>
            <span className="mono" style={{ fontSize: 12, color: "var(--text-3)" }}>
              {zichtbarePresets.length}/{stand.presets.length}
            </span>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <div style={{ position: "relative", display: "flex", alignItems: "center" }}>
              <Search size={12} style={{ position: "absolute", left: 7, color: "var(--text-3)", pointerEvents: "none" }} />
              <input
                className="input sm"
                style={{ width: 136, paddingLeft: 24 }}
                value={zoek}
                onChange={(e) => setZoek(e.target.value)}
                placeholder="Zoek…"
                aria-label="Zoek in Presets"
              />
            </div>
            <div className="seg" role="group" aria-label="Weergave Presets">
              <button
                type="button"
                className={weergave === "kaarten" ? "active" : ""}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setWeergave("kaarten")}
                title="Visuele 16:9 kaarten"
              >
                <LayoutGrid size={13} />
              </button>
              <button
                type="button"
                className={weergave === "lijst" ? "active" : ""}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setWeergave("lijst")}
                title="Compacte lijst"
              >
                <List size={13} />
              </button>
            </div>
            <button
              type="button"
              className="btn sm amber"
              onMouseDown={(e) => e.preventDefault()}
              onClick={startNieuw}
            >
              <Plus size={13} />
              Nieuw
            </button>
          </div>
        </div>

        {ps && (
          <div className="provinciebalk" role="toolbar" aria-label="Provinciebalk: één klik zet een Provincie klaar in Preview">
            {PROVINCIEBALK.map((v) => {
              const st = provincieStatus(stand, v.onderdeel);
              const stip = st.stip === "uitslag" ? " ok" : st.stip === "voorlopig" ? " warn" : "";
              const uitleg = v.onderdeel
                ? `${v.naam} · ${st.soort ?? "nog geen cijfers van 2027: neutrale zoom"}`
                : "Heel Nederland · neutrale zoom";
              return (
                <button
                  key={v.code}
                  type="button"
                  className={`provinciebalk-vak${v.onderdeel ? "" : " nl"}${st.live ? " is-live" : ""}${st.klaar ? " is-preview" : ""}`}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => void klikProvincie(v.onderdeel)}
                  title={uitleg}
                  aria-label={uitleg}
                >
                  <span className="provinciebalk-code">{v.code}</span>
                  {st.stip !== null && <span className={`dot${stip}`} aria-hidden="true" />}
                </button>
              );
            })}
          </div>
        )}

        <div className="pool-toolbar">
          {ps ? (
          <div className="filter-pills" role="group" aria-label="Presets per onderdeel">
            <button
              type="button"
              className={`filter-pill${onderdeelFilter === null ? " active" : ""}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setOnderdeelFilter(null)}
            >
              Alle
            </button>
            {pillen.map((p) => (
              <button
                key={p.filter}
                type="button"
                className={`filter-pill${onderdeelFilter === p.filter ? " active" : ""}`}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setOnderdeelFilter(p.filter)}
                title={p.titel}
              >
                {p.label}
              </button>
            ))}
          </div>
          ) : (
          <div className="filter-pills">
            <button
              type="button"
              className={`filter-pill${groep === null ? " active" : ""}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setGroep(null)}
            >
              Alle
            </button>
            {GROEPEN.filter((g) => !ps || g !== "Stemmingen").map((g) => (
              <button
                key={g}
                type="button"
                className={`filter-pill${groep === g ? " active" : ""}`}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setGroep(g)}
              >
                {ps && g === "Coalitiebouwer" ? "Meerderheidsbouwer" : g}
              </button>
            ))}
          </div>
          )}
          <button
            type="button"
            className={`btn sm${alleenTablet ? " active" : " ghost"}`}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setAlleenTablet((v) => !v)}
            title="Alleen Presets voor de Presentator-tablet tonen"
          >
            <Tablet size={12} />
            Tablet
          </button>
        </div>

        {regie.melding?.bij === PRESETS && (
          <div style={{ padding: "8px 12px 0" }}>
            <div className="melding-balk">{regie.melding.tekst}</div>
          </div>
        )}

        <div className="pool-scroll">
          {zichtbarePresets.length === 0 ? (
            <div style={{ padding: "36px 16px", textAlign: "center", color: "var(--text-3)", display: "flex", flexDirection: "column", alignItems: "center", gap: 10 }}>
              <span>{zoek ? "Geen Presets gevonden voor deze zoekterm." : "Geen Presets in deze selectie."}</span>
              <button type="button" className="btn sm" onClick={startNieuw}>
                <Plus size={13} /> Maak eerste Graphic
              </button>
            </div>
          ) : weergave === "kaarten" ? (
            <div className="preset-grid">
              {zichtbarePresets.map((p) => {
                const st = statusVan(p, stand);
                const titel = presetTitel(p, stand);
                const sjabloon = p.zonder_graphic ? "Zaal" : sjabloonNaam(p.graphic, stand.sjablonen);
                const camLabel = p.standpunt ? cameraLabelKort(stand, p.standpunt) : undefined;
                return (
                  <PresetKaart
                    key={p.nummer}
                    preset={p}
                    titel={titel}
                    sjabloonLabel={sjabloon}
                    cameraLabel={camLabel}
                    stand={stand}
                    kaart={svgkaart}
                    live={st.live}
                    klaar={st.klaar}
                    geselecteerd={beeld.nummer === p.nummer}
                    hernoemt={hernoemNr === p.nummer}
                    hernoemTekst={hernoemNr === p.nummer ? hernoemTekst : ""}
                    sleept={sleepNr === p.nummer}
                    doel={doelNr === p.nummer && sleepNr !== p.nummer}
                    opSleepStart={opSleepStart}
                    opSleepOver={opSleepOver}
                    opSleepLeave={opSleepLeave}
                    opDrop={opDrop}
                    opSleepEind={opSleepEind}
                    opKlik={opKaartKlik}
                    opMenu={opKaartMenu}
                    opHernoemTekst={setHernoemTekst}
                    opHernoemKlaar={opHernoemKlaar}
                    opHernoemAnnuleer={opHernoemAnnuleer}
                  />
                );
              })}
            </div>
          ) : (
            <div className="preset-list">
              {zichtbarePresets.map((p) => {
                const st = statusVan(p, stand);
                const titel = presetTitel(p, stand);
                const sjabloon = p.zonder_graphic ? "Stoelbeeld / Camera" : sjabloonNaam(p.graphic, stand.sjablonen);
                const camLabel = p.standpunt ? cameraLabelKort(stand, p.standpunt) : undefined;
                return (
                  <PresetRij
                    key={p.nummer}
                    preset={p}
                    titel={titel}
                    sjabloonLabel={sjabloon}
                    cameraLabel={camLabel}
                    stand={stand}
                    kaart={svgkaart}
                    live={st.live}
                    klaar={st.klaar}
                    geselecteerd={beeld.nummer === p.nummer}
                    opSleepStart={opSleepStart}
                    opSleepOver={opSleepOver}
                    opDrop={opDrop}
                    opKlik={opKaartKlik}
                    opMenu={opKaartMenu}
                  />
                );
              })}
            </div>
          )}
        </div>
      </section>

      {/* RECHTS: Directe Inspector — direct gekoppeld aan de grote Preview-monitor linksboven */}
      <aside className="inspector-pane" aria-label="Directe Inspector">
        <div className="pane-head">
          <div className="pane-title">
            <span>{beeld.nummer !== null ? `Preset ${nummerTekst({ nummer: beeld.nummer })}` : "Nieuwe Graphic"}</span>
          </div>
          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className="btn sm ghost"
              onMouseDown={(e) => e.preventDefault()}
              onClick={opGaNaarZaal}
              title="Alleen stoelen of camera instellen"
            >
              <Sparkles size={12} />
              Alleen stoelen
            </button>
            {beeld.nummer !== null && (
              <button
                type="button"
                className="btn sm ghost"
                onMouseDown={(e) => e.preventDefault()}
                onClick={startNieuw}
              >
                Nieuw
              </button>
            )}
          </div>
        </div>

        <div className="inspector-scroll">
          {regie.melding?.bij === KLAAR_BIJ && <div className="melding-balk">{regie.melding.tekst}</div>}

          {/* Zichtbare 1-klik schakelaar: Camera blijft lopen vs. passende beweging/Standpunt */}
          {beeld.uitleg && <p className="uz-uitleg">{beeld.uitleg}</p>}
          {camera && <div className="field">
            <label>Camera bij deze Graphic</label>
            <div className="seg" style={{ width: "100%" }}>
              <button
                type="button"
                style={{ flex: 1 }}
                className={camera.modus === "blijf" ? "active preview" : ""}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => zet({ camera: "blijf" })}
                title="Legt de Graphic over het lopende beeld/pannetje heen zonder de camera te stoppen"
              >
                Camera blijft lopen
              </button>
              <button
                type="button"
                style={{ flex: 1 }}
                className={camera.modus === "kies" ? "active amber" : ""}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => zet({ camera: "kies" })}
                title="Schakel bij Take mee naar een passende beweging, Standpunt of Camerarit"
              >
                {camera.profiel === "Partij"
                  ? "Naar Partij"
                  : camera.profiel === "PersoonMetStoel"
                    ? "Naar Stoel"
                    : camera.profiel === "HeleZaal"
                      ? "Zetelverdeling"
                      : camera.profiel === "CoalitieZaal"
                        ? `Coalitie & ${stand.zaalplattegrond?.meerderheid ?? TK_MEERDERHEID}`
                        : camera.profiel === "BovenPaneel"
                          ? "Boven paneel"
                          : "Wissel camera"}
              </button>
            </div>
            {camera.modus === "sjabloon" && <small className="muted">De camera volgt het Sjabloon.</small>}
            {camera.modus === "kies" && (
              <>
                <select
                  className="select sm"
                  style={{ marginTop: 4 }}
                  value={camera.keuze}
                  onChange={(e) => zet({ standpunt: e.target.value })}
                  aria-label="Kies passende camerabeweging of Standpunt"
                >
                  {CAMERA_GROEPEN.filter((g) => camera.opties.some((o) => o.soort === g.soort)).map((g) => ({
                    ...g,
                    label: g.soort === "Coalitiebeweging" ? coalitieGroepNaam(stand.zaalplattegrond) : g.label,
                  })).map((g) => (
                    <optgroup key={g.soort} label={g.label}>
                      {camera.opties
                        .filter((o) => o.soort === g.soort)
                        .map((o) => (
                          <option key={o.letter} value={o.letter}>
                            {o.tekst}
                          </option>
                        ))}
                    </optgroup>
                  ))}
                </select>
                {camera.opties.find((o) => o.letter === camera.keuze)?.toelichting && (
                  <span style={{ fontSize: 12, color: "var(--text-3)", marginTop: 2 }}>
                    {camera.opties.find((o) => o.letter === camera.keuze)?.toelichting}
                  </span>
                )}
              </>
            )}
          </div>}

          {/* Sjabloonkiezer */}
          {beeld.heeftGraphic && (
            <div className="field">
              <label>Sjabloon</label>
              <div className="tpl-grid">
                {VASTE_TEMPLATES.filter((t) => ps || t.id !== "Kabinetsstand").map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={`tpl-tile${beeld.sjabloon === t.id || (zetels && t.id === "Zetelverdeling") ? " active" : ""}`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => zet({ sjabloon: provincie && t.id === "Zetelverdeling" ? "UitslagPerPartij" : t.id })}
                  >
                    <span className="tpl-tile-name">{t.naam}</span>
                    <span className="tpl-tile-sub">
                      {ps && t.id === "Persoonskaart" ? "Eigen persoon" : provincie && t.id === "Zetelverdeling" ? "Provincie in staven" : t.groep}
                    </span>
                  </button>
                ))}
                {eigenSjablonen.map((s) => {
                  const id: Sjabloonkeuze = `eigen:${s.id}`;
                  return (
                    <button
                      key={id}
                      type="button"
                      className={`tpl-tile${beeld.sjabloon === id ? " active" : ""}`}
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => zet({ sjabloon: id })}
                    >
                      <span className="tpl-tile-name">{s.naam}</span>
                      <span className="tpl-tile-sub">Eigen sjabloon</span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {zetels && !(provincie && beeld.sjabloon === "UitslagPerPartij") && (
            <div className="seg" role="group" aria-label="Weergave van de zetelverdeling">
              {zetelvormen.filter((v) => !provincie || v.id === "UitslagPerPartij" || v.id === beeld.sjabloon).map((v) => (
                <button key={v.id} type="button" className={v.id === beeld.sjabloon ? "active amber" : ""}
                  aria-pressed={v.id === beeld.sjabloon} onClick={() => zet({ sjabloon: v.id })}>{v.naam}</button>
              ))}
            </div>
          )}

          {/* Dynamische invulvelden met backend-maxLength */}
          {beeld.titel && (
            <>
              <div className="field">
                <label htmlFor="insp-kop">
                  <span>Kop</span>
                  <span className="mono" style={{ fontSize: 12, color: "var(--text-3)" }}>{beeld.titel.kop.length}/80</span>
                </label>
                <input
                  id="insp-kop"
                  className="input"
                  maxLength={80}
                  value={beeld.titel.kop}
                  onChange={(e) => zet({ kop: e.target.value })}
                  placeholder="Bijv. Voorlopige uitslag"
                />
              </div>
              <div className="field">
                <label htmlFor="insp-regel">
                  <span>Tweede regel</span>
                  <span className="mono" style={{ fontSize: 12, color: "var(--text-3)" }}>{beeld.titel.regel.length}/120</span>
                </label>
                <input
                  id="insp-regel"
                  className="input"
                  maxLength={120}
                  value={beeld.titel.regel}
                  onChange={(e) => zet({ regel: e.target.value })}
                  placeholder="Optioneel"
                />
              </div>
            </>
          )}

          {beeld.onderdeel && (
            <div className="field">
              <label htmlFor="insp-onderdeel">Onderdeel</label>
              <select
                id="insp-onderdeel"
                className="select"
                value={beeld.onderdeel.waarde}
                onChange={(e) => zet({
                  onderdeel: e.target.value as Onderdeel,
                  ...(zetels && e.target.value.startsWith("PV") && { sjabloon: "UitslagPerPartij" }),
                })}
              >
                <Opties van={beeld.onderdeel} />
              </select>
            </div>
          )}

          {beeld.set && (
            <div className="field">
              <label htmlFor="insp-set">Cijferset</label>
              <select id="insp-set" className="select" value={beeld.set.waarde} onChange={(e) => zet({ set: e.target.value })}>
                <Opties van={beeld.set} />
              </select>
              {beeld.set.melding && <small className="muted">{beeld.set.melding}</small>}
            </div>
          )}

          {beeld.restzetel && (
            <label className="cijfers-restzetelkeuze">
              <input type="checkbox" checked={beeld.restzetel.aan} onChange={(e) => zet({ restzetel: e.target.checked })} />
              Toon de laatste restzetel
            </label>
          )}

          {beeld.kabinetsteller && (
            <>
              <label className="cijfers-restzetelkeuze">
                <input type="checkbox" checked={beeld.kabinetsteller.aan} onChange={(e) => zet({ kabinetsteller: e.target.checked })} />
                Kabinetsteller rechtsboven
              </label>
              {beeld.kabinetsteller.aan && <small className="muted">{beeld.kabinetsteller.telling}</small>}
            </>
          )}

          {beeld.kabinetsstand && (
            <div className="field">
              <small className="muted">{beeld.kabinetsstand.telling}</small>
            </div>
          )}

          {beeld.indeling && (
            <div className="field">
              <label>Indeling</label>
              <div className="seg">
                {beeld.indeling.opties.map((o) => (
                  <button
                    key={o.id}
                    type="button"
                    className={beeld.indeling?.waarde === o.id ? "active amber" : ""}
                    onClick={() => zet({ indeling: o.id })}
                  >
                    {o.naam}
                  </button>
                ))}
              </div>
            </div>
          )}

          {beeld.tweede && (
            <div className="field">
              <label htmlFor="insp-set2">{beeld.tweede.label}</label>
              <select id="insp-set2" className="select" value={beeld.tweede.waarde} onChange={(e) => zet({ tweede: e.target.value })}>
                <Opties van={beeld.tweede} />
              </select>
            </div>
          )}

          {beeld.partij && (
            <div className="field">
              <label htmlFor="insp-partij">Partij</label>
              <select id="insp-partij" className="select" value={beeld.partij.waarde} onChange={(e) => zet({ partij: e.target.value })}>
                <Opties van={beeld.partij} />
              </select>
            </div>
          )}

          {beeld.verloopgrafiek && (
            <label className="cijfers-restzetelkeuze" title="Compacte kolommen voor de laatste drie verkiezingen en nu; verbergt zich zonder historische sets">
              <input type="checkbox" checked={beeld.verloopgrafiek.aan} onChange={(e) => zet({ verloopgrafiek: e.target.checked })} />
              Verloopgrafiek linksonder
            </label>
          )}

          {beeld.persoon && (
            <>
              <div className="field">
                <label>Persoon</label>
                {!beeld.persoon.alleenEigen && <div className="seg" style={{ marginBottom: 4 }}>
                  <button
                    type="button"
                    className={beeld.persoon.soort === "Kamerlid" ? "active amber" : ""}
                    onClick={() => zet({ wieSoort: "Kamerlid" })}
                  >
                    Kamerlid
                  </button>
                  <button
                    type="button"
                    className={beeld.persoon.soort === "Eigen" ? "active amber" : ""}
                    onClick={() => zet({ wieSoort: "Eigen" })}
                  >
                    Eigen persoon
                  </button>
                </div>}
                <select className="select" aria-label="Persoon" value={beeld.persoon.waarde} onChange={(e) => zet({ wie: e.target.value })}>
                  <Opties van={beeld.persoon} />
                </select>
              </div>
              {beeld.persoon.alleenEigen && <div className="field">
                <label htmlFor="insp-persoon-nieuw">Eigen persoon toevoegen</label>
                <div className="persoon-toevoegen">
                  <input id="insp-persoon-nieuw" className="input" placeholder="Naam" maxLength={60}
                    value={nieuwePersoon} onChange={(e) => setNieuwePersoon(e.target.value)} />
                  <button type="button" className="btn sm" disabled={!nieuwePersoon.trim() || persoonOpslaan}
                    onClick={async () => {
                      setPersoonOpslaan(true);
                      try {
                        const a = await regie.stuur({
                          soort: "BewaarPersoon",
                          persoon: { id: "", naam: nieuwePersoon.trim(), foto: false, regel: "" },
                        }, KLAAR_BIJ);
                        if (a.uitgevoerd) {
                          zet({ wie: `p${a.volgnummer}` });
                          setNieuwePersoon("");
                        }
                      } finally {
                        setPersoonOpslaan(false);
                      }
                    }}
                  >
                    Voeg toe
                  </button>
                </div>
              </div>}
              <div className="field">
                <label htmlFor="insp-p-regel">Ondertekst</label>
                <input id="insp-p-regel" className="input" maxLength={80} value={beeld.persoon.regel} onChange={(e) => zet({ regel: e.target.value })} placeholder="Bijv. Fractievoorzitter" />
              </div>
            </>
          )}

          {beeld.eigenVelden.map((v) => (
            <div className="field" key={v.naam}>
              <label>{v.naam}</label>
              <input
                className="input"
                maxLength={120}
                value={v.waarde}
                onChange={(e) => zet({ eigen: { [v.naam]: e.target.value } })}
              />
            </div>
          ))}

          {/* 1-laags uitklapbare Overgang & Preset-naam */}
          <details className="deck-fold">
            <summary>
              <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <Camera size={13} />
                Overgang & Preset-naam
              </span>
              <ChevronDown size={13} />
            </summary>
            <div className="deck-fold-body">
              <div className="field">
                <label htmlFor="insp-pnaam">Naam in Media Pool</label>
                <input
                  id="insp-pnaam"
                  className="input sm"
                  maxLength={80}
                  value={beeld.naam}
                  onChange={(e) => zet({ naam: e.target.value })}
                  placeholder="Optioneel (anders titel van Graphic)"
                />
              </div>

              <div className="field">
                <label>Overgang bij Take</label>
                <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                  <select
                    className="select sm"
                    value={beeld.overgang}
                    onChange={(e) => zet({ overgang: e.target.value as OvergangSoort | "" })}
                  >
                    <option value="">Volg transportbalk</option>
                    <option value="Bewegen">Beweeg</option>
                    <option value="Overvloeien">Fade (Overvloeien)</option>
                    <option value="Knippen">Knip</option>
                  </select>
                  {beeld.overgang === "Overvloeien" && (
                    <input
                      type="number"
                      className="input sm mono"
                      style={{ width: 84 }}
                      min={150}
                      max={3000}
                      step={100}
                      value={beeld.fadeMs ?? ""}
                      placeholder="Volgt"
                      onChange={(e) => zet({ fadeMs: Number(e.target.value) || 600 })}
                    />
                  )}
                </div>
              </div>
            </div>
          </details>
        </div>

        <div className="inspector-footer">
          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className="btn sm"
              onMouseDown={(e) => e.preventDefault()}
              disabled={beeld.onvolledig}
              onClick={() => void bewaarUitInspector()}
            >
              <Save size={13} />
              {beeld.nummer !== null ? `Bewaar ${nummerTekst({ nummer: beeld.nummer })}` : "Bewaar Preset"}
            </button>
          </div>
          <button
            type="button"
            className="btn sm preview"
            onMouseDown={(e) => e.preventDefault()}
            disabled={beeld.onvolledig}
            onClick={() => void zetKlaarUitInspector()}
          >
            <Send size={13} />
            Zet klaar
          </button>
        </div>
      </aside>

      {/* Portal contextmenu: position: fixed in document.body zodat kaarten of scrollcontainers hem nooit afknippen! */}
      {menuPos &&
        createPortal(
          <div
            ref={portalRef}
            className="popover-portal"
            role="menu"
            style={{ top: menuPos.top, left: menuPos.left }}
          >
            <button
              type="button"
              className="popover-item"
              onClick={() => {
                laadPresetInInspector(menuPos.preset);
                setMenuPos(null);
              }}
            >
              <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                <Edit3 size={13} /> Bewerken
              </span>
            </button>
            <button
              type="button"
              className="popover-item"
              onClick={() => {
                setHernoemNr(menuPos.preset.nummer);
                setHernoemTekst(menuPos.titel);
                setMenuPos(null);
              }}
            >
              <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                <Pencil size={13} /> Hernoemen
              </span>
            </button>
            <button
              type="button"
              className="popover-item"
              onClick={() => {
                void dupliceerPreset(menuPos.preset);
                setMenuPos(null);
              }}
            >
              <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                <Copy size={13} /> Dupliceren
              </span>
            </button>
            <button
              type="button"
              className="popover-item"
              onClick={() => {
                void regie.stuur(
                  { soort: "ZetPresetOpTablet", nummer: menuPos.preset.nummer, aan: !menuPos.preset.op_tablet },
                  PRESETS,
                );
                setMenuPos(null);
              }}
            >
              <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                <Tablet size={13} /> {menuPos.preset.op_tablet ? "Van tablet halen" : "Toon op tablet"}
              </span>
            </button>
            <div className="popover-sep" />
            <button
              type="button"
              className="popover-item danger"
              onClick={() => {
                void wisPresetMetUndo(menuPos.preset);
                setMenuPos(null);
              }}
            >
              <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                <Trash2 size={13} /> Wissen
              </span>
            </button>
          </div>,
          document.body,
        )}
    </div>
  );
}

function Opties({ van }: { van: Keuzelijst }) {
  return van.opties.map((o) => (
    <option key={o.id} value={o.id} disabled={o.uit}>
      {o.naam}
    </option>
  ));
}

interface PresetKaartProps {
  preset: Preset;
  titel: string;
  sjabloonLabel: string;
  cameraLabel: string | undefined;
  stand: Stand;
  kaart: Svgkaart | null;
  live: boolean;
  klaar: boolean;
  geselecteerd: boolean;
  hernoemt: boolean;
  hernoemTekst: string;
  sleept: boolean;
  doel: boolean;
  opSleepStart: (nr: number) => void;
  opSleepOver: (nr: number) => void;
  opSleepLeave: (nr: number) => void;
  opDrop: (nr: number) => void;
  opSleepEind: () => void;
  opKlik: (p: Preset) => void;
  opMenu: (e: React.MouseEvent<HTMLButtonElement>, p: Preset, titel: string) => void;
  opHernoemTekst: (t: string) => void;
  opHernoemKlaar: (p: Preset) => void;
  opHernoemAnnuleer: () => void;
}

function presetStandGelijk(p: Preset, oud: Stand, nieuw: Stand): boolean {
  if (oud === nieuw) return true;
  if (!p.zonder_graphic) {
    return oud.stijl.kleuren === nieuw.stijl.kleuren && oud.zaalplattegrond === nieuw.zaalplattegrond;
  }
  if (p.kaartbeeld || p.standpunt) {
    return (
      oud.cijfers === nieuw.cijfers &&
      oud.stijl.kaart === nieuw.stijl.kaart &&
      oud.standpunten === nieuw.standpunten &&
      oud.cameraritten === nieuw.cameraritten &&
      oud.zaalplattegrond === nieuw.zaalplattegrond &&
      oud.camera.standpunt === nieuw.camera.standpunt
    );
  }
  return true;
}

function presetKaartGelijk(oud: PresetKaartProps, nieuw: PresetKaartProps): boolean {
  return (
    oud.preset === nieuw.preset &&
    oud.titel === nieuw.titel &&
    oud.sjabloonLabel === nieuw.sjabloonLabel &&
    oud.cameraLabel === nieuw.cameraLabel &&
    oud.kaart === nieuw.kaart &&
    oud.live === nieuw.live &&
    oud.klaar === nieuw.klaar &&
    oud.geselecteerd === nieuw.geselecteerd &&
    oud.hernoemt === nieuw.hernoemt &&
    oud.hernoemTekst === nieuw.hernoemTekst &&
    oud.sleept === nieuw.sleept &&
    oud.doel === nieuw.doel &&
    oud.opSleepStart === nieuw.opSleepStart &&
    oud.opSleepOver === nieuw.opSleepOver &&
    oud.opSleepLeave === nieuw.opSleepLeave &&
    oud.opDrop === nieuw.opDrop &&
    oud.opSleepEind === nieuw.opSleepEind &&
    oud.opKlik === nieuw.opKlik &&
    oud.opMenu === nieuw.opMenu &&
    oud.opHernoemTekst === nieuw.opHernoemTekst &&
    oud.opHernoemKlaar === nieuw.opHernoemKlaar &&
    oud.opHernoemAnnuleer === nieuw.opHernoemAnnuleer &&
    presetStandGelijk(nieuw.preset, oud.stand, nieuw.stand)
  );
}

const PresetKaart = memo(function PresetKaart({
  preset: p,
  titel,
  sjabloonLabel,
  cameraLabel,
  stand,
  kaart,
  live,
  klaar,
  geselecteerd,
  hernoemt,
  hernoemTekst,
  sleept,
  doel,
  opSleepStart,
  opSleepOver,
  opSleepLeave,
  opDrop,
  opSleepEind,
  opKlik,
  opMenu,
  opHernoemTekst,
  opHernoemKlaar,
  opHernoemAnnuleer,
}: PresetKaartProps) {
  return (
    <div
      draggable={!hernoemt}
      onDragStart={() => opSleepStart(p.nummer)}
      onDragOver={(e) => {
        e.preventDefault();
        opSleepOver(p.nummer);
      }}
      onDragLeave={() => opSleepLeave(p.nummer)}
      onDrop={(e) => {
        e.preventDefault();
        opDrop(p.nummer);
      }}
      onDragEnd={opSleepEind}
      onClick={() => opKlik(p)}
      className={`preset-card${geselecteerd ? " selected" : ""}${live ? " is-live" : klaar ? " is-preview" : ""}${sleept ? " dragging" : ""}${doel ? " drag-over" : ""}`}
      title="Klik om klaar te zetten en rechts te bewerken · Sleep om 1–9 te herordenen"
    >
      <div className="preset-thumb">
        <Miniatuur opdracht={{ soort: "ZetPresetKlaar", nummer: p.nummer }} schets={() => <PresetBeeld preset={p} stand={stand} kaart={kaart} />} />
      </div>

      <div className="preset-card-body">
        <div className="preset-card-row">
          <kbd className="key">{nummerTekst(p)}</kbd>
          {hernoemt ? (
            <input
              className="input sm"
              autoFocus
              maxLength={80}
              value={hernoemTekst}
              onClick={(e) => e.stopPropagation()}
              onChange={(e) => opHernoemTekst(e.target.value)}
              onBlur={() => opHernoemKlaar(p)}
              onKeyDown={(e) => {
                if (e.key === "Enter") opHernoemKlaar(p);
                if (e.key === "Escape") opHernoemAnnuleer();
              }}
            />
          ) : (
            <span className="preset-title" title={titel}>{titel}</span>
          )}

          <button
            type="button"
            className="btn icon sm ghost preset-menu-btn"
            onMouseDown={(e) => e.preventDefault()}
            onClick={(e) => opMenu(e, p, titel)}
            aria-label="Acties voor Preset"
          >
            <MoreHorizontal size={14} />
          </button>
        </div>

        <div className="preset-meta" title={cameraLabel ? `Camera: ${cameraLabel}` : undefined}>
          <span>{sjabloonLabel}</span>
          {cameraLabel && (
            <>
              <span>·</span>
              <span className="mono">{cameraLabel}</span>
            </>
          )}
          {p.overgang === "Overvloeien" && (
            <>
              <span>·</span>
              <span>Fade</span>
            </>
          )}
          {p.op_tablet && <Tablet size={11} style={{ marginLeft: "auto", color: "var(--amber)", flexShrink: 0 }} />}
          {(live || klaar) && <span className={`tegel-vlag ${live ? "live" : "volgende"}`} style={{ marginLeft: "auto" }}>{live ? "Live" : "Volgende"}</span>}
        </div>
      </div>
    </div>
  );
}, presetKaartGelijk);

interface PresetRijProps {
  preset: Preset;
  titel: string;
  sjabloonLabel: string;
  cameraLabel: string | undefined;
  stand: Stand;
  kaart: Svgkaart | null;
  live: boolean;
  klaar: boolean;
  geselecteerd: boolean;
  opSleepStart: (nr: number) => void;
  opSleepOver: (nr: number) => void;
  opDrop: (nr: number) => void;
  opKlik: (p: Preset) => void;
  opMenu: (e: React.MouseEvent<HTMLButtonElement>, p: Preset, titel: string) => void;
}

const PresetRij = memo(function PresetRij({
  preset: p,
  titel,
  sjabloonLabel,
  cameraLabel,
  stand,
  kaart,
  live,
  klaar,
  geselecteerd,
  opSleepStart,
  opSleepOver,
  opDrop,
  opKlik,
  opMenu,
}: PresetRijProps) {
  return (
    <div
      draggable
      onDragStart={() => opSleepStart(p.nummer)}
      onDragOver={(e) => {
        e.preventDefault();
        opSleepOver(p.nummer);
      }}
      onDrop={(e) => {
        e.preventDefault();
        opDrop(p.nummer);
      }}
      onClick={() => opKlik(p)}
      className={`preset-row${geselecteerd ? " selected" : ""}${live ? " is-live" : klaar ? " is-preview" : ""}`}
    >
      <kbd className="key">{nummerTekst(p)}</kbd>
      <div className="preset-row-thumb">
        <Miniatuur opdracht={{ soort: "ZetPresetKlaar", nummer: p.nummer }} schets={() => <PresetBeeld preset={p} stand={stand} kaart={kaart} />} />
      </div>
      <div style={{ minWidth: 0 }}>
        <div className="preset-title" title={titel}>{titel}</div>
        <div className="preset-meta" title={cameraLabel}>
          {sjabloonLabel}
          {p.standpunt ? ` · ${p.standpunt === BLIJF ? "Camera loopt door" : cameraLabel}` : ""}
        </div>
      </div>
      <div style={{ display: "flex", gap: 8, flexShrink: 0 }}>
        {live && <span className="tegel-vlag live">Live</span>}
        {klaar && <span className="tegel-vlag volgende">Volgende</span>}
      </div>
      <button
        type="button"
        className="btn icon sm ghost preset-menu-btn"
        onMouseDown={(e) => e.preventDefault()}
        onClick={(e) => opMenu(e, p, titel)}
        aria-label="Acties voor Preset"
      >
        <MoreHorizontal size={14} />
      </button>
    </div>
  );
}, (oud, nieuw) => (
  oud.preset === nieuw.preset &&
  oud.titel === nieuw.titel &&
  oud.sjabloonLabel === nieuw.sjabloonLabel &&
  oud.cameraLabel === nieuw.cameraLabel &&
  oud.kaart === nieuw.kaart &&
  oud.live === nieuw.live &&
  oud.klaar === nieuw.klaar &&
  oud.geselecteerd === nieuw.geselecteerd &&
  oud.opSleepStart === nieuw.opSleepStart &&
  oud.opSleepOver === nieuw.opSleepOver &&
  oud.opDrop === nieuw.opDrop &&
  oud.opKlik === nieuw.opKlik &&
  oud.opMenu === nieuw.opMenu &&
  presetStandGelijk(nieuw.preset, oud.stand, nieuw.stand)
));
