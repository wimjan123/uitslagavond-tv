// Zaal & Kaart (Provinciale Staten): een gereedschapsschakelaar tussen de Zaal van de Eerste Kamer
// en de Kaart van Nederland. Hij kiest alleen het gereedschap in deze werkruimte; de wereld in
// Preview en Live wisselt pas met een klaargezet Standpunt en Take.
import { useState } from "react";
import { Armchair, Map as KaartIcoon } from "lucide-react";
import { KaartWerkruimte } from "./KaartWerkruimte";
import { ZaalCameraWerkruimte } from "./ZaalCameraWerkruimte";

type Gereedschap = "Zaal" | "Kaart";

// blijft staan als de Regie even naar een andere werkruimte gaat
let onthouden: Gereedschap = "Zaal";

export function ZaalKaartWerkruimte() {
  const [gereedschap, setGereedschap] = useState<Gereedschap>(onthouden);

  function kies(g: Gereedschap) {
    onthouden = g;
    setGereedschap(g);
  }

  return (
    <div className="wereld-werkruimte">
      <div className="wereld-balk">
        <div className="seg" role="group" aria-label="Gereedschap">
          <button
            type="button"
            aria-pressed={gereedschap === "Zaal"}
            className={gereedschap === "Zaal" ? "active" : ""}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => kies("Zaal")}
          >
            <Armchair size={13} />
            Zaal (EK)
          </button>
          <button
            type="button"
            aria-pressed={gereedschap === "Kaart"}
            className={gereedschap === "Kaart" ? "active" : ""}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => kies("Kaart")}
          >
            <KaartIcoon size={13} />
            Kaart (NL)
          </button>
        </div>
        <span className="wereld-uitleg">Kies het gereedschap. Live wisselt pas van wereld bij Take.</span>
      </div>
      {gereedschap === "Zaal" ? <ZaalCameraWerkruimte /> : <KaartWerkruimte />}
    </div>
  );
}
