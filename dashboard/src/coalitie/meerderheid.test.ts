import test from "node:test";
import assert from "node:assert/strict";
import { kamerTegels, eersteKamerSets, meerderheidskeuze, totalen } from "./meerderheid.ts";
import type { Cijferset } from "../typen/Cijferset";
import type { Partij } from "../typen/Partij";

const set = (id: string, onderdeel: Cijferset["onderdeel"], zetels: Cijferset["zetels"]): Cijferset => ({
  id, onderdeel, label: id, zetels, tijd: null, bron: null, stemmen: null, vergrendeld: true, versie: 1,
  soort: id === "doorrekening" ? "doorrekening" : "uitslag",
});
const partij = (sleutel: string): Partij => ({
  sleutel, kort: sleutel, naam: sleutel, kleur: "#f0b44c", kleur_tijdelijk: false, logo: null,
  fractie_zonder_lijst: false, voorgangers: [],
});
const ek = set("doorrekening", "EersteKamer", { "gl-pvda": 15, opnl: 1, vvd: 58 });
const tk = set("huidige-kamer", "TweedeKamer", { pro: 25, vvd: 50, afgesplitst: 1 });

test("de Meerderheidsbouwer biedt uitsluitend Eerste Kamer-sets aan, inclusief Doorrekening", () => {
  assert.deepEqual(eersteKamerSets({ sets: [tk, ek, set("Gelderland", "PV25", {})] }), [ek]);
});

test("één tegel telt de landelijke naam in beide Kamers en laat de onbesliste zetel buiten de telling", () => {
  const tegels = kamerTegels({
    partijen: ["gl-pvda", "pro", "vvd", "opnl", "afgesplitst"].map(partij),
    ek: ek.zetels, tk: tk.zetels, koppelingen: { "gl-pvda": "pro" },
  });
  assert.equal(tegels.length, 4);
  assert.deepEqual(tegels.filter((t) => t.partij.sleutel === "pro").map((t) => [t.ek, t.tk]), [[15, 25]]);
  assert.deepEqual(totalen(tegels, ["pro", "vvd", "opnl", "afgesplitst"]), { ek: 74, tk: 76 });
});

test("een bewust lege selectie blijft leeg en Herstel Kabinet volgt de Kabinetslijst", () => {
  const basis = { kabinet: ["gl-pvda", "pro"], coalitiecontext: { koppelingen: { "gl-pvda": "pro" } } };
  assert.deepEqual(meerderheidskeuze(basis), ["pro"]);
  assert.deepEqual(meerderheidskeuze({ ...basis, coalitie_keuze: [] }), []);
});
