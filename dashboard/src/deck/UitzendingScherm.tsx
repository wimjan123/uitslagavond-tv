// Uitzending: het scherm van de regie tijdens de uitzending. Volgende en Live groot naast elkaar,
// drie vaste knoppen (Take, Uit beeld, Alles uit) en daaronder de Presets of de Provincies. Eén
// klik zet klaar, Take zet live. Al het andere staat in Voorbereiden.
import { useState } from "react";
import { Play, RefreshCw, RotateCcw, Square, Trash2 } from "lucide-react";
import { sjabloonNaam } from "../graphic";
import { PresetBeeld } from "../presets/PresetBeeld";
import { Schets } from "../presets/Schets";
import { presetTitel, statusVan } from "../presets/presets";
import { ietsLive, liveTekst, volgendeTekst } from "../regie/beeldtekst";
import type { Beeldtekst } from "../regie/beeldtekst";
import { geldigHerstel, herstel, useHerstel } from "../regie/herstel";
import { arNaam, feedVan, gelijkAr, liveAr, STUDIOBEWEGINGEN, studiocamera, studiocameras, trackingLive } from "../regie/ar";
import { PROVINCIEBALK, provincieStatus } from "../regie/provinciebalk";
import { useBeelden, useRegie } from "../regie/regie";
import { useSvgkaart } from "../regie/svgkaart";
import { allesUit, kan, voerUit, zetKeuzeKlaar } from "../regie/take";
import type { Arbeeld } from "../typen/Arbeeld";
import type { Stand } from "../typen/Stand";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();

export function UitzendingScherm({ opVoorbereiden }: { opVoorbereiden: () => void }) {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const ongedaan = geldigHerstel(useHerstel(), stand);
  const verbonden = regie.staat === "verbonden";
  const [lijst, setLijst] = useState<"presets" | "provincies" | "ar">("presets");
  const ps = stand?.uitzendmodus === "ProvincialeStaten";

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

      <section className="uz-lijst" aria-label={{ presets: "Presets", provincies: "Provincies", ar: "AR in de studio" }[lijst]}>
        {ps && (
          <div className="keuzebalk" role="group" aria-label="Wat wil je klaarzetten">
            <button type="button" aria-pressed={lijst === "presets"} onMouseDown={geenFocus} onClick={() => setLijst("presets")}>Presets</button>
            <button type="button" aria-pressed={lijst === "provincies"} onMouseDown={geenFocus} onClick={() => setLijst("provincies")}>Provincies</button>
            {stand.studio && (
              <button type="button" aria-pressed={lijst === "ar"} onMouseDown={geenFocus} onClick={() => setLijst("ar")}>AR in de studio</button>
            )}
          </div>
        )}
        {ps && lijst === "provincies" ? (
          <Provincies stand={stand} />
        ) : ps && stand.studio && lijst === "ar" ? (
          <ArInStudio stand={stand} />
        ) : <Presets stand={stand} opVoorbereiden={opVoorbereiden} />}
      </section>
    </div>
  );
}

function Beeldvak({ kant, tekst, leeg, stand }: { kant: "volgende" | "live"; tekst: Beeldtekst | null; leeg: string; stand: Stand }) {
  const regie = useRegie();
  const beelden = useBeelden();
  const kaart = useSvgkaart(regie.sleutel);
  const beeld = kant === "live" ? beelden.Ether : beelden.Voorbeeld;
  const graphic = (kant === "live" ? stand.ether : stand.klaar)?.graphic;
  return (
    <section className={`uz-beeld ${kant}${tekst ? " vol" : ""}`} aria-label={kant === "live" ? "Live" : "Volgende"}>
      <header>
        <strong>{kant === "live" ? "Live" : "Volgende"}</strong>
        <span className="uz-beeld-titel">{tekst?.titel ?? leeg}</span>
        {tekst?.onder && <span className="uz-beeld-onder" title={tekst.onder}>{tekst.onder}</span>}
      </header>
      <div className="uz-beeld-vlak">
        {beeld ? (
          <img src={beeld} alt="" draggable={false} />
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

/** Wat er op het AR-paneel komt, en vanaf welke studiocamera. Allebei gaan pas live met Take. */
function ArInStudio({ stand }: { stand: Stand }) {
  const regie = useRegie();
  const verbonden = regie.staat === "verbonden";
  const camera = studiocamera(stand);
  const cameras = studiocameras(stand);
  const bewegend = cameras.filter((s) => feedVan(s.letter) !== null);
  const tracking = trackingLive(stand, regie.rendererstatus.verbonden);
  const live = liveAr(stand);
  const cameraLive = live && stand.camera.standpunt;
  // een andere camera houdt het paneel dat klaarstaat of live is
  const inhoud: Arbeeld = stand.klaar_ar ?? live ?? { soort: "Nederland" };
  const beelden: { ar: Arbeeld; onder: string }[] = [
    { ar: { soort: "Nederland" }, onder: "Hele kaart" },
    ...PROVINCIEBALK.flatMap(({ onderdeel }) =>
      onderdeel ? [{ ar: { soort: "Provincie" as const, provincie: onderdeel }, onder: provincieStatus(stand, onderdeel).soort ?? "Nog geen cijfers" }] : [],
    ),
    { ar: { soort: "Leeg" }, onder: "Paneel zakt weg" },
  ];
  const vak = (sleutel: string, naam: string, onder: string | null, st: { klaar: boolean; live: boolean }, klik: () => void) => (
    <button
      key={sleutel}
      type="button"
      className={`uz-provincie${st.live ? " is-live" : ""}${st.klaar && !st.live ? " is-klaar" : ""}`}
      disabled={!verbonden}
      onMouseDown={geenFocus}
      onClick={klik}
    >
      <span className="uz-provincie-naam">{naam}</span>
      {onder && <span className="uz-provincie-stand">{onder}</span>}
      {(st.live || st.klaar) && <span className="uz-vlag">{st.live ? "Live" : "Volgende"}</span>}
    </button>
  );
  const cameravak = (letter: string, naam: string) =>
    vak(letter, naam, null, { klaar: stand.camera.klaar_standpunt === letter, live: cameraLive === letter }, () =>
      void zetKeuzeKlaar(regie, { soort: "ZetArKlaar", ar: inhoud, standpunt: letter }),
    );
  return (
    <div className="uz-ar">
      <div className="uz-ar-rij">
        {beelden.map(({ ar, onder }) =>
          vak(arNaam(ar), arNaam(ar).replace("AR: ", ""), onder, { klaar: !!stand.klaar_ar && gelijkAr(stand.klaar_ar, ar), live: !!live && gelijkAr(live, ar) }, () =>
            void zetKeuzeKlaar(regie, { soort: "ZetArKlaar", ar, standpunt: camera }),
          ),
        )}
      </div>
      <div className="uz-ar-kop">
        <h3>Vaste studiocamera</h3>
        <div className="keuzebalk uz-ar-zoom" role="group" aria-label="Beweging van de studiocamera">
          {STUDIOBEWEGINGEN.map(({ beweging, naam, uitleg }) => (
            <button
              key={beweging}
              type="button"
              aria-pressed={(stand.studio?.beweging ?? "Stil") === beweging}
              disabled={!verbonden}
              title={uitleg}
              onMouseDown={geenFocus}
              onClick={() => void regie.stuur({ soort: "ZetStudiobeweging", beweging }, "studio")}
            >
              {naam}
            </button>
          ))}
        </div>
        {stand.studio?.ledwand && (
          <label className="uz-ar-beweging" onMouseDown={geenFocus} title="Zet de zetels van de Eerste Kamer op de ledwand. Werkt meteen, ook live.">
            <input
              type="checkbox"
              checked={!!stand.studio.ledwand_aan}
              disabled={!verbonden}
              onChange={(e) => void regie.stuur({ soort: "ZetLedwand", aan: e.target.checked }, "studio")}
            />
            Eerste Kamer op de ledwand
          </label>
        )}
        <span className="uz-ar-meteen">Werkt meteen, ook live</span>
      </div>
      <div className="uz-ar-rij">
        {cameras.filter((s) => feedVan(s.letter) === null).map((s) => cameravak(s.letter, s.naam))}
      </div>
      {bewegend.length > 0 && (
        <>
          <div className="uz-ar-kop">
            <h3>Bewegende camera, gevolgd op beeld</h3>
            {tracking && <span className={`uz-tracking ${tracking.soort}`} role="status">{tracking.tekst}</span>}
          </div>
          <div className="uz-ar-rij">{bewegend.map((s) => cameravak(s.letter, s.naam))}</div>
        </>
      )}
    </div>
  );
}

function Provincies({ stand }: { stand: Stand }) {
  const regie = useRegie();
  return (
    <div className="uz-provincies">
      {PROVINCIEBALK.map(({ onderdeel, code, naam }) => {
        const st = provincieStatus(stand, onderdeel);
        return (
          <button
            key={code}
            type="button"
            className={`uz-provincie${st.live ? " is-live" : ""}${st.klaar && !st.live ? " is-klaar" : ""}`}
            disabled={regie.staat !== "verbonden"}
            onMouseDown={geenFocus}
            onClick={() => void zetKeuzeKlaar(regie, { soort: "ZetProvincieKlaar", provincie: onderdeel ?? undefined })}
          >
            <span className="uz-provincie-naam">{naam}</span>
            <span className="uz-provincie-stand">{onderdeel ? st.soort ?? "Nog geen cijfers" : "Hele kaart"}</span>
            {(st.live || st.klaar) && <span className="uz-vlag">{st.live ? "Live" : "Volgende"}</span>}
          </button>
        );
      })}
    </div>
  );
}
