// Het keuzevak van Uitzending en AR: Favorieten, Uitslagen (eerst het onderwerp, dan het beeld) en Camera, met
// één zoekvak over alles. Eén klik zet klaar, Take zet live. Elke keuze toont het echte beeld uit de Renderer.
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Plus, Search, Star, X } from "lucide-react";
import { sjabloonNaam } from "../graphic";
import { ArSchets } from "../presets/ArSchets";
import { Kaartplaatje } from "../presets/Kaartplaatje";
import { PresetBeeld } from "../presets/PresetBeeld";
import { hoortBij, presetInhoud, presetTitel, statusVan } from "../presets/presets";
import { Schets } from "../presets/Schets";
import { bladen, bladNaam, eersteBlad, vakjes } from "../regie/favorieten";
import type { Vakje } from "../regie/favorieten";
import { biedHerstel } from "../regie/herstel";
import { alsFavoriet, favorietVan, keuzesVoor, metCijfers, onderwerpen, partijenBij, zoekKeuzes } from "../regie/keuzes";
import type { Kant, Keuze, Onderwerp } from "../regie/keuzes";
import { useRegie } from "../regie/regie";
import { useSvgkaart } from "../regie/svgkaart";
import { PRESETS, zetKeuzeKlaar } from "../regie/take";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Svgkaart } from "../typen/Svgkaart";
import { Camerakeuze } from "./Camerakeuze";
import { Miniatuur } from "./Miniatuur";
import { Partijkeuze } from "./Partijkeuze";
import { Rondje, RondjeVolgorde } from "./Rondje";
import { Studiocameras } from "./Studiocameras";
import { Tegel } from "./Tegel";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();
type Tab = "favorieten" | "uitslagen" | "camera";
/** Van zoveel zoekresultaten vraagt hij het echte beeld; verder naar beneden volstaat een schets. */
const ECHT_BIJ_ZOEKEN = 24;

// blijft staan bij het wisselen tussen Uitzending en AR
const onthouden: { tab: Tab; onderwerp: Onderwerp | null; partij: string | null } = { tab: "favorieten", onderwerp: null, partij: null };

export function Kiezer({ kant, stand, opVoorbereiden }: { kant: Kant; stand: Stand; opVoorbereiden: () => void }) {
  const regie = useRegie();
  const kaart = useSvgkaart(regie.sleutel);
  const favorieten = stand.presets.filter((p) => hoortBij(kant, p));
  // zonder favorieten op dit scherm begin je bij de beelden zelf
  const [tab, setTab] = useState<Tab>(onthouden.tab === "favorieten" && favorieten.length === 0 ? "uitslagen" : onthouden.tab);
  const [zoek, setZoek] = useState("");
  const [gekozenBlad, setBlad] = useState(() => eersteBlad(kant, stand.presets));
  const alleBladen = bladen(kant, stand.presets);
  const blad = alleBladen.includes(gekozenBlad) ? gekozenBlad : alleBladen[0];
  const zoekvak = useRef<HTMLInputElement>(null);
  const zoekt = zoek.trim().length > 0;

  function kies(t: Tab) {
    onthouden.tab = t;
    setTab(t);
    setZoek("");
  }

  const tabs: { id: Tab; naam: string }[] = [
    { id: "favorieten", naam: "Favorieten" },
    { id: "uitslagen", naam: "Uitslagen" },
    { id: "camera", naam: "Camera" },
  ];
  return (
    <div className="kz">
      <div className="kz-kop">
        <div className="kz-tabs" role="group" aria-label="Wat wil je kiezen">
          {tabs.map((t) => (
            <button key={t.id} type="button" aria-pressed={!zoekt && tab === t.id} onMouseDown={geenFocus} onClick={() => kies(t.id)}>{t.naam}</button>
          ))}
        </div>
        {!zoekt && tab === "favorieten" && alleBladen.length > 1 && (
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
          {zoekt && <button type="button" aria-label="Zoeken wissen" onMouseDown={geenFocus} onClick={() => setZoek("")}><X size={16} /></button>}
        </label>
      </div>
      {zoekt ? (
        <Zoekresultaat kant={kant} favorieten={favorieten} stand={stand} kaart={kaart} tekst={zoek} opKies={() => zoekvak.current?.blur()} />
      ) : tab === "favorieten" ? (
        <Favorieten kant={kant} blad={blad} stand={stand} kaart={kaart} opUitslagen={() => kies("uitslagen")} opVoorbereiden={opVoorbereiden} />
      ) : tab === "uitslagen" ? (
        <Uitslagen kant={kant} stand={stand} kaart={kaart} />
      ) : (
        <div className="kz-vak">{kant === "ar" ? <Studiocameras stand={stand} /> : <Camerakeuze stand={stand} />}</div>
      )}
    </div>
  );
}

function Uitslagen({ kant, stand, kaart }: { kant: Kant; stand: Stand; kaart: Svgkaart | null }) {
  const vakken = onderwerpen(stand);
  const [gekozen, setGekozen] = useState<Onderwerp | null>(onthouden.onderwerp);
  const [eigenPartij, setEigenPartij] = useState<string | null>(onthouden.partij);
  const [volgorde, setVolgorde] = useState(false);
  const onderwerp = vakken.some((v) => v.id === gekozen) ? gekozen! : vakken[0].id;
  const partijen = partijenBij(stand, onderwerp);
  const partij = partijen.find((p) => p.sleutel === eigenPartij) ?? partijen[0];
  const keuzes = keuzesVoor(kant, stand, onderwerp, partij?.sleutel);
  const ps = stand.uitzendmodus === "ProvincialeStaten";
  const kamer = onderwerp === "EersteKamer" || onderwerp === "TweedeKamer";
  const rondje = ps && (onderwerp === "Nederland" || !!stand.ronde.loopt);
  const kies = (o: Onderwerp) => {
    onthouden.onderwerp = o;
    setGekozen(o);
    setVolgorde(false);
  };
  return (
    <div className={`kz-uitslagen${vakken.length === 1 ? " een" : ""}`}>
      {vakken.length > 1 && (
        <nav className="kz-onderwerpen" aria-label="Onderwerp">
          {vakken.map((v) => (
            <button key={v.id} type="button" aria-pressed={v.id === onderwerp} onMouseDown={geenFocus} onClick={() => kies(v.id)}>
              <span>{v.naam}</span>
              {v.stip && <i className={`kz-stip ${v.stip}`} title={v.stip === "geen" ? "Nog geen cijfers" : v.stip === "uitslag" ? "Uitslag binnen" : "Voorlopige cijfers"} />}
            </button>
          ))}
        </nav>
      )}
      <div className="kz-vak">
        {rondje && <Rondje ronde={stand.ronde} opTafel={kant === "ar"} kiest={volgorde} opKiezen={setVolgorde} />}
        {volgorde ? (
          <RondjeVolgorde ronde={stand.ronde} />
        ) : (
          <>
            <Rooster>{keuzes.filter((k) => !k.metPartij).map((k) => <Keuzekaart key={k.id} keuze={k} stand={stand} kaart={kaart} />)}</Rooster>
            {keuzes.length === 0 && <p className="uz-uitleg">Hier is nog niets te tonen. Er zijn nog geen cijfers.</p>}
            {partij && keuzes.some((k) => k.metPartij) && (
              <>
                <div className="kz-partijen" role="group" aria-label="Welke partij">
                  <h3>Eén partij</h3>
                  {partijen.map((p) => (
                    <button
                      key={p.sleutel}
                      type="button"
                      aria-pressed={p.sleutel === partij.sleutel}
                      title={p.naam}
                      onMouseDown={geenFocus}
                      onClick={() => {
                        onthouden.partij = p.sleutel;
                        setEigenPartij(p.sleutel);
                      }}
                    >
                      <i style={{ background: p.kleur }} aria-hidden="true" />{p.kort || p.naam}
                    </button>
                  ))}
                </div>
                <Rooster>{keuzes.filter((k) => k.metPartij).map((k) => <Keuzekaart key={k.id} keuze={k} stand={stand} kaart={kaart} />)}</Rooster>
              </>
            )}
            {kant === "uitzending" && kamer && <Partijkeuze stand={stand} />}
          </>
        )}
        {kant === "ar" && !volgorde && <Studiocameras stand={stand} />}
      </div>
    </div>
  );
}

const Rooster = ({ children }: { children: ReactNode }) => <div className="kz-rooster">{children}</div>;

function Keuzekaart({ keuze: k, stand, kaart, voor, opKies, schets }: { keuze: Keuze; stand: Stand; kaart: Svgkaart | null; voor?: string; opKies?: () => void; schets?: boolean }) {
  const regie = useRegie();
  const favoriet = favorietVan(k, stand);
  return (
    <Tegel
      klaar={k.klaar}
      live={k.live}
      naam={voor ? `${voor} · ${k.naam}` : k.naam}
      onder={k.uitleg}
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
          title={favoriet ? `Favoriet ${favoriet.nummer}. Klik om hem weg te halen` : "Bewaar als favoriet"}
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
      nummer={p.nummer}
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
function Favorieten({ kant, blad, stand, kaart, opUitslagen, opVoorbereiden }: {
  kant: Kant;
  blad: number;
  stand: Stand;
  kaart: Svgkaart | null;
  opUitslagen: () => void;
  opVoorbereiden: () => void;
}) {
  const rij = vakjes(kant, stand.presets, blad);
  if (blad === 0 && rij.every((v) => v.soort !== "favoriet")) {
    return (
      <div className="uz-leeg">
        <p>Nog geen favorieten{kant === "ar" && " voor AR"}. Klik bij Uitslagen op het sterretje van een beeld.</p>
        <button type="button" className="knop" onClick={opVoorbereiden}>Of maak ze in Voorbereiden</button>
      </div>
    );
  }
  const eersteLeeg = rij.find((v) => v.soort === "leeg");
  return (
    <div className="kz-negen">
      <div className="kz-negen-raster">
        {rij.map((v) =>
          v.soort === "favoriet"
            ? <Presetkaart key={v.nummer} preset={v.preset} stand={stand} kaart={kaart} toets={blad === 0} />
            : <Leegvak key={v.nummer} vak={v} kant={kant} opVul={v === eersteLeeg ? opUitslagen : undefined} />,
        )}
      </div>
    </div>
  );
}

function Leegvak({ vak, kant, opVul }: { vak: Vakje; kant: Kant; opVul?: () => void }) {
  return (
    <div className="tegel leeg">
      <span className="tegel-beeld">
        {opVul && (
          <button type="button" className="tegel-vul" onMouseDown={geenFocus} onClick={opVul} title="Kies bij Uitslagen een beeld en klik op het sterretje">
            <Plus size={18} /> Voeg een favoriet toe
          </button>
        )}
      </span>
      <span className="tegel-naam">
        <span className="tegel-nummer mono">{vak.nummer}</span>
        <span>{vak.soort === "elders" && (kant === "ar" ? "Staat op Uitzending" : "Staat op AR")}</span>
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
