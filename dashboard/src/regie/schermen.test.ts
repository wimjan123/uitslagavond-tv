import { test } from "node:test";
import assert from "node:assert/strict";
import { schermVanPad, toetsWerktIn } from "./schermen.ts";

test("elk scherm heeft een eigen adres", () => {
  assert.equal(schermVanPad("/redactie"), "redactie");
  assert.equal(schermVanPad("/uitzending/"), "uitzending");
  assert.equal(schermVanPad("/"), null);
  assert.equal(schermVanPad("/tablet"), null);
});

test("in Uitzending werken alleen toetsen die er als knop staan", () => {
  assert.equal(toetsWerktIn("uitzending", "Toon"), true);
  assert.equal(toetsWerktIn("uitzending", { soort: "Preset", nummer: 3 }), true);
  assert.equal(toetsWerktIn("uitzending", { soort: "Standpunt", toets: "A", knip: false }), false);
  assert.equal(toetsWerktIn("uitzending", "VrijeCamera"), false);
});

test("in Redactie kan geen toets iets live zetten", () => {
  for (const actie of ["Toon", "UitBeeld", "Bijwerken", "Herstel", "WisselVolledig"] as const) assert.equal(toetsWerktIn("redactie", actie), false);
  assert.equal(toetsWerktIn("uitzending", "WisselVolledig"), true);
  assert.equal(toetsWerktIn("redactie", { soort: "Preset", nummer: 1 }), false);
  assert.equal(toetsWerktIn("voorbereiden", { soort: "Standpunt", toets: "A", knip: true }), true);
});
