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
  let grootste: string | undefined;
  let maxZetels = -1;
  for (const sleutel in set.zetels) {
    const z = set.zetels[sleutel];
    if (z > maxZetels) {
      maxZetels = z;
      grootste = sleutel;
    }
  }
  return cijfers.partijen.find((p) => p.sleutel === grootste)?.kleur ?? binnen;
}

interface PresetBeeldProps {
  preset: Preset;
  stand: Stand;
  kaart: Svgkaart | null;
}

function presetBeeldGelijk(oud: PresetBeeldProps, nieuw: PresetBeeldProps): boolean {
  if (oud.preset !== nieuw.preset || oud.kaart !== nieuw.kaart) return false;
  if (oud.stand === nieuw.stand) return true;
  const p = nieuw.preset;
  if (!p.zonder_graphic) {
    return (
      oud.stand.stijl.kleuren === nieuw.stand.stijl.kleuren &&
      oud.stand.zaalplattegrond === nieuw.stand.zaalplattegrond
    );
  }
  if (p.kaartbeeld || p.standpunt) {
    if (
      oud.stand.cijfers !== nieuw.stand.cijfers ||
      oud.stand.stijl.kaart !== nieuw.stand.stijl.kaart ||
      oud.stand.standpunten !== nieuw.stand.standpunten ||
      oud.stand.cameraritten !== nieuw.stand.cameraritten ||
      oud.stand.zaalplattegrond !== nieuw.stand.zaalplattegrond ||
      oud.stand.camera.standpunt !== nieuw.stand.camera.standpunt
    ) {
      return false;
    }
  }
  return true;
}

export const PresetBeeld = memo(function PresetBeeld({ preset: p, stand, kaart }: PresetBeeldProps) {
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
}, presetBeeldGelijk);
