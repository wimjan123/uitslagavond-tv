// Het kleine beeld van een Preset, ook als hij geen Graphic heeft: dan de Kaart in de kleuren die
// hij krijgt, of een teken voor de Stoelen of de camera.
import { memo } from "react";
import { Camera, Sparkles } from "lucide-react";
import { plekNaam } from "../regie/beeldtekst";
import { provincieVan, wereldVan } from "../regie/kaart";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Svgkaart } from "../typen/Svgkaart";
import { ArSchets } from "./ArSchets";
import { Kaartplaatje } from "./Kaartplaatje";
import { Schets } from "./Schets";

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
  if (p.kaartbeeld || p.standpunt || p.ar) {
    if (
      oud.stand.cijfers !== nieuw.stand.cijfers ||
      oud.stand.kabinet !== nieuw.stand.kabinet ||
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
  if (p.ar) return <ArSchets ar={p.ar} stand={stand} kaart={kaart} />;
  if (kaart && (p.kaartbeeld || (p.standpunt && wereldVan(stand, p.standpunt) === "Kaart"))) {
    return <Kaartplaatje kaart={kaart} cijfers={stand.cijfers} stijl={stand.stijl.kaart} kaartbeeld={p.kaartbeeld} provincie={provincieVan(stand, p.standpunt)} />;
  }
  return (
    <div className="presetbeeld-teken">
      {p.stoelbeeld ? <Sparkles size={22} /> : <Camera size={22} />}
      <span>{p.stoelbeeld ? "Stoelen kleuren" : p.standpunt ? plekNaam(stand, p.standpunt) : "Camera"}</span>
    </div>
  );
}, presetBeeldGelijk);
