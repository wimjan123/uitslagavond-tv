import { test } from "node:test";
import assert from "node:assert/strict";
import { ALLE, duur, tik } from "./ronde.ts";

test("aantikken zet een provincie achteraan en haalt haar er weer uit", () => {
  assert.deepEqual(tik(["PV27", "PV20"], "PV25"), ["PV27", "PV20", "PV25"]);
  assert.deepEqual(tik(["PV27", "PV20", "PV25"], "PV20"), ["PV27", "PV25"]);
  assert.equal(ALLE.length, 12);
});

test("de duur van het rondje staat in gewone woorden", () => {
  assert.equal(duur({ volgorde: ["PV20", "PV21"], seconden: 9 }), "18 s");
  assert.equal(duur({ volgorde: [...ALLE], seconden: 9 }), "1 min 48 s");
  assert.equal(duur({ volgorde: [...ALLE], seconden: 10 }), "2 min");
});
