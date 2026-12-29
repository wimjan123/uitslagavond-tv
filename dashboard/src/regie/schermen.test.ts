import { test } from "node:test";
import assert from "node:assert/strict";
import type { Studio } from "../typen/Studio";
import { actieIn, schermVanPad, zichtbareSchermen } from "./schermen.ts";

test("elk scherm heeft een eigen adres", () => {
  assert.equal(schermVanPad("/redactie"), "redactie");
  assert.equal(schermVanPad("/uitzending/"), "uitzending");
  assert.equal(schermVanPad("/"), null);
  assert.equal(schermVanPad("/tablet"), null);
});

test("in Uitzending werken alleen toetsen die er als knop staan", () => {
  assert.ok(actieIn("uitzending", "Toon"));
  assert.ok(actieIn("uitzending", { soort: "Preset", nummer: 3 }));
  assert.equal(actieIn("uitzending", { soort: "Standpunt", toets: "A", knip: false }), null);
  assert.equal(actieIn("uitzending", "VrijeCamera"), null);
});

test("in Redactie kan geen toets iets live zetten", () => {
  for (const actie of ["Toon", "UitBeeld", "Bijwerken", "Herstel", "WisselVolledig"] as const) assert.equal(actieIn("redactie", actie), null);
  assert.ok(actieIn("uitzending", "WisselVolledig"));
  assert.equal(actieIn("redactie", { soort: "Preset", nummer: 1 }), null);
  assert.ok(actieIn("voorbereiden", { soort: "Standpunt", toets: "A", knip: true }));
});

test("AR is er alleen in Provinciale Staten met een studio, en kent dezelfde toetsen als Uitzending", () => {
  const namen = (s: Parameters<typeof zichtbareSchermen>[0]) => zichtbareSchermen(s).map((x) => x.id);
  const studio = {} as Studio;
  assert.deepEqual(namen({ uitzendmodus: "ProvincialeStaten", studio }), ["uitzending", "ar", "redactie", "voorbereiden"]);
  assert.deepEqual(namen({ uitzendmodus: "ProvincialeStaten" }), ["uitzending", "redactie", "voorbereiden"]);
  assert.deepEqual(namen({ uitzendmodus: "TweedeKamer", studio }), ["uitzending", "redactie", "voorbereiden"]);
  assert.ok(actieIn("ar", "WisselVolledig"));
  assert.equal(actieIn("ar", { soort: "Standpunt", toets: "A", knip: false }), null);
});

test("een cijfertoets kiest de favoriet op die plek van het scherm", () => {
  const drie = { soort: "Preset", nummer: 3 } as const;
  assert.deepEqual(actieIn("uitzending", drie), drie);
  assert.deepEqual(actieIn("voorbereiden", drie), drie);
  assert.deepEqual(actieIn("ar", drie), { soort: "Preset", nummer: 1003 });
});
