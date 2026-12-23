// Welke Partijen er in het Kabinet zitten, voor alle Graphics die het tonen: Kabinetsstand, Meerderheid en
// de kleine teller. Een tik werkt meteen, ook in wat live is.
import { doetMee, hoogsteSet, setsIn } from "../cijfers/onderdelen";
import { kamerTegels, totalen } from "../coalitie/meerderheid";
import { wissel, zetelsVan } from "../coalitie/coalitie";
import { useRegie } from "../regie/regie";
import type { Stand } from "../typen/Stand";

export function Partijkeuze({ stand }: { stand: Stand }) {
  const regie = useRegie();
  const kabinet = stand.kabinet ?? [];
  const ps = stand.uitzendmodus === "ProvincialeStaten";
  const ek = ps ? hoogsteSet(setsIn(stand.cijfers, "EersteKamer")) : undefined;
  const tkSet = hoogsteSet(setsIn(stand.cijfers, "TweedeKamer")) ?? setsIn(stand.cijfers, "TweedeKamer")[0];
  const context = ps ? stand.coalitiecontext : undefined;
  const tegels = kamerTegels({
    partijen: [...stand.cijfers.partijen, ...(context?.tweede_kamer?.partijen ?? [])],
    ek: ek?.zetels,
    tk: context?.tweede_kamer?.set.zetels ?? (tkSet ? zetelsVan(stand, tkSet.id) : undefined),
    koppelingen: context?.koppelingen,
  }).filter((t) => kabinet.includes(t.partij.sleutel) || doetMee(t.partij, "EersteKamer") || doetMee(t.partij, "TweedeKamer"));
  const som = totalen(tegels, kabinet);
  const kamers = [
    ...(ek ? [{ naam: "Eerste Kamer", aantal: som.ek, grens: 38 }] : []),
    { naam: "Tweede Kamer", aantal: som.tk, grens: 76 },
  ];
  return (
    <div className="uz-ar">
      <div className="uz-ar-kop">
        <h3>Partijen in het kabinet</h3>
        {kamers.map(({ naam, aantal, grens }) => (
          <span key={naam} className={`partij-som${aantal >= grens ? " gehaald" : ""}`}>
            {naam} <strong className="mono">{aantal}</strong> van {grens} nodig
          </span>
        ))}
        <span className="uz-ar-meteen">Werkt meteen, ook live. Geldt voor Kabinetsstand, Meerderheid en de kleine teller.</span>
      </div>
      <div className="uz-ar-rij">
        {tegels.map((t) => {
          const aan = kabinet.includes(t.partij.sleutel);
          return (
            <button
              key={t.partij.sleutel}
              type="button"
              className={`uz-provincie partij-vak${aan ? " is-gekozen" : ""}`}
              aria-pressed={aan}
              disabled={regie.staat !== "verbonden" || (aan && kabinet.length === 1)}
              title={aan && kabinet.length === 1 ? "Er moet minstens één partij in zitten" : t.partij.naam}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => void regie.stuur({ soort: "KiesPartijen", partijen: wissel(kabinet, t.partij.sleutel) }, "partijen")}
            >
              <i style={{ background: t.partij.kleur }} aria-hidden="true" />
              <span className="uz-provincie-naam">{t.partij.kort || t.partij.naam}</span>
              <span className="uz-provincie-stand">{ek ? `EK ${t.ek} · TK ${t.tk}` : `${t.tk} zetels`}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
