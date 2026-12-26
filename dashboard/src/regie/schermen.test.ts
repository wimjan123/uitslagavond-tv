import { test } from "node:test";
import assert from "node:assert/strict";
import type { Preset } from "../typen/Preset";
import type { Studio } from "../typen/Studio";
import { schermVanPad, toetsWerktIn, zichtbareSchermen } from "./schermen.ts";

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

test("AR is er alleen in Provinciale Staten met een studio, en kent dezelfde toetsen als Uitzending", () => {
  const namen = (s: Parameters<typeof zichtbareSchermen>[0]) => zichtbareSchermen(s).map((x) => x.id);
  const studio = {} as Studio;
  assert.deepEqual(namen({ uitzendmodus: "ProvincialeStaten", studio }), ["uitzending", "ar", "redactie", "voorbereiden"]);
  assert.deepEqual(namen({ uitzendmodus: "ProvincialeStaten" }), ["uitzending", "redactie", "voorbereiden"]);
  assert.deepEqual(namen({ uitzendmodus: "TweedeKamer", studio }), ["uitzending", "redactie", "voorbereiden"]);
  assert.equal(toetsWerktIn("ar", "WisselVolledig"), true);
  assert.equal(toetsWerktIn("ar", { soort: "Standpunt", toets: "A", knip: false }), false);
});

test("een cijfertoets werkt alleen voor een favoriet die op dat scherm staat", () => {
  const presets = [{ nummer: 4, graphic: { sjabloon: "Zetelverdeling" } }, { nummer: 5, ar: { soort: "Kabinet" } }] as unknown as Preset[];
  const werkt = (scherm: Parameters<typeof toetsWerktIn>[0]) => [4, 5].map((nummer) => toetsWerktIn(scherm, { soort: "Preset", nummer }, presets));
  assert.deepEqual(werkt("ar"), [false, true]);
  assert.deepEqual(werkt("uitzending"), [true, false]);
  assert.deepEqual(werkt("voorbereiden"), [true, true]);
});
