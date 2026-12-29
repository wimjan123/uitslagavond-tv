import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Plus, Search, Star, X } from "lucide-react";
import { sjabloonNaam } from "../graphic";
import { ArSchets } from "../presets/ArSchets";
import { Kaartplaatje } from "../presets/Kaartplaatje";
import { PresetBeeld } from "../presets/PresetBeeld";
import { hoortBij, plekVan, presetInhoud, presetTitel, statusVan } from "../presets/presets";
import { Schets } from "../presets/Schets";
import { bladen, bladNaam, vakjes } from "../regie/favorieten";
import { biedHerstel } from "../regie/herstel";
import { alsFavoriet, duidingKeuzes, favorietVan, keuzetabs, keuzesVoor, metCijfers, onderwerpen, partijenBij, studioZonderAr, zoekKeuzes } from "../regie/keuzes";
import type { Kant, Keuze, Onderwerp, Tab } from "../regie/keuzes";
import { useRegie } from "../regie/regie";
import { useSvgkaart } from "../regie/svgkaart";
import { PRESETS, zetKeuzeKlaar } from "../regie/take";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Svgkaart } from "../typen/Svgkaart";
import { Avond } from "./Avond";
import { Camerakeuze } from "./Camerakeuze";
import { Miniatuur } from "./Miniatuur";
import { Partijkeuze } from "./Partijkeuze";
import { Rondje, RondjeVolgorde } from "./Rondje";
import { Studiocameras } from "./Studiocameras";
import { Tegel } from "./Tegel";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();
/** Van zoveel zoekresultaten vraagt hij het echte beeld; verder naar beneden volstaat een schets. */
const ECHT_BIJ_ZOEKEN = 24;

// blijft staan bij het wisselen tussen Uitzending en AR
const onthouden: { tab: Tab; onderwerp: Onderwerp | null; partij: string | null } = { tab: "Favorieten", onderwerp: null, partij: null };

export function Kiezer({ kant, stand, opVoorbereiden }: { kant: Kant; stand: Stand; opVoorbereiden: () => void }) {
  const regie = useRegie();
  const kaart = useSvgkaart(regie.sleutel);
  const favorieten = stand.presets.filter((p) => hoortBij(kant, p));
  // zonder favorieten op dit scherm begin je bij de beelden zelf
  const tabs = keuzetabs(kant, stand.uitzendmodus);
  const [tab, setTab] = useState<Tab>(() =>
    !tabs.includes(onthouden.tab) || (onthouden.tab === "Favorieten" && !favorieten.length) ? tabs[1] : onthouden.tab,
  );
  const [zoek, setZoek] = useState("");
  const [gekozenBlad, setBlad] = useState(0);
  const alleBladen = bladen(favorieten);
  const blad = alleBladen.includes(gekozenBlad) ? gekozenBlad : 0;
  const zoekvak = useRef<HTMLInputElement>(null);
  const zoekt = zoek.trim().length > 0;

  function kies(t: Tab) {
    zoekvak.current?.blur();
    onthouden.tab = t;
    setTab(t);
    setZoek("");
  }

  return (
    <div className="kz">
      <div className="kz-kop">
        <nav className="kz-tabs" aria-label="Wat wil je kiezen">
          {tabs.map((t) => (
            <button key={t} type="button" aria-pressed={!zoekt && tab === t} onMouseDown={geenFocus} onClick={() => kies(t)}>{t}</button>
          ))}
        </nav>
        {!zoekt && tab === "Favorieten" && alleBladen.length > 1 && (
          <div className="keuzebalk kz-bladen" role="group" aria-label="Welke favorieten">
            {alleBladen.map((b) => (
              <button key={b} type="button" aria-pressed={b === blad} onMouseDown={geenFocus} onClick={() => setBlad(b)}>{bladNaam(b)}</button>
            ))}
          </div>
        )}
        <label className="kz-zoek">
          <Search size={16} aria-hidden />
          <input
            ref={zoekvak}
            value={zoek}
            placeholder="Zoek een beeld"
            aria-label="Zoek een beeld"
            onChange={(e) => setZoek(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Escape") return;
              setZoek("");
              e.currentTarget.blur();
            }}
          />
          {zoekt && <button type="button" aria-label="Zoeken wissen" onMouseDown={geenFocus} onClick={() => kies(tab)}><X size={16} /></button>}
        </label>
      </div>
      {zoekt ? (
        <Zoekresultaat kant={kant} favorieten={favorieten} stand={stand} kaart={kaart} tekst={zoek} opKies={() => zoekvak.current?.blur()} />
      ) : tab === "Favorieten" ? (
        <Favorieten kant={kant} favorieten={favorieten} blad={blad} stand={stand} kaart={kaart} opUitslagen={() => kies(tabs[1])} opVoorbereiden={opVoorbereiden} />
      ) : tab === "Camera" ? (
        <div className="kz-vak">
          {kant === "ar" ? (
            <div className="uz-ar camera">
              <Studiocameras stand={stand} zonderAr={<Keuzekaart keuze={studioZonderAr(stand)} stand={stand} kaart={kaart} opBeeld />} />
            </div>
          ) : <Camerakeuze stand={stand} />}
        </div>
      ) : tab === "Duiding" ? (
        <div className="kz-vak kz-duiding">
          <Avond compact>
            {stand.uitzendmodus === "ProvincialeStaten" && (
              <Rooster>{duidingKeuzes(stand).map((k) => <Keuzekaart key={k.id} keuze={k} stand={stand} kaart={kaart} />)}</Rooster>
            )}
          </Avond>
        </div>
      ) : (
        <Uitslagen key={tab} tab={tab} kant={kant} stand={stand} kaart={kaart} />
      )}
    </div>
  );
}

function Uitslagen({ tab, kant, stand, kaart }: {
  tab: "Nederland" | "Provincies" | "Eerste Kamer" | "Tweede Kamer";
  kant: Kant;
  stand: Stand;
  kaart: Svgkaart | null;
}) {
  const [provincie, setProvincie] = useState(onthouden.onderwerp);
  const [volgorde, setVolgorde] = useState(false);
  const provincies = tab === "Provincies";
  const onderwerp = provincies ? provincie : tab === "Eerste Kamer" ? "EersteKamer" : tab === "Tweede Kamer" ? "TweedeKamer" : "Nederland";
  const rondje = provincies || !!stand.ronde.loopt;
  return (
    <div className={provincies ? "kz-uitslagen" : "kz-uitslagen een"}>
      {provincies && (
        <nav className="kz-onderwerpen" aria-label="Kies een provincie">
          {onderwerpen(stand).filter((v) => v.id.startsWith("PV")).map((v) => (
            <button key={v.id} type="button" aria-pressed={v.id === provincie} onMouseDown={geenFocus}
              onClick={() => {
                onthouden.onderwerp = v.id;
                setProvincie(v.id);
                setVolgorde(false);
              }}>
              <span>{v.naam}</span>
              <i className={`kz-stip ${v.stip}`} title={v.stip === "geen" ? "Nog geen cijfers" : v.stip === "uitslag" ? "Uitslag binnen" : "Voorlopige cijfers"} />
            </button>
          ))}
        </nav>
      )}
      <div className="kz-vak kz-onderwerp">
        {rondje && <Rondje ronde={stand.ronde} opTafel={kant === "ar"} kiest={volgorde} opKiezen={setVolgorde} />}
        {volgorde && rondje ? (
          <RondjeVolgorde ronde={stand.ronde} />
        ) : onderwerp ? (
          <Beelden kant={kant} stand={stand} kaart={kaart} onderwerp={onderwerp} />
        ) : <p className="uz-uitleg">Kies een provincie voor de uitslag.</p>}
      </div>
    </div>
  );
}

function Beelden({ kant, stand, kaart, onderwerp }: { kant: Kant; stand: Stand; kaart: Svgkaart | null; onderwerp: Onderwerp }) {
  const [eigenPartij, setEigenPartij] = useState(onthouden.partij);
  const partijen = partijenBij(stand, onderwerp);
  const partij = partijen.find((p) => p.sleutel === eigenPartij) ?? partijen[0];
  const keuzes = keuzesVoor(kant, stand, onderwerp, partij?.sleutel);
  const kamer = onderwerp === "EersteKamer" || onderwerp === "TweedeKamer";
  const partijveld = partij && (
    <select className="select sm" aria-label="Welke partij" value={partij.sleutel}
      onChange={(e) => {
        onthouden.partij = e.target.value;
        setEigenPartij(e.target.value);
      }}>
      {partijen.map((p) => <option key={p.sleutel} value={p.sleutel}>{p.kort || p.naam}</option>)}
    </select>
  );
  const tegel = (k: Keuze) => (
    <Beeldkeuze key={k.id} keuze={k} stand={stand} kaart={kaart}>
      {k.metPartij && onderwerp !== "Nederland" && partijveld}
    </Beeldkeuze>
  );
  return (
    <>
      {keuzes.length === 0 && <p className="uz-uitleg">Hier zijn nog geen cijfers.</p>}
      {onderwerp === "Nederland" ? (
        <>
          <div className="kz-beelden">{keuzes.filter((k) => !k.metPartij).map(tegel)}</div>
          {partij && (
            <>
              <label className="kz-partij">Eén partij {partijveld}</label>
              <div className="kz-beelden">{keuzes.filter((k) => k.metPartij).map(tegel)}</div>
            </>
          )}
        </>
      ) : <div className="kz-beelden">{keuzes.map(tegel)}</div>}
      {kant === "uitzending" && kamer && (
        <details className="kz-kabinet">
          <summary>Partijen in het kabinet wijzigen <span>Ook live</span></summary>
          <Partijkeuze stand={stand} />
        </details>
      )}
    </>
  );
}

function Beeldkeuze({ keuze, stand, kaart, children }: { keuze: Keuze; stand: Stand; kaart: Svgkaart | null; children?: ReactNode }) {
  const [vorm, setVorm] = useState(() => keuze.varianten?.find((k) => k.klaar)?.id ?? "");
  const gekozen = keuze.varianten?.find((k) => k.id === vorm) ?? keuze;
  return (
    <div className="kz-keuze">
      <Keuzekaart keuze={gekozen} stand={stand} kaart={kaart} />
      <div className="kz-vormen">
        {children}
        {!!keuze.varianten?.length && (
          <select className="select sm" aria-label={`Weergave van ${keuze.naam}`} title={gekozen.vorm} value={gekozen.id} onChange={(e) => setVorm(e.target.value)}>
            {[keuze, ...keuze.varianten].map((k) => <option key={k.id} value={k.id}>{k.vorm}</option>)}
          </select>
        )}
      </div>
    </div>
  );
}

const Rooster = ({ children }: { children: ReactNode }) => <div className="kz-rooster">{children}</div>;

function Keuzekaart({ keuze: k, stand, kaart, voor, opKies, schets, opBeeld }: {
  keuze: Keuze;
  stand: Stand;
  kaart: Svgkaart | null;
  voor?: string;
  opKies?: () => void;
  schets?: boolean;
  opBeeld?: boolean;
}) {
  const regie = useRegie();
  const favoriet = favorietVan(k, stand);
  return (
    <Tegel
      klaar={k.klaar}
      live={k.live}
      naam={voor ? `${voor} · ${k.naam}` : k.naam}
      onder={voor && k.vorm ? k.vorm : k.uitleg}
      opBeeld={opBeeld}
      titel={`${k.naam} · ${k.uitleg}`}
      klik={() => {
        void zetKeuzeKlaar(regie, k.opdracht);
        opKies?.();
      }}
      beeld={<Miniatuur opdracht={schets ? null : k.opdracht} schets={() => <Keuzebeeld keuze={k} stand={stand} kaart={kaart} />} />}
      ster={
        <button
          type="button"
          className="kz-ster"
          aria-pressed={!!favoriet}
          aria-label={favoriet ? `${k.naam} uit de favorieten halen` : `${k.naam} als favoriet bewaren`}
          title={favoriet ? `Favoriet ${plekVan(favoriet)}. Klik om hem weg te halen` : "Bewaar als favoriet"}
          disabled={regie.staat !== "verbonden"}
          onMouseDown={geenFocus}
          onClick={() => {
            if (!favoriet) void regie.stuur(alsFavoriet(k, stand), PRESETS);
            else void haalWeg(regie, favoriet, stand);
          }}
        >
          <Star size={16} fill={favoriet ? "currentColor" : "none"} />
        </button>
      }
    />
  );
}

async function haalWeg(regie: ReturnType<typeof useRegie>, p: Preset, stand: Stand) {
  const a = await regie.stuur({ soort: "WisPreset", nummer: p.nummer }, PRESETS);
  if (!a.uitgevoerd) return;
  biedHerstel({
    tekst: "Favoriet weg",
    wat: presetTitel(p, stand),
    knop: "Favoriet terugzetten",
    geldig: () => true,
    doe: (r) => void r.stuur({ soort: "BewaarPresetUitgebreid", naam: p.naam, ...presetInhoud(p) }, PRESETS),
  });
}

function Keuzebeeld({ keuze: { beeld }, stand, kaart }: { keuze: Keuze; stand: Stand; kaart: Svgkaart | null }) {
  if ("ar" in beeld) return <ArSchets ar={beeld.ar} stand={stand} kaart={kaart} />;
  if ("graphic" in beeld) return <Schets graphic={metCijfers(stand, beeld.graphic)} kleuren={stand.stijl.kleuren} plattegrond={stand.zaalplattegrond} kaart={kaart} />;
  return kaart ? <Kaartplaatje kaart={kaart} cijfers={stand.cijfers} stijl={stand.stijl.kaart} kaartbeeld={beeld.kaartbeeld} provincie={beeld.provincie} /> : null;
}

/** Een Preset met een eigen naam zegt genoeg; anders helpt de vorm. */
const presetOnder = (p: Preset, stand: Stand) =>
  !p.naam?.trim() && !p.zonder_graphic ? sjabloonNaam(p.graphic, stand.sjablonen) : undefined;

function Presetkaart({ preset: p, stand, kaart, toets, opKies }: { preset: Preset; stand: Stand; kaart: Svgkaart | null; toets?: boolean; opKies?: () => void }) {
  const regie = useRegie();
  const st = statusVan(p, stand);
  const opdracht = { soort: "ZetPresetKlaar", nummer: p.nummer } as const;
  return (
    <Tegel
      naam={presetTitel(p, stand)}
      onder={presetOnder(p, stand)}
      nummer={plekVan(p)}
      toets={toets}
      klaar={st.klaar}
      live={st.live}
      beeld={<Miniatuur opdracht={opdracht} schets={() => <PresetBeeld preset={p} stand={stand} kaart={kaart} />} />}
      klik={() => {
        void zetKeuzeKlaar(regie, opdracht);
        opKies?.();
      }}
    />
  );
}

/** Negen vaste plekken, op volgorde van de cijfertoetsen. Een favoriet schuift nooit vanzelf op. */
function Favorieten({ kant, favorieten, blad, stand, kaart, opUitslagen, opVoorbereiden }: {
  kant: Kant;
  favorieten: Preset[];
  blad: number;
  stand: Stand;
  kaart: Svgkaart | null;
  opUitslagen: () => void;
  opVoorbereiden: () => void;
}) {
  if (favorieten.length === 0) {
    return (
      <div className="uz-leeg">
        <p>Nog geen favorieten{kant === "ar" && " voor AR"}. Kies een onderwerp en klik op de ster bij een beeld.</p>
        <button type="button" className="knop" onClick={opVoorbereiden}>Of maak ze in Voorbereiden</button>
      </div>
    );
  }
  const rij = vakjes(favorieten, blad);
  const eersteLeeg = rij.find((v) => !v.preset);
  return (
    <div className="kz-negen">
      <div className="kz-negen-raster">
        {rij.map((v) =>
          v.preset
            ? <Presetkaart key={v.plek} preset={v.preset} stand={stand} kaart={kaart} toets={blad === 0} />
            : <Leegvak key={v.plek} plek={v.plek} opVul={v === eersteLeeg ? opUitslagen : undefined} />,
        )}
      </div>
    </div>
  );
}

function Leegvak({ plek, opVul }: { plek: number; opVul?: () => void }) {
  return (
    <div className="tegel leeg">
      <span className="tegel-beeld">
        {opVul && (
          <button type="button" className="tegel-vul" onMouseDown={geenFocus} onClick={opVul} title="Kies een onderwerp en klik op de ster bij een beeld">
            <Plus size={18} /> Voeg een favoriet toe
          </button>
        )}
      </span>
      <span className="tegel-naam">
        <span className="tegel-nummer mono">{plek}</span>
      </span>
    </div>
  );
}

function Zoekresultaat({ kant, favorieten, stand, kaart, tekst, opKies }: { kant: Kant; favorieten: Preset[]; stand: Stand; kaart: Svgkaart | null; tekst: string; opKies: () => void }) {
  const woorden = tekst.toLowerCase().split(/\s+/).filter(Boolean);
  const presets = favorieten.filter((p) => {
    const bron = `${presetTitel(p, stand)} ${presetOnder(p, stand) ?? ""}`.toLowerCase();
    return woorden.every((w) => bron.includes(w));
  });
  const keuzes = zoekKeuzes(kant, stand, tekst);
  const namen = new Map(onderwerpen(stand).map((o) => [o.id, o.naam]));
  const vak = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // zonder accolades geeft Chrome een Promise terug, en die roept React aan als opruimfunctie
    vak.current?.scrollTo(0, 0);
  }, [tekst]);
  return (
    <div className="kz-vak" ref={vak}>
      {presets.length === 0 && keuzes.length === 0 && <p className="uz-uitleg">Niets gevonden. Zoek op een provincie, een partij of een soort beeld.</p>}
      <Rooster>
        {presets.map((p) => <Presetkaart key={`p${p.nummer}`} preset={p} stand={stand} kaart={kaart} opKies={opKies} />)}
        {keuzes.map((k, i) => <Keuzekaart key={k.id} keuze={k} stand={stand} kaart={kaart} voor={namen.get(k.onderwerp)} opKies={opKies} schets={i >= ECHT_BIJ_ZOEKEN} />)}
      </Rooster>
    </div>
  );
}
