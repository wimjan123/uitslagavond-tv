// Het kleine beeld van een keuze: het echte beeld uit de Renderer, en zolang dat er niet is een schets met de cijfers
// van nu. Een beweging speelt af zolang de muis erop staat.
import { useState } from "react";
import type { ReactNode } from "react";
import { Camera } from "lucide-react";
import { useMiniatuur } from "../regie/miniaturen";
import type { Opdracht } from "../typen/Opdracht";

export function Miniatuur({ opdracht, schets }: { opdracht: Opdracht | null; schets: () => ReactNode }) {
  const { plaatje, oud } = useMiniatuur(opdracht);
  const [speelt, setSpeelt] = useState(false);
  if (!plaatje) return <span className="mini">{schets()}</span>;
  const { film } = plaatje;
  return (
    <span
      className={`mini echt${oud ? " oud" : ""}`}
      onPointerEnter={film && ((e) => e.pointerType === "mouse" && setSpeelt(true))}
      onPointerLeave={film && (() => setSpeelt(false))}
    >
      <img key={plaatje.url} src={plaatje.url} alt="" draggable={false} decoding="async" />
      {film && speelt && (
        <span
          className="mini-film"
          style={{
            backgroundImage: `url(${film.url})`,
            backgroundSize: `100% ${film.beelden * 100}%`,
            animationTimingFunction: `steps(${film.beelden - 1})`,
          }}
        />
      )}
      {oud && <span className="mini-oud">Nieuw beeld volgt</span>}
    </span>
  );
}

/** Wat je vanaf dit Standpunt ziet, of de hele beweging van een Camerarit, in een lege Zaal. */
export function Cameraplaatje({ letter }: { letter: string }) {
  return <Miniatuur opdracht={{ soort: "ZetCameraKlaar", letter }} schets={() => <span className="mini-teken"><Camera size={22} /></span>} />;
}
