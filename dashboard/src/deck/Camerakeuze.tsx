// De camera op het scherm Uitzending: vaste standpunten en rustige bewegingen van de Zaal, elk met het echte beeld
// vanaf die plek. Een beweging speelt af als de muis erop staat. Een klik zet klaar, Take zet live. De camera's van
// de studio staan op het scherm AR.
import { Eye, Play } from "lucide-react";
import { BLIJF, cameraKeuzes, passendeCameraKeuzes } from "../regie/camerarit";
import { wereldVan } from "../regie/kaart";
import { CAMERA, zetCameraKlaar, zetOvergang } from "../regie/take";
import { useRegie } from "../regie/regie";
import type { Camerakeus } from "../regie/camerarit";
import type { OvergangSoort } from "../typen/OvergangSoort";
import type { Stand } from "../typen/Stand";
import { Cameraplaatje } from "./Miniatuur";
import { Tegel } from "./Tegel";

const geenFocus = (e: React.MouseEvent) => e.preventDefault();
const OVERGANGEN: { overgang: OvergangSoort | null; naam: string; uitleg: string }[] = [
  { overgang: null, naam: "Bewegen", uitleg: "De camera rijdt er vloeiend heen. Een rustige beweging vloeit over naar haar eerste beeld" },
  { overgang: "Knippen", naam: "Knippen", uitleg: "Meteen het nieuwe beeld" },
  { overgang: "Overvloeien", naam: "Fade", uitleg: "Het nieuwe beeld vloeit zacht op" },
];

const duurVan = (k: Camerakeus): string | undefined => (k.tekst.includes(" · ") ? k.tekst.split(" · ").at(-1) : undefined);

export function Camerakeuze({ stand }: { stand: Stand }) {
  const regie = useRegie();
  const uit = regie.staat !== "verbonden";
  const zaal = stand.standpunten.filter((s) => (s.wereld ?? "Zaal") === "Zaal");
  const ritten = stand.cameraritten.filter((r) => (r.wereld ?? "Zaal") === "Zaal");
  const keuzes = passendeCameraKeuzes(zaal, ritten, "HeleZaal", stand.zaalplattegrond).filter((k) => k.letter !== BLIJF);
  const alles = cameraKeuzes(zaal, []).filter((k) => k.letter !== BLIJF);
  const vast = alles.map((k) => ({ ...k, toelichting: undefined }));
  const bewegend = keuzes.filter((k) => k.soort !== "Standpunt");
  const klaar = stand.camera.klaar_standpunt;
  const kamer = stand.uitzendmodus === "ProvincialeStaten" ? "Eerste Kamer" : "Tweede Kamer";
  const vakken = (lijst: readonly Camerakeus[]) => lijst.map((k) => (
    <Tegel
      key={k.letter}
      naam={k.naam}
      opBeeld
      beeld={<Cameraplaatje letter={k.letter} />}
      hoek={k.soort !== "Standpunt" && <><Play size={9} fill="currentColor" /> {duurVan(k)}</>}
      titel={k.toelichting ?? k.naam}
      klaar={klaar === k.letter}
      live={!stand.camera.vrij && stand.camera.standpunt === k.letter}
      klik={() => zetCameraKlaar(regie, k.letter)}
    />
  ));
  const beweging = bewegend.find((k) => k.letter === klaar);
  return (
    <div className="uz-ar camera">
      <div className="uz-ar-kop">
        <h3>Hoe de camera er komt</h3>
        <div className="keuzebalk" role="group" aria-label="Overgang van de camera">
          {OVERGANGEN.map(({ overgang, naam, uitleg }) => (
            <button key={naam} type="button" aria-pressed={(stand.camera.overgang ?? null) === overgang || (overgang === null && stand.camera.overgang === "Bewegen")} disabled={uit} title={uitleg} onMouseDown={geenFocus} onClick={() => zetOvergang(regie, overgang)}>
              {naam}
            </button>
          ))}
        </div>
        {beweging && (
          <button type="button" className="rondje-knop" disabled={uit} onMouseDown={geenFocus} onClick={() => void regie.stuur({ soort: "ProbeerInVoorbeeld", letter: beweging.letter }, CAMERA)}>
            <Eye size={18} /> Bekijk eerst in Volgende
          </button>
        )}
      </div>
      <h3>{kamer}: vaste camera's</h3>
      <div className="kz-cameras">{vakken(vast)}</div>
      {bewegend.length > 0 && (
        <>
          <h3>{kamer}: rustige bewegingen <small>Ga erop staan om ze te bekijken</small></h3>
          <div className="kz-cameras">{vakken(bewegend)}</div>
        </>
      )}
      {wereldVan(stand, stand.camera.standpunt) === "Kaart" && <p className="uz-uitleg">Op de kaart kiest een provincie zelf haar camera. Kies die bij Uitslagen.</p>}
    </div>
  );
}
