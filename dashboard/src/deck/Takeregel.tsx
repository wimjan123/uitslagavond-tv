// De regel naast Take: wat er verandert als je drukt. Bij een weigering van de server staat hier waarom.
import { useRegie } from "../regie/regie";
import { takeUitleg } from "../regie/takeuitleg";
import type { Stand } from "../typen/Stand";

export function Takeregel({ stand }: { stand: Stand }) {
  const { melding } = useRegie();
  if (melding) return <p className="tr tr-fout" role="alert">{melding.tekst}</p>;
  const { kop, onder, partijen, klaar } = takeUitleg(stand);
  return (
    <div className={`tr${klaar ? " klaar" : ""}`} role="status" title={`${kop}. ${onder}`}>
      <strong key={kop}>
        {partijen.length > 0 && (
          <span className="tr-kleuren" aria-hidden="true">
            {partijen.map((p) => <i key={p.kort} style={{ background: p.kleur }} />)}
          </span>
        )}
        <span>{kop}</span>
      </strong>
      <small>{onder}</small>
    </div>
  );
}
