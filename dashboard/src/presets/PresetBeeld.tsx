// Het kleine beeld van een Preset, ook als hij geen Graphic heeft: dan de Kaart in de kleuren die
// hij krijgt, of een teken voor de Stoelen of de camera.
import { memo } from "react";
import { Camera, Sparkles } from "lucide-react";
import { hoogsteSet, setsIn } from "../cijfers/onderdelen";
import { plekNaam } from "../regie/beeldtekst";
import { provincieVan, wereldVan } from "../regie/kaart";
import type { Cijfers } from "../typen/Cijfers";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Kaartstijl } from "../typen/Kaartstijl";
import type { Onderdeel } from "../typen/Onderdeel";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Svgkaart } from "../typen/Svgkaart";
import { STANDAARD_STIJL } from "../typen/standaardStijl";
import { Schets } from "./Schets";

// de server vult de standaard altijd helemaal in
const STANDAARD = STANDAARD_STIJL.kaart!;

/** De kleur van een Provincie op het kleine beeld; de schalen per Partij blijven hier neutraal. */
function provinciekleur(cijfers: Cijfers, kb: Kaartbeeld | undefined, stijl: Kaartstijl, o: Onderdeel): string {
  const set = kb && hoogsteSet(setsIn(cijfers, o));
  if (!set) return stijl.neutraal;
  const binnen = stijl.binnen ?? STANDAARD.binnen!;
  if (kb.modus !== "GrootstePartij") return binnen;
  const [grootste] = Object.entries(set.zetels).sort((a, b) => b[1] - a[1])[0] ?? [];
  return cijfers.partijen.find((p) => p.sleutel === grootste)?.kleur ?? binnen;
}

export const PresetBeeld = memo(function PresetBeeld({ preset: p, stand, kaart }: { preset: Preset; stand: Stand; kaart: Svgkaart | null }) {
  if (!p.zonder_graphic) {
    return <Schets graphic={p.graphic} kleuren={stand.stijl.kleuren} plattegrond={stand.zaalplattegrond} kaart={kaart} />;
  }
  if (kaart && (p.kaartbeeld || (p.standpunt && wereldVan(stand, p.standpunt) === "Kaart"))) {
    const [x, y, b, h] = kaart.view_box;
    const stijl = stand.stijl.kaart ?? STANDAARD;
    const uitgelicht = provincieVan(stand, p.standpunt);
    return (
      <svg className="schets" viewBox={`${x} ${y - h * 0.06} ${b} ${h * 1.12}`} role="img" aria-label="Klein beeld: Kaart van Nederland" style={{ background: stijl.zee }}>
        {kaart.provincies.map((q) => (
          <path
            key={q.code}
            d={q.pad}
            fillRule="evenodd"
            fill={provinciekleur(stand.cijfers, p.kaartbeeld, stijl, q.code)}
            opacity={uitgelicht && uitgelicht !== q.code ? 0.35 : 1}
            stroke={stijl.zee}
            strokeWidth={1}
            vectorEffect="non-scaling-stroke"
          />
        ))}
      </svg>
    );
  }
  return (
    <div className="presetbeeld-teken">
      {p.stoelbeeld ? <Sparkles size={22} /> : <Camera size={22} />}
      <span>{p.stoelbeeld ? "Stoelen kleuren" : p.standpunt ? plekNaam(stand, p.standpunt) : "Camera"}</span>
    </div>
  );
});
