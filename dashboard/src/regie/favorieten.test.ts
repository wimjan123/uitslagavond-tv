import { test } from "node:test";
import assert from "node:assert/strict";
import type { Preset } from "../typen/Preset";
import { nummerOp } from "../presets/presets.ts";
import { bladen, vakjes } from "./favorieten.ts";

const preset = (nummer: number) => ({ nummer, naam: `P${nummer}` }) as unknown as Preset;
const gevuld = (v: ReturnType<typeof vakjes>) => v.filter((x) => x.preset).map((x) => x.plek);

test("elk nummer houdt zijn eigen vakje, ook met gaten", () => {
  const v = vakjes([preset(1), preset(5), preset(9)], 0);
  assert.deepEqual(gevuld(v), [1, 5, 9]);
  assert.deepEqual(v.map((x) => x.plek), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
});

test("AR heeft eigen plekken vanaf 1", () => {
  const ar = [1, 2, 10].map((plek) => preset(nummerOp("ar", plek)));
  assert.deepEqual(gevuld(vakjes(ar, 0)), [1, 2]);
  assert.deepEqual(gevuld(vakjes(ar, 1)), [10]);
  assert.deepEqual(bladen(ar), [0, 1]);
});

test("meer dan negen favorieten staan op een volgende bladzijde, op een vaste plek", () => {
  const presets = [preset(1), preset(12)];
  assert.deepEqual(bladen(presets), [0, 1]);
  assert.deepEqual(gevuld(vakjes(presets, 1)), [12]);
  assert.deepEqual(bladen([preset(1)]), [0]);
});
