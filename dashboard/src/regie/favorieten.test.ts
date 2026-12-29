import { test } from "node:test";
import assert from "node:assert/strict";
import type { Preset } from "../typen/Preset";
import { bladen, eersteBlad, vakjes } from "./favorieten.ts";

const preset = (nummer: number, ar = false) => ({ nummer, naam: `P${nummer}`, ...(ar ? { ar: { soort: "Nederland" } } : {}) }) as unknown as Preset;
const soorten = (v: ReturnType<typeof vakjes>) => v.map((x) => x.soort[0]).join("");

test("elk nummer houdt zijn eigen vakje, ook met gaten", () => {
  const v = vakjes("uitzending", [preset(1), preset(5), preset(9)], 0);
  assert.equal(soorten(v), "flllflllf");
  assert.deepEqual(v.map((x) => x.nummer), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
});

test("een favoriet van het andere scherm houdt zijn plek bezet", () => {
  const presets = [preset(1), preset(2, true), preset(3)];
  assert.equal(soorten(vakjes("uitzending", presets, 0)), "fefllllll");
  assert.equal(soorten(vakjes("ar", presets, 0)), "efellllll");
});

test("meer dan negen favorieten staan op een volgende bladzijde, op een vaste plek", () => {
  const presets = [preset(1), preset(12)];
  assert.deepEqual(bladen("uitzending", presets), [0, 1]);
  assert.equal(vakjes("uitzending", presets, 1)[2].soort, "favoriet");
  assert.deepEqual(bladen("uitzending", [preset(1)]), [0]);
});

test("AR begint op de bladzijde waar zijn favorieten staan", () => {
  const presets = [preset(1), preset(11, true)];
  assert.equal(eersteBlad("ar", presets), 1);
  assert.equal(eersteBlad("uitzending", presets), 0);
  assert.equal(eersteBlad("ar", []), 0);
});
