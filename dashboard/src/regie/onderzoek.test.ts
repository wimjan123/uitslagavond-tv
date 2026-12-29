import { test } from "node:test";
import { equal, throws } from "node:assert/strict";
import { readFileSync } from "node:fs";
import { leesOnderzoek } from "./onderzoek.ts";

const tekst = readFileSync(new URL("../../../docs/voorbeeld-onderzoek.json", import.meta.url), "utf8");

test("het voorbeeld werkt zowel met als zonder kaart", () => {
  const o = leesOnderzoek(tekst);
  equal(o.stromen[0][2], 100);
  equal(o.volledig, false);
  equal(o.posities.d66[0], 12);
  equal(leesOnderzoek(JSON.stringify({ ...o, assen: undefined, posities: undefined })).assen, null);
});

test("ongeldige onderzoeksgegevens gaan niet over de verbinding", () => {
  const o = leesOnderzoek(tekst);
  for (const fout of [
    { datum: "" },
    { stromen: [["a", "b", -1]] },
    { stromen: [["a", "b", 1.3]] },
    { assen: [""] },
    { posities: { d66: [0, 101] } },
  ]) {
    throws(() => leesOnderzoek(JSON.stringify({ ...o, ...fout })));
  }
});
