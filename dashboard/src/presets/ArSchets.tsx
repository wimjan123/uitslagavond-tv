// Klein beeld van een AR-beeld: het glazen paneel met het land of de blokken erop.
import { memo } from "react";
import { hoogsteSet, setsIn } from "../cijfers/onderdelen";
import type { Arbeeld } from "../typen/Arbeeld";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Stand } from "../typen/Stand";
import type { Svgkaart } from "../typen/Svgkaart";
import { projecteerStoelen } from "../regie/uitzendmodus";
import { Kaartplaatje } from "./Kaartplaatje";

function kaartbeeldVan(ar: Arbeeld): Kaartbeeld | null {
  const basis = { legenda: false, labels: false };
  switch (ar.soort) {
    case "Zetellijn":
    case "ZetellijnProvincie":
    case "Nederland":
    case "Provincie":
    case "ProvincieVerschil":
      return { modus: "GrootstePartij", ...basis };
    case "Partijsterkte":
      return { modus: "Partijsterkte", partij: ar.partij, ...basis };
    case "Partijverschil":
      return { modus: "WinstEnVerlies", partij: ar.partij, ...basis };
    case "Binnen":
      return { modus: "Binnen", ...basis };
    default:
      return null;
  }
}

export const ArSchets = memo(function ArSchets({ ar, stand, kaart }: { ar: Arbeeld; stand: Stand; kaart: Svgkaart | null }) {
  const kb = kaartbeeldVan(ar);
  const provincie = "provincie" in ar ? ar.provincie : null;
  const set = hoogsteSet(setsIn(stand.cijfers, "EersteKamer"));
  const partijen = stand.cijfers.partijen
    .map((p) => ({ kleur: p.kleur, sleutel: p.sleutel, zetels: set?.zetels[p.sleutel] ?? 0 }))
    .filter((p) => p.zetels > 0)
    .sort((a, b) => b.zetels - a.zetels);
  const kabinet = partijen.filter((p) => stand.kabinet?.includes(p.sleutel)).reduce((n, p) => n + p.zetels, 0);
  const extra = ar.soort === "ZetellijnMet" ? partijen.find((p) => p.sleutel === ar.partij && !stand.kabinet?.includes(p.sleutel)) : undefined;
  return (
    <div className="ar-schets" role="img" aria-label={ar.soort.startsWith("Zetellijn") ? "Uitslag op de podiumrand" : "AR-paneel op de tafel"}>
      <div className="ar-schets-glas">
        {kb && kaart && <Kaartplaatje kaart={kaart} cijfers={stand.cijfers} stijl={stand.stijl.kaart} kaartbeeld={kb} provincie={provincie} />}
        {(ar.soort === "EersteKamerStaven" || ar.soort === "ZetellijnEersteKamer") && (
          <svg className="schets" viewBox="0 0 100 100">
            {partijen.slice(0, 7).map((p, i) => {
              const h = (72 * p.zetels) / partijen[0].zetels;
              return <rect key={p.sleutel} x={8 + i * 12.4} y={90 - h} width="9" height={h} fill={p.kleur} />;
            })}
          </svg>
        )}
        {(ar.soort === "ZetellijnKabinet" || ar.soort === "ZetellijnMet") && (
          <svg className="schets" viewBox="0 0 100 100">
            {Array.from({ length: 75 }, (_, i) => {
              const kleur = i < kabinet ? "#50bdff" : extra && i < kabinet + extra.zetels ? extra.kleur : i < 38 ? "#ff994b" : "#516187";
              return <rect key={i} x={5 + i * 1.2} y="43" width="0.93" height="14" fill={kleur} />;
            })}
            <path d="M 50.6 37 v 26" stroke="#ff994b" strokeWidth="1.5" />
          </svg>
        )}
        {(ar.soort === "Kabinet" || ar.soort === "KabinetMet") && (
          <svg className="schets" viewBox="0 0 100 100">
            <rect x="8" y="44" width="84" height="16" fill="#ffffff" fillOpacity="0.16" />
            {partijen.filter((p) => stand.kabinet?.includes(p.sleutel) || (ar.soort === "KabinetMet" && p.sleutel === ar.partij)).reduce<{ x: number; delen: React.ReactNode[] }>((a, p) => {
              const b = (84 * p.zetels) / 75;
              a.delen.push(<rect key={p.sleutel} x={a.x} y="44" width={Math.max(b - 0.8, 0.5)} height="16" fill={p.kleur} />);
              a.x += b;
              return a;
            }, { x: 8, delen: [] }).delen}
            <path d={`M ${8 + (84 * 38) / 75} 38 v 28`} stroke="#ffc94d" strokeWidth="2" />
          </svg>
        )}
        {ar.soort === "EersteKamerZaal" && <KleineZaal stand={stand} partijen={partijen} />}
      </div>
    </div>
  );
});

function KleineZaal({ stand, partijen }: { stand: Stand; partijen: { kleur: string; zetels: number }[] }) {
  const plattegrond = stand.zaalplattegrond;
  if (!plattegrond) return null;
  const kleuren = partijen.flatMap((p) => Array.from({ length: p.zetels }, () => p.kleur));
  const plekken = projecteerStoelen(plattegrond.stoelen);
  return (
    <svg className="schets" viewBox="80 40 160 116">
      {plattegrond.stoelvolgorde.map((stoel, i) => (
        <rect key={stoel} x={plekken[stoel].x - 2.6} y={plekken[stoel].y - 2.6} width="5.2" height="5.2" fill={kleuren[i] ?? "#6b7280"} />
      ))}
    </svg>
  );
}
