import { test } from "node:test";
import assert from "node:assert/strict";
import type { Opdracht } from "../typen/Opdracht";
import type { Stand } from "../typen/Stand";
import type { Antwoord } from "../verbinding";
import type { Regie } from "./regie";
import { herstel, vergeetHerstel } from "./herstel.ts";
import { allesUit, voerUit, zetKeuzeKlaar } from "./take.ts";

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
const even = () => new Promise<void>((klaar) => setImmediate(klaar));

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

test("een geweigerde eerdere keuze wist de volgende niet en Take wacht op de laatste", async () => {
  const { regie, gestuurd } = proef(async (o) =>
    o.soort === "ZetPresetKlaar" && o.nummer === 4
      ? { uitgevoerd: false, reden: "Geen cijfers" }
      : { uitgevoerd: true, volgnummer: 8 });
  const eerste = zetKeuzeKlaar(regie, { soort: "ZetPresetKlaar", nummer: 4 });
  const laatste = zetKeuzeKlaar(regie, { soort: "ZetPresetKlaar", nummer: 5 });
  voerUit(regie, "Toon");
  await Promise.all([eerste, laatste]);
  assert.deepEqual(gestuurd, [
    { soort: "ZetPresetKlaar", nummer: 4 },
    { soort: "ZetPresetKlaar", nummer: 5 },
    { soort: "Toon", versie: 8 },
  ]);
});

for (const soort of ["UitBeeld", "AllesUit"] as const) {
  test(`${soort} biedt na succes alleen de verdwenen Graphic met haar camera terug aan`, async (t) => {
    t.after(vergeetHerstel);
    const { regie, gestuurd } = proef(async () => ({ uitgevoerd: true, volgnummer: 8 }));
    const graphic = { sjabloon: "Titelkaart", kop: "Opening", regel: "" } as const;
    const stand = regie.stand!.stand;
    stand.ether = { graphic, standpunt: "D" } as Stand["ether"];
    if (soort === "AllesUit") await allesUit(regie);
    else voerUit(regie, soort);
    await even();

    stand.ether = null;
    assert.equal(herstel(regie), true);
    assert.deepEqual(gestuurd, [{ soort }, { soort: "TerugInBeeld", graphic, standpunt: "D" }]);
  });
}
