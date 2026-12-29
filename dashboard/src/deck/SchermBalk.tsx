// De balk bovenin elk scherm: de Uitzendmodus, de schermen, de Videowand (alleen Provinciale Staten), de
// status in één zin en de klok. Met daaronder een duidelijke melding als de server weg is.
import { useEffect, useState } from "react";
import { Lock, LockOpen, WifiOff } from "lucide-react";
import { useRegie } from "../regie/regie";
import { zichtbareSchermen } from "../regie/schermen";
import type { Scherm } from "../regie/schermen";
import { statuszin } from "../regie/systeem";
import { UITZENDMODI } from "../regie/uitzendmodus";
import { videowandStatus } from "../regie/videowand";
import type { Stand } from "../typen/Stand";

/** Hoeveel datameldingen er in de lade Systeem staan. */
function meldingen(stand: Stand | undefined): number {
  if (!stand) return 0;
  return (
    (stand.cijfers.laatste_invoer?.waarschuwingen.length ?? 0) +
    ((stand.kamer.laatste_ophaal?.fracties_nieuw.length ?? 0) > 0 ? 1 : 0) +
    (stand.uitzendmodus !== "ProvincialeStaten" && stand.zaalmelding.zonder_stoel.length > 0 ? 1 : 0)
  );
}

export function SchermBalk({ scherm, opScherm, opSysteem, opVideowand }: {
  scherm: Scherm;
  opScherm: (s: Scherm) => void;
  opSysteem: () => void;
  opVideowand: () => void;
}) {
  const regie = useRegie();
  const stand = regie.stand?.stand;
  const status = statuszin(regie.staat, regie.rendererstatus, meldingen(stand));
  const wand = videowandStatus(stand, regie.rendererstatus);
  return (
    <header className="schermbalk">
      <Halfrond />
      {stand && <span className="schermbalk-modus" title="Wissel onder Systeem">{UITZENDMODI.find((m) => m.id === stand.uitzendmodus)?.naam}</span>}
      <nav className="schermbalk-tabs" aria-label="Schermen">
        {zichtbareSchermen(stand).map((s) => (
          <button
            key={s.id}
            type="button"
            className={`schermtab${scherm === s.id ? " active" : ""}`}
            aria-current={scherm === s.id ? "page" : undefined}
            title={s.uitleg}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => opScherm(s.id)}
          >
            {s.naam}
          </button>
        ))}
      </nav>
      <div className="schermbalk-rechts">
        {wand.zichtbaar && scherm !== "redactie" && (
          <button
            type="button"
            className="statusknop"
            onMouseDown={(e) => e.preventDefault()}
            onClick={opVideowand}
            title={`Videowand: ${wand.samenvatting}`}
            aria-label={`Videowand openen, ${wand.verbonden ? "verbonden" : "niet verbonden"}${wand.vergrendeld ? ", aanraking vergrendeld" : ""}`}
          >
            <span className={`dot ${wand.stip}`} />
            Videowand
            {wand.vergrendeld ? <Lock size={14} aria-hidden /> : <LockOpen size={14} aria-hidden />}
          </button>
        )}
        <button
          type="button"
          className={`statusknop ${status.toon}`}
          onMouseDown={(e) => e.preventDefault()}
          onClick={opSysteem}
          title="Bekijk de verbindingen en meldingen"
        >
          <span className={`dot ${status.toon === "goed" ? "ok" : status.toon === "fout" ? "live" : "warn"}`} />
          {status.tekst}
        </button>
        <Klok />
      </div>
    </header>
  );
}

/** Het beeldmerk: een halfrond dat voor de helft gekleurd is, zoals de Zaal op weg naar de meerderheid. */
function Halfrond() {
  const stoelen = [7, 11.5, 16].flatMap((r, rij) => {
    const n = 5 + rij * 2;
    return Array.from({ length: n }, (_, i) => {
      const hoek = Math.PI * (1 - i / (n - 1));
      return { x: 19 + r * Math.cos(hoek), y: 19 - r * Math.sin(hoek), op: i < n / 2 };
    });
  });
  return (
    <svg className="halfrond" viewBox="0 0 38 22" width="38" height="22" aria-hidden="true">
      {stoelen.map((s, i) => <circle key={i} cx={s.x} cy={s.y} r="1.55" className={s.op ? "op" : undefined} />)}
    </svg>
  );
}

function Klok() {
  const [nu, setNu] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => setNu(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);
  return <time className="schermklok mono">{nu.toLocaleTimeString("nl-NL", { hour12: false })}</time>;
}

/** Zonder server: zeg wat er aan de hand is en dat Live blijft staan. */
export function Storingsbalk() {
  const regie = useRegie();
  if (regie.staat === "verbonden") return null;
  if (!regie.stand) {
    if (regie.staat === "verbinden") return null;
    return (
      <div className="storingsbalk" role="alert">
        <WifiOff size={18} aria-hidden />
        <span>
          <strong>Geen contact met de server.</strong> Controleer of de server aanstaat en of de sleutel klopt.
        </span>
        <button type="button" className="knop klein" onClick={regie.afmelden}>Sleutel opnieuw invullen</button>
      </div>
    );
  }
  return (
    <div className="storingsbalk" role="alert">
      <WifiOff size={18} aria-hidden />
      <span>
        <strong>Verbinding met de server is weg.</strong> Het beeld op tv blijft staan. Het dashboard probeert het elke seconde opnieuw.
      </span>
    </div>
  );
}
