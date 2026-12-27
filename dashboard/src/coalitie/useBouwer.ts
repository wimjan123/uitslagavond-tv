// De Coalitiebouwer aan een scherm: houdt de eigen keuze bij en stuurt elke wijziging naar de server.
// De regels staan in coalitie.ts.
import { useEffect, useState } from "react";
import type { GenummerdeStand } from "../typen/GenummerdeStand";
import { useRegie } from "../regie/regie";
import { beantwoord, bouwer, nieuweKeuze, tik, volg, wis } from "./coalitie";
import type { Bouwer, Wijziging } from "./coalitie";

export interface Bediening {
  /** Wat het scherm toont met de cijfers van deze set, of `null` zolang er geen Stand is. */
  toon(set: string | undefined): Bouwer | null;
  tik(partij: string): void;
  wis(): void;
}

/** `zelf`: of dit scherm zonder coalitie in beeld een eigen keuze opbouwt (zie `Eigenkeuze`). */
export function useBouwer(bij: string, zelf: boolean): Bediening {
  const regie = useRegie();
  const nu = regie.stand;
  const [keuze, zetKeuze] = useState(() => nieuweKeuze(zelf));

  useEffect(() => {
    if (nu) zetKeuze((k) => volg(k, nu));
  }, [nu, keuze]);

  function wijzig(maak: (nu: GenummerdeStand) => Wijziging) {
    if (!nu) return;
    const w = maak(nu);
    zetKeuze(w.keuze);
    if (w.opdracht) void regie.stuur(w.opdracht, bij).then((a) => zetKeuze((k) => beantwoord(k, w.keuze, a)));
  }

  return {
    toon: (set) => nu && bouwer(nu, set, keuze),
    tik: (partij) => wijzig((n) => tik(n, keuze, partij)),
    wis: () => wijzig((n) => wis(n, keuze)),
  };
}
