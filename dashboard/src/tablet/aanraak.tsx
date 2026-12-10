// Aanraakcomponenten van de Presentator-tablet (#72), ook bruikbaar voor de Videowand (#74).
// Ze sturen zelf niets naar de server: de ouder beslist wat een tik doet.
import { Check } from "lucide-react";
import type { KamerTegel } from "../coalitie/meerderheid";
import { Provinciekaart } from "../regie/Provinciekaart";
import { Meerderheidsspoor } from "../coalitie/Meerderheidsspoor";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Svgkaart } from "../typen/Svgkaart";

/**
 * De SVG-kaart van de 12 Provincies (uit `GET /api/kaart`, zie `useSvgkaart`) als grote
 * aanraakvlakken. `preview` en `live` kleuren de rand groen en rood, `binnen` vult een Provincie
 * met cijfers iets lichter.
 */
export function Aanraakkaart({ svg, preview, live, binnen, opTik, label = "Kaart van Nederland" }: {
  svg: Svgkaart | null;
  preview?: Onderdeel | null;
  live?: Onderdeel | null;
  binnen?: (o: Onderdeel) => boolean;
  opTik: (o: Onderdeel) => void;
  label?: string;
}) {
  if (!svg) return <p className="aanraak-leeg">De kaart wordt geladen…</p>;
  const klas = (o: Onderdeel) =>
    ["kaart-provincie", "aanraak-provincie", binnen?.(o) && "binnen", o === live && "is-live", o === preview && "is-preview"]
      .filter(Boolean)
      .join(" ");
  return (
    <Provinciekaart
      svg={svg}
      klas={klas}
      opKies={opTik}
      naam={(p) => p.naam}
      label={label}
      className="aanraakkaart"
      ingedrukt={(o) => o === preview}
    />
  );
}

/**
 * Grote partijtegels met Eerste en Tweede Kamer-zetels (uit `kamerTegels`). Een gekozen tegel
 * krijgt een amberrand en een vinkje.
 */
export function Kamertegels({ tegels, gekozen, opTik }: {
  tegels: readonly KamerTegel[];
  gekozen: ReadonlySet<string>;
  opTik: (partij: string) => void;
}) {
  return (
    <div className="aanraak-tegels">
      {tegels.map(({ partij, ek, tk }) => {
        const aan = gekozen.has(partij.sleutel);
        return (
          <button
            key={partij.sleutel}
            type="button"
            className={`aanraak-tegel${aan ? " active" : ""}`}
            aria-pressed={aan}
            aria-label={`${partij.naam}, ${ek} Eerste Kamer, ${tk} Tweede Kamer`}
            onClick={() => opTik(partij.sleutel)}
          >
            <span className="aanraak-tegel-kop">
              <span className="partij-swatch" style={{ background: partij.kleur }} />
              <span className="aanraak-tegel-naam">{partij.kort || partij.naam}</span>
              {aan && <Check size={18} className="aanraak-vinkje" />}
            </span>
            <span className="aanraak-tegel-zetels mono">
              <span><small>EK</small> {ek}</span>
              <span><small>TK</small> {tk}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}

/** Eén Kamer: het getal tegen de drempel en een balk met de gekozen Partijen. */
export function Kamerstand({ naam, aantal, drempel, capaciteit, tegels, gekozen, kamer }: {
  naam: string;
  aantal: number | undefined;
  drempel: number;
  capaciteit: number;
  tegels: readonly KamerTegel[];
  gekozen: ReadonlySet<string>;
  kamer: "ek" | "tk";
}) {
  const gehaald = aantal !== undefined && aantal >= drempel;
  return (
    <div className={`aanraak-kamer${gehaald ? " gehaald" : ""}`}>
      <div className="aanraak-kamer-kop">
        <span className="aanraak-kamer-naam">{naam}</span>
        {aantal === undefined ? (
          <span className="aanraak-kamer-marge">Geen cijfers</span>
        ) : (
          <span className="aanraak-kamer-marge">{gehaald ? "Meerderheid" : `${drempel - aantal} tekort`}</span>
        )}
      </div>
      <div className="aanraak-kamer-getal mono">
        <strong>{aantal ?? "–"}</strong>
        <span> / {drempel}</span>
      </div>
      <Meerderheidsspoor tegels={tegels} gekozen={gekozen} kamer={kamer} capaciteit={capaciteit} drempel={drempel} className="aanraak-spoor" />
    </div>
  );
}
