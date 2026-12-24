// De SVG-kaart van de 12 Provincies (uit `GET /api/kaart`, zie `useSvgkaart`) met hun codes, als
// klikbare of aantikbare vlakken. Gedeeld door de Kaart in Zaal & Kaart en de tablet; de ouder
// geeft de klassen per Provincie en beslist wat een klik doet.
import { memo } from "react";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Svgkaart } from "../typen/Svgkaart";
import type { Svgprovincie } from "../typen/Svgprovincie";
import { PROVINCIECODE } from "./provinciebalk";

export const Provinciekaart = memo(function Provinciekaart({ svg, klas, opKies, naam, label, className, letter = 0.04, zonderFocus = false, ingedrukt }: {
  svg: Svgkaart;
  /** De klassen van het pad van een Provincie. */
  klas: (o: Onderdeel) => string;
  opKies: (o: Onderdeel) => void;
  /** Wat een schermlezer bij een Provincie zegt. */
  naam: (p: Svgprovincie) => string;
  label: string;
  className?: string;
  /** De hoogte van de codes als deel van de hoogte van de kaart. */
  letter?: number;
  /** Een klik met de muis neemt de focus niet (zodat sneltoetsen blijven werken). */
  zonderFocus?: boolean;
  /** Of de knop van een Provincie ingedrukt is (`aria-pressed`). */
  ingedrukt?: (o: Onderdeel) => boolean;
}) {
  const [vx, vy, vb, vh] = svg.view_box;
  const hoogte = vh * letter;
  return (
    <svg className={className} viewBox={`${vx} ${vy} ${vb} ${vh}`} role="group" aria-label={label}>
      {svg.provincies.map((p) => (
        <path
          key={p.code}
          d={p.pad}
          fillRule="evenodd"
          className={klas(p.code)}
          role="button"
          tabIndex={0}
          aria-label={naam(p)}
          aria-pressed={ingedrukt?.(p.code)}
          onMouseDown={zonderFocus ? (e) => e.preventDefault() : undefined}
          onClick={() => opKies(p.code)}
          onKeyDown={(e) => {
            if (e.key === "Enter") opKies(p.code);
          }}
        >
          <title>{p.naam}</title>
        </path>
      ))}
      {svg.provincies.map((p) => (
        <text key={`${p.code}-code`} x={p.labelpunt[0]} y={p.labelpunt[1] + hoogte * 0.35} fontSize={hoogte} className="kaart-code">
          {PROVINCIECODE[p.code] ?? p.code}
        </text>
      ))}
    </svg>
  );
});
