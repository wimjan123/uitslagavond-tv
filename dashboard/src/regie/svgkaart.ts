// De lichte SVG-kaart van de 12 Provincies (GET /api/kaart). Hij verandert niet zolang de server
// draait: één keer ophalen per sleutel is genoeg.
import { useEffect, useState } from "react";
import type { Svgkaart } from "../typen/Svgkaart";

const opgehaald = new Map<string, Promise<Svgkaart | null>>();
const geladen = new Map<string, Svgkaart>();

export function haalSvgkaart(sleutel: string): Promise<Svgkaart | null> {
  let p = opgehaald.get(sleutel);
  if (!p) {
    p = fetch("/api/kaart", { headers: { Authorization: `Bearer ${sleutel}` } })
      .then((r) => (r.ok ? (r.json() as Promise<Svgkaart>) : null))
      .catch(() => null)
      .then((k) => {
        if (k) geladen.set(sleutel, k);
        else opgehaald.delete(sleutel);
        return k;
      });
    opgehaald.set(sleutel, p);
  }
  return p;
}

export function useSvgkaart(sleutel: string): Svgkaart | null {
  const [kaart, setKaart] = useState<Svgkaart | null>(() => geladen.get(sleutel) ?? null);
  useEffect(() => {
    const nu = geladen.get(sleutel);
    if (nu) {
      setKaart(nu);
      return;
    }
    let weg = false;
    void haalSvgkaart(sleutel).then((k) => {
      if (!weg) setKaart(k);
    });
    return () => {
      weg = true;
    };
  }, [sleutel]);
  return kaart;
}
