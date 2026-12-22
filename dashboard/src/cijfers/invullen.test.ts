import { test } from "node:test";
import assert from "node:assert/strict";
import type { Cijfers } from "../typen/Cijfers";
import { setsVanNu, verdeling, voortgang } from "./invullen.ts";

const set = (extra: object) => ({ id: "s", onderdeel: "PV29", soort: "prognose", label: "Prognose", zetels: {}, vergrendeld: false, versie: 1, ...extra });
const cijfers = (...sets: object[]) => ({ partijen: [], sets }) as unknown as Cijfers;

test("de verdeling zegt wat er nog moet gebeuren", () => {
  assert.deepEqual(verdeling(0, 39), { toon: "leeg", tekst: "Nog niets ingevuld" });
  assert.deepEqual(verdeling(38, 39), { toon: "let-op", tekst: "Nog 1 zetel te verdelen" });
  assert.deepEqual(verdeling(39, 39), { toon: "goed", tekst: "Alle 39 zetels verdeeld" });
  assert.deepEqual(verdeling(41, 39), { toon: "let-op", tekst: "2 zetels te veel" });
});

test("een oude uitslag telt niet als cijfers van vanavond", () => {
  const c = cijfers(set({ id: "oud", soort: "uitslag", historisch: true, zetels: { a: 39 } }));
  assert.deepEqual(setsVanNu(c, "PV29"), []);
  assert.deepEqual(voortgang(c, "PV29"), { toon: "leeg", tekst: "Nog geen cijfers" });
});

test("de lijst noemt de bron als alles klopt en anders wat er mist", () => {
  assert.deepEqual(voortgang(cijfers(set({ zetels: { a: 39 } })), "PV29"), { toon: "goed", tekst: "Prognose" });
  assert.deepEqual(voortgang(cijfers(set({ zetels: { a: 30 } })), "PV29"), { toon: "let-op", tekst: "Nog 9 zetels te verdelen" });
});
