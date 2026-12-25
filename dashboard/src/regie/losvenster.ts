// De beelden van Volgende en Live in een eigen venster (/monitors), voor een tweede scherm.
import { useSyncExternalStore } from "react";

let venster: Window | null = null;
let klok: number | undefined;
const luisteraars = new Set<() => void>();

const open = () => !!venster && !venster.closed;
const meld = () => luisteraars.forEach((l) => l());

export function openBeelden(): void {
  venster = window.open("/monitors", "uitslagavond-monitors", "width=1360,height=460,menubar=no,toolbar=no,location=no");
  meld();
  // een ander venster meldt niet zelf dat het dicht is
  window.clearInterval(klok);
  klok = window.setInterval(() => {
    if (open()) return;
    window.clearInterval(klok);
    meld();
  }, 500);
}

export function sluitBeelden(): void {
  venster?.close();
  meld();
}

/** Of de beelden nu in een eigen venster staan. Na een herstart van de pagina niet meer: dan staan ze
 * gewoon weer op het scherm. */
export function useBeeldenLos(): boolean {
  return useSyncExternalStore((l) => {
    luisteraars.add(l);
    return () => luisteraars.delete(l);
  }, open);
}
