import { test } from "node:test";
import assert from "node:assert/strict";
import type { Opdracht } from "../typen/Opdracht";
import type { Stand } from "../typen/Stand";
import type { Antwoord } from "../verbinding";
import type { Regie } from "./regie";
import { voerUit, zetKeuzeKlaar } from "./take.ts";

/** Een Regie die bijhoudt wat ze stuurt; `antwoord` beslist per Opdracht. */
function proef(antwoord: (o: Opdracht) => Promise<Antwoord>) {
  const gestuurd: Opdracht[] = [];
  const stand = { voorbeeldversie: 3, klaar_kaartbeeld: {}, camera: {} } as unknown as Stand;
  const regie = {
    stand: { volgnummer: 3, stand },
    stuur: (o: Opdracht) => {
      gestuurd.push(o);
      return antwoord(o);
    },
  } as unknown as Regie;
  return { regie, gestuurd };
}
const even = () => new Promise((klaar) => setTimeout(klaar, 0));

test("Take vlak na een keuze wacht erop en toont precies die keuze", async () => {
  let geef: (a: Antwoord) => void = () => {};
  const { regie, gestuurd } = proef((o) =>
    o.soort === "ZetPresetKlaar" ? new Promise((klaar) => (geef = klaar)) : Promise.resolve({ uitgevoerd: true, volgnummer: 9 }));
  voerUit(regie, { soort: "Preset", nummer: 4 });
  voerUit(regie, "Toon");
  await even();
  assert.deepEqual(gestuurd.map((o) => o.soort), ["ZetPresetKlaar"]);
  geef({ uitgevoerd: true, volgnummer: 8 });
  await even();
  assert.deepEqual(gestuurd[1], { soort: "Toon", versie: 8 });
});

test("na een geweigerde keuze gaat de vorige keuze niet live", async () => {
  const { regie, gestuurd } = proef(async (o) =>
    o.soort === "ZetPresetKlaar" ? { uitgevoerd: false, reden: "Nog 1 provincie zonder cijfers" } : { uitgevoerd: true, volgnummer: 9 });
  const keuze = zetKeuzeKlaar(regie, { soort: "ZetPresetKlaar", nummer: 4 });
  voerUit(regie, "Toon");
  await keuze;
  await even();
  assert.deepEqual(gestuurd.map((o) => o.soort), ["ZetPresetKlaar", "WisKlaar"]);
});

test("Take zonder lopende keuze toont de versie die in beeld stond", async () => {
  const { regie, gestuurd } = proef(async () => ({ uitgevoerd: true, volgnummer: 9 }));
  voerUit(regie, "Toon");
  await even();
  assert.deepEqual(gestuurd, [{ soort: "Toon", versie: 3 }]);
});
