import { Video } from "lucide-react";
import { feedVan, liveAr, STUDIOBEWEGINGEN, STUDIOTEMPOS, studiocameras, trackingLive } from "../regie/ar";
import { useRegie } from "../regie/regie";
import { zetKeuzeKlaar } from "../regie/take";
import type { Arbeeld } from "../typen/Arbeeld";
import type { Stand } from "../typen/Stand";
import { Miniatuur } from "./Miniatuur";
import { Tegel } from "./Tegel";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();

/** Vanaf welke studiocamera je het paneel ziet. Een andere camera houdt wat er klaarstaat of live is. */
export function Studiocameras({ stand, zonderAr }: { stand: Stand; zonderAr: React.ReactNode }) {
  const regie = useRegie();
  const verbonden = regie.staat === "verbonden";
  const cameras = studiocameras(stand);
  const bewegend = cameras.filter((s) => feedVan(s.letter) !== null);
  const tracking = trackingLive(stand, regie.rendererstatus.verbonden);
  const live = liveAr(stand);
  const cameraLive = live && stand.camera.standpunt;
  const inhoud: Arbeeld = stand.klaar_ar ?? live ?? { soort: "Nederland" };
  const cameravak = (letter: string, naam: string) => (
    <Tegel
      key={letter}
      naam={naam}
      opBeeld
      beeld={<Miniatuur opdracht={feedVan(letter) === null ? { soort: "ZetCameraKlaar", letter } : null} schets={() => <span className="mini-teken"><Video size={22} /></span>} />}
      klaar={stand.camera.klaar_standpunt === letter}
      live={cameraLive === letter}
      klik={() => void zetKeuzeKlaar(regie, { soort: "ZetArKlaar", ar: inhoud, standpunt: letter })}
    />
  );
  return (
    <>
      <div className="uz-ar-kop">
        <h3>Vaste camera</h3>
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
        {(stand.studio?.beweging ?? "Stil") !== "Stil" && (
          <div className="keuzebalk" role="group" aria-label="Snelheid van de zoom">
            {STUDIOTEMPOS.map(({ tempo, naam }) => (
              <button
                key={tempo}
                type="button"
                aria-pressed={(stand.studio?.tempo ?? "Gewoon") === tempo}
                disabled={!verbonden}
                onMouseDown={geenFocus}
                onClick={() => void regie.stuur({ soort: "ZetStudiobeweging", beweging: stand.studio?.beweging ?? "Stil", tempo }, "studio")}
              >
                {naam}
              </button>
            ))}
          </div>
        )}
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
      <div className="kz-cameras">
        {zonderAr}
        {cameras.filter((s) => feedVan(s.letter) === null).map((s) => cameravak(s.letter, s.naam))}
      </div>
      {bewegend.length > 0 && (
        <>
          <div className="uz-ar-kop">
            <h3>Bewegende camera, gevolgd op beeld</h3>
            {tracking && <span className={`uz-tracking ${tracking.soort}`} role="status">{tracking.tekst}</span>}
          </div>
          <div className="kz-cameras">{bewegend.map((s) => cameravak(s.letter, s.naam))}</div>
        </>
      )}
    </>
  );
}
