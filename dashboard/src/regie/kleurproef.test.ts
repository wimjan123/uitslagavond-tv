import { test } from "node:test";
import { equal, ok } from "node:assert/strict";
import { contrast, proef, verwisselbaar, zichten } from "./kleurproef.ts";
test("Kleurproef houdt grijs neutraal en verandert de invoer niet", () => {
  for (const z of zichten) equal(proef("#808080", z), "#808080");
  equal(proef("#34aa45", "Normaal"), "#34aa45");
  equal(contrast("#000000", "#ffffff"), 21);
  ok(verwisselbaar("#202020", "#232221"));
  ok(!verwisselbaar("#00ff00", "#ff0000"));
  equal(proef("#ff0000", "Grijs"), "#7f7f7f");
});
