// De Kabinetsteller in de Regie: `npm test` (node --test). Voorbeeldgegevens.
import test from "node:test";
import assert from "node:assert/strict";
import { kabinetstelling, kanKabinetsteller } from "./kabinetsteller.ts";
import type { Cijferset } from "../typen/Cijferset";
import type { Stand } from "../typen/Stand";

const set = (id: string, onderdeel: Cijferset["onderdeel"], zetels: Cijferset["zetels"]): Cijferset => ({
  id, onderdeel, label: id, zetels, tijd: null, bron: null, stemmen: null, vergrendeld: false, versie: 1,
  soort: id === "doorrekening" ? "doorrekening" : "prognose",
});

type Deel = Pick<Stand, "uitzendmodus" | "kabinet" | "coalitiecontext" | "cijfers">;
const stand = (over: Partial<Deel> = {}): Deel => ({
  uitzendmodus: "ProvincialeStaten",
  kabinet: ["pro", "vvd"],
  cijfers: { sets: [set("ek", "EersteKamer", { "gl-pvda": 15, vvd: 12, bbb: 13 }), set("tk", "TweedeKamer", { vvd: 30 })] } as Deel["cijfers"],
  coalitiecontext: {
    koppelingen: { "gl-pvda": "pro" },
    tweede_kamer: { set: set("huidige-kamer", "TweedeKamer", { pro: 32, vvd: 30, bbb: 4 }), partijen: [] },
  },
  ...over,
});

test("de Regie ziet vooraf wat de Kabinetsteller telt, via de Voorganger in beide Kamers", () => {
  assert.deepEqual(kabinetstelling(stand(), "ek"), [
    { naam: "Eerste Kamer", zetels: 27, drempel: 38 },
    { naam: "Tweede Kamer", zetels: 62, drempel: 76 },
  ]);
  // zonder Tweede Kamer uit Open Data alleen de Eerste Kamer
  assert.deepEqual(kabinetstelling(stand({ coalitiecontext: { koppelingen: { "gl-pvda": "pro" } } }), "ek"), [
    { naam: "Eerste Kamer", zetels: 27, drempel: 38 },
  ]);
});

test("de schakelaar staat er alleen bij een Eerste Kamer-set in Provinciale Staten", () => {
  assert.equal(kanKabinetsteller(stand(), "ek"), true);
  assert.equal(kanKabinetsteller(stand(), "tk"), false);
  assert.equal(kanKabinetsteller(stand(), "doorrekening"), true);
  assert.equal(kanKabinetsteller(stand({ uitzendmodus: "TweedeKamer" }), "ek"), false);
});

test("zonder Kabinet telt de teller niets", () => {
  assert.equal(kabinetstelling(stand({ kabinet: undefined }), "ek"), null);
  assert.equal(kabinetstelling(stand({ kabinet: [] }), "ek"), null);
});
