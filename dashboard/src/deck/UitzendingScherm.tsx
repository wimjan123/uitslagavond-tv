// Uitzending: het scherm van de regie tijdens de uitzending. Volgende en Live groot naast elkaar,
// drie vaste knoppen (Take, Uit beeld, Alles uit) en daaronder de Presets of de Provincies. Eén
// klik zet klaar, Take zet live. Al het andere staat in Voorbereiden.
import { LiveBeeld } from "../regie/LiveBeeld";
import { useEffect, useState } from "react";
import { Maximize2, Minimize2, Play, RefreshCw, RotateCcw, Square, Trash2 } from "lucide-react";
import { sjabloonNaam } from "../graphic";
import { PresetBeeld } from "../presets/PresetBeeld";
import { Schets } from "../presets/Schets";
import { presetTitel, statusVan } from "../presets/presets";
import { ietsLive, liveTekst, volgendeTekst } from "../regie/beeldtekst";
import type { Beeldtekst } from "../regie/beeldtekst";
import { geldigHerstel, herstel, useHerstel } from "../regie/herstel";
import { arNaam, gelijkAr, kanVolledig, liveAr, studiocamera } from "../regie/ar";
import { PROVINCIEBALK, provincieStatus } from "../regie/provinciebalk";
import { useBeelden, useRegie } from "../regie/regie";
import { useSvgkaart } from "../regie/svgkaart";
import { allesUit, kan, voerUit, zetKeuzeKlaar } from "../regie/take";
import type { Arbeeld } from "../typen/Arbeeld";
import type { Stand } from "../typen/Stand";
import { tik } from "../regie/ronde";
import { Camerakeuze } from "./Camerakeuze";
import { Partijkeuze } from "./Partijkeuze";
import { Rondje } from "./Rondje";
import { Studiocameras } from "./Studiocameras";
import { Vak } from "./Vak";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();

type Lijst = "presets" | "provincies" | "camera" | "partijen";
const LIJSTNAMEN: Record<Lijst, string> = { presets: "Presets", provincies: "Provincies", camera: "Camera", partijen: "Partijen" };

export function UitzendingScherm({ opVoorbereiden }: { opVoorbereiden: () => void }) {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const ongedaan = geldigHerstel(useHerstel(), stand);
  const verbonden = regie.staat === "verbonden";
  const [lijst, setLijst] = useState<Lijst>("presets");
  const ps = stand?.uitzendmodus === "ProvincialeStaten";
  const naarVol = stand ? kanVolledig(stand) : null;
  const [opTafel, setOpTafel] = useState(true);
  const [kiest, setKiest] = useState(false);
  // de keuze volgt Live: wie net naar volledig beeld ging, kiest daar meestal ook de volgende
  useEffect(() => {
    if (naarVol !== null) setOpTafel(naarVol);
  }, [naarVol]);

  if (!stand) return <p className="wachten">Wachten op de server…</p>;

  const volgende = volgendeTekst(stand);
  const live = liveTekst(stand);

  return (
    <div className="uitzending">
      <div className="uz-beelden">
        <Beeldvak kant="volgende" tekst={volgende} leeg="Kies hieronder wat je wilt laten zien" stand={stand} />
        <Beeldvak kant="live" tekst={live} leeg="Alleen de achtergrond, zonder tekst of kleuren" stand={stand} />
      </div>

      <div className="uz-balk" role="toolbar" aria-label="Uitzendbesturing">
        <div className="uz-hulp">
          {regie.melding ? (
            <p className="uz-melding" role="alert">{regie.melding.tekst}</p>
          ) : kan("Bijwerken", stand) ? (
            <button type="button" className="knop amber" disabled={!verbonden} onMouseDown={geenFocus} onClick={() => voerUit(regie, "Bijwerken")}>
              <RefreshCw size={18} /> Zet nieuwe cijfers live <kbd className="key">B</kbd>
            </button>
          ) : null}
        </div>
        <div className="uz-knoppen">
          <button
            type="button"
            className="knop take"
            disabled={!verbonden || !kan("Toon", stand)}
            onMouseDown={geenFocus}
            onClick={() => voerUit(regie, "Toon")}
          >
            <Play size={22} fill="currentColor" /> Take <kbd className="key">Spatie</kbd>
          </button>
          {ps && stand.studio && (
            <button
              type="button"
              className="knop groot uz-wissel"
              disabled={!verbonden || naarVol === null}
              onMouseDown={geenFocus}
              onClick={() => voerUit(regie, "WisselVolledig")}
              title={naarVol === false ? "Het land vliegt terug de studio in. Meteen live." : "Het land vliegt uit de studio naar volledig beeld. Meteen live."}
            >
              {naarVol === false ? <Minimize2 size={20} /> : <Maximize2 size={20} />}
              {naarVol === false ? "Terug naar studio" : "Volledig beeld"} <kbd className="key">M</kbd>
            </button>
          )}
          <button
            type="button"
            className="knop groot"
            disabled={!verbonden || !kan("UitBeeld", stand)}
            onMouseDown={geenFocus}
            onClick={() => voerUit(regie, "UitBeeld")}
            title="Haalt de tekst, de cijfers en het AR-paneel van tv. De camera en de kleuren blijven."
          >
            <Square size={18} /> Uit beeld <kbd className="key">X</kbd>
          </button>
          <button
            type="button"
            className="knop groot"
            disabled={!verbonden || !ietsLive(stand)}
            onMouseDown={geenFocus}
            onClick={() => void allesUit(regie)}
            title="Haalt ook de kleuren van de stoelen en de kaart weg."
          >
            <Trash2 size={18} /> Alles uit
          </button>
        </div>
        <div className="uz-hulp rechts">
          {ongedaan && (
            <button type="button" className="knop amber" disabled={!verbonden} onMouseDown={geenFocus} onClick={() => herstel(regie)} title={ongedaan.wat}>
              <RotateCcw size={18} /> {ongedaan.knop}
            </button>
          )}
        </div>
      </div>

      <section className="uz-lijst" aria-label={LIJSTNAMEN[lijst]}>
        <div className="uz-keuze">
          <div className="keuzebalk" role="group" aria-label="Wat wil je kiezen">
            {(Object.keys(LIJSTNAMEN) as Lijst[]).filter((l) => ps || l !== "provincies").map((l) => (
              <button key={l} type="button" aria-pressed={lijst === l} onMouseDown={geenFocus} onClick={() => setLijst(l)}>{LIJSTNAMEN[l]}</button>
            ))}
          </div>
          {ps && stand.studio && lijst === "provincies" && (
            <div className="keuzebalk" role="group" aria-label="Waar komt het">
              <button type="button" aria-pressed={opTafel} onMouseDown={geenFocus} onClick={() => setOpTafel(true)}>In de studio</button>
              <button type="button" aria-pressed={!opTafel} onMouseDown={geenFocus} onClick={() => setOpTafel(false)}>Volledig beeld</button>
            </div>
          )}
        </div>
        {ps && lijst === "provincies" ? (
          <div className="uz-ar">
            <Rondje ronde={stand.ronde} opTafel={opTafel && !!stand.studio} kiest={kiest} opKiezen={setKiest} />
            <Provincies stand={stand} opTafel={opTafel && !!stand.studio} kiest={kiest} />
            {opTafel && stand.studio && !kiest && <Studiocameras stand={stand} />}
          </div>
        ) : lijst === "camera" ? (
          <Camerakeuze stand={stand} />
        ) : lijst === "partijen" ? (
          <Partijkeuze stand={stand} />
        ) : <Presets stand={stand} opVoorbereiden={opVoorbereiden} />}
      </section>
    </div>
  );
}

function Beeldvak({ kant, tekst, leeg, stand }: { kant: "volgende" | "live"; tekst: Beeldtekst | null; leeg: string; stand: Stand }) {
  const regie = useRegie();
  const beelden = useBeelden();
  const kaart = useSvgkaart(regie.sleutel);
  const monitor = kant === "live" ? "Ether" : "Voorbeeld";
  const graphic = (kant === "live" ? stand.ether : stand.klaar)?.graphic;
  return (
    <section className={`uz-beeld ${kant}${tekst ? " vol" : ""}`} aria-label={kant === "live" ? "Live" : "Volgende"}>
      <header>
        <strong>{kant === "live" ? "Live" : "Volgende"}</strong>
        <span className="uz-beeld-titel">{tekst?.titel ?? leeg}</span>
        {tekst?.onder && <span className="uz-beeld-onder" title={tekst.onder}>{tekst.onder}</span>}
      </header>
      <div className="uz-beeld-vlak">
        {beelden[monitor] ? (
          <LiveBeeld monitor={monitor} />
        ) : graphic ? (
          <>
            <Schets graphic={graphic} kleuren={stand.stijl.kleuren} plattegrond={stand.zaalplattegrond} kaart={kaart} />
            <span className="uz-schets">Schets: het echte beeld is niet verbonden</span>
          </>
        ) : (
          <span className="uz-geenbeeld">Geen beeld verbonden</span>
        )}
      </div>
    </section>
  );
}

function Presets({ stand, opVoorbereiden }: { stand: Stand; opVoorbereiden: () => void }) {
  const regie = useRegie();
  const kaart = useSvgkaart(regie.sleutel);
  if (stand.presets.length === 0) {
    return (
      <div className="uz-leeg">
        <p>Er zijn nog geen presets.</p>
        <button type="button" className="knop" onClick={opVoorbereiden}>Maak ze in Voorbereiden</button>
      </div>
    );
  }
  return (
    <div className="uz-presets">
      {stand.presets.map((p) => {
        const st = statusVan(p, stand);
        return (
          <button
            key={p.nummer}
            type="button"
            className={`uz-preset${st.live ? " is-live" : ""}${st.klaar && !st.live ? " is-klaar" : ""}`}
            disabled={regie.staat !== "verbonden"}
            onMouseDown={geenFocus}
            onClick={() => void zetKeuzeKlaar(regie, { soort: "ZetPresetKlaar", nummer: p.nummer })}
          >
            <span className="uz-preset-beeld">
              <PresetBeeld preset={p} stand={stand} kaart={kaart} />
              {(st.live || st.klaar) && <span className="uz-vlag">{st.live ? "Live" : "Volgende"}</span>}
            </span>
            <span className="uz-preset-naam">
              <span className="uz-preset-nummer mono">{p.nummer}</span>
              <span>
                {presetTitel(p, stand)}
                {/* zonder eigen naam heten Presets met dezelfde cijfers hetzelfde: dan helpt de vorm */}
                {!p.naam?.trim() && !p.zonder_graphic && <small>{sjabloonNaam(p.graphic, stand.sjablonen)}</small>}
              </span>
            </span>
          </button>
        );
      })}
    </div>
  );
}

/** Heel Nederland en de Provincies, altijd op dezelfde plek: op het paneel in de studio of in
 * volledig beeld. Gaat pas live met Take. */
function Provincies({ stand, opTafel, kiest }: { stand: Stand; opTafel: boolean; kiest: boolean }) {
  const regie = useRegie();
  const camera = studiocamera(stand);
  const live = liveAr(stand);
  const { ronde } = stand;
  if (kiest) {
    return (
      <div className="uz-ar-rij">
        {PROVINCIEBALK.map(({ onderdeel, code, naam }) => {
          if (!onderdeel) return null;
          const plek = ronde.volgorde.indexOf(onderdeel);
          const laatste = plek >= 0 && ronde.volgorde.length === 1;
          return (
            <button
              key={code}
              type="button"
              className={`uz-provincie${plek >= 0 ? " is-gekozen" : ""}`}
              aria-pressed={plek >= 0}
              disabled={regie.staat !== "verbonden" || laatste}
              onMouseDown={geenFocus}
              onClick={() => void regie.stuur({ soort: "ZetRonde", volgorde: tik(ronde.volgorde, onderdeel), seconden: ronde.seconden, herhaal: ronde.herhaal }, "ronde")}
            >
              <span className="uz-provincie-naam">{naam}</span>
              <span className="uz-provincie-stand">{plek >= 0 ? "Doet mee" : "Doet niet mee"}</span>
              {plek >= 0 && <span className="uz-nummer mono">{plek + 1}</span>}
            </button>
          );
        })}
      </div>
    );
  }
  return (
    <div className="uz-ar-rij">
      {PROVINCIEBALK.map(({ onderdeel, code, naam }) => {
        const st = provincieStatus(stand, onderdeel);
        const ar: Arbeeld = onderdeel ? { soort: "Provincie", provincie: onderdeel } : { soort: "Nederland" };
        return (
          <Vak
            key={code}
            naam={naam}
            onder={onderdeel ? st.soort ?? "Nog geen cijfers" : "Hele kaart"}
            klaar={opTafel ? !!stand.klaar_ar && gelijkAr(stand.klaar_ar, ar) : st.klaar}
            live={opTafel ? !!live && gelijkAr(live, ar) : st.live}
            klik={() => void zetKeuzeKlaar(regie, opTafel ? { soort: "ZetArKlaar", ar, standpunt: camera } : { soort: "ZetProvincieKlaar", provincie: onderdeel ?? undefined })}
          />
        );
      })}
      {opTafel && (
        <Vak
          naam={arNaam({ soort: "Leeg" })}
          onder="Paneel zakt weg"
          klaar={stand.klaar_ar?.soort === "Leeg"}
          live={live?.soort === "Leeg"}
          klik={() => void zetKeuzeKlaar(regie, { soort: "ZetArKlaar", ar: { soort: "Leeg" }, standpunt: camera })}
        />
      )}
    </div>
  );
}
