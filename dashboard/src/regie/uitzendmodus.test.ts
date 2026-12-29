import { test } from "node:test";
import { deepEqual, equal } from "node:assert/strict";
import { etherIsLeeg, zichtbareWerkruimtes } from "./uitzendmodus.ts";
import { lijst } from "../vormgeving/sjablonen.ts";

test("Provinciale Staten toont zes werkruimtes, Tweede Kamer behoudt Stemmingen", () => {
  deepEqual(zichtbareWerkruimtes("ProvincialeStaten").map((w) => w.naam),
    ["Presets", "Zaal & Kaart", "Meerderheid", "Cijfers", "Duiding", "Vormgeving"]);
  deepEqual(zichtbareWerkruimtes("TweedeKamer").map((w) => w.naam),
    ["Presets", "Zaal & Camera", "Stemmingen", "Coalitie", "Cijfers", "Duiding", "Vormgeving"]);
});

test("een los Stoelbeeld in de Ether blokkeert de moduskeuze", () => {
  equal(etherIsLeeg({ ether: null, stoelkleuren: [] }), true);
  equal(etherIsLeeg({ ether: null, stoelkleuren: ["#050505"] }), false);
  equal(etherIsLeeg({ ether: null, stoelkleuren: [], ether_stoelbeeld: { bron: { soort: "Los", kleuren: [] } } }), false);
  equal(etherIsLeeg({ ether: null, stoelkleuren: [], ether_ar: { soort: "Kabinet" } }), false);
});

test("Vormgeving verbergt in PS alleen de drie Stemmingssjablonen", () => {
  const tk = lijst([], "TweedeKamer").map((r) => r.sjabloon.id);
  const ps = lijst([], "ProvincialeStaten").map((r) => r.sjabloon.id);
  deepEqual(new Set(tk.filter((id) => !ps.includes(id))),
    new Set(["uitslag-stemming", "hoofdelijke-stemming", "fracties-voor-en-tegen"]));
  equal(ps.includes("persoonskaart"), true);
});
