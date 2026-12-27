// Sjablonen in de vormgevingstab: `npm test` (node --test). De Sjablonen hier zijn voorbeeldgegevens.
import { test } from "node:test";
import assert from "node:assert/strict";
import { benodigd, fout, gewijzigdSjabloon, lijst, nieuwBlok, nieuwSjabloon, standaardVan } from "./sjablonen.ts";
import type { BewerktSjabloon } from "../typen/BewerktSjabloon";
import { VINGERAFDRUKKEN } from "../typen/standaardSjablonen.ts";

const titelkaart = () => structuredClone(standaardVan("titelkaart")!);

test("een aangepast vast Sjabloon met een oudere basis meldt een nieuwe standaard", () => {
  const aangepast = titelkaart();
  aangepast.snelheid = 120;
  const oud: BewerktSjabloon = { sjabloon: aangepast, standaard: "0123456789abcdef" };
  const nu: BewerktSjabloon = { sjabloon: aangepast, standaard: VINGERAFDRUKKEN["titelkaart"] };
  const rijOud = lijst([oud]).find((r) => r.sjabloon.id === "titelkaart")!;
  assert.equal(rijOud.soort, "aangepast");
  assert.equal(rijOud.nieuweStandaard, true);
  assert.equal(rijOud.sjabloon.snelheid, 120);
  assert.equal(lijst([nu]).find((r) => r.sjabloon.id === "titelkaart")!.nieuweStandaard, false);
});

test("de lijst heeft eerst alle vaste Sjablonen, dan de eigen", () => {
  const eigen = nieuwSjabloon([]);
  const rijen = lijst([{ sjabloon: eigen }]);
  assert.equal(rijen[0].sjabloon.id, "titelkaart");
  assert.equal(rijen[0].soort, "vast");
  assert.equal(rijen.at(-1)!.sjabloon.id, eigen.id);
  assert.equal(rijen.at(-1)!.soort, "eigen");
});

test("een nieuw eigen Sjabloon krijgt een vrij id dat de server accepteert", () => {
  const eerste = nieuwSjabloon([]);
  const tweede = nieuwSjabloon([eerste.id]);
  assert.match(eerste.id, /^eigen-[a-z0-9-]+$/);
  assert.notEqual(eerste.id, tweede.id);
  assert.equal(fout(eerste), null);
});

test("een Sjabloon zonder naam, met een vreemde snelheid of een leeg invulveld kan niet", () => {
  const s = nieuwSjabloon([]);
  assert.match(fout({ ...s, naam: "  " }) ?? "", /naam/);
  assert.match(fout({ ...s, snelheid: 5 }) ?? "", /snelheid/);
  const blok = nieuwBlok("Tekst");
  if (blok.soort.blok === "Tekst") blok.soort.bron = { Veld: "" };
  assert.match(fout({ ...s, blokken: [blok] }) ?? "", /invulveld/);
});

test("een vers geladen Sjabloon met null in plaats van een leeg veld telt niet als gewijzigd", () => {
  const a = titelkaart();
  const b = JSON.parse(JSON.stringify(a)) as typeof a;
  for (const blok of b.blokken) if (blok.soort.blok === "Vlak" && blok.soort.rand == null) delete blok.soort.rand;
  assert.equal(gewijzigdSjabloon(a, b), false);
  b.blokken[0].plek.x += 10;
  assert.equal(gewijzigdSjabloon(a, b), true);
});

test("een eigen Sjabloon vraagt de invulvelden van zijn Blokken, en een set of Partij als een Blok die nodig heeft", () => {
  const s = nieuwSjabloon([]);
  const kop = nieuwBlok("Tekst");
  if (kop.soort.blok === "Tekst") kop.soort.bron = { Veld: "kop" };
  const getal = nieuwBlok("Getal");
  if (getal.soort.blok === "Getal") getal.soort.bron = { Veld: "opkomst" };
  assert.deepEqual(benodigd({ ...s, blokken: [kop, getal, structuredClone(kop)] }), { velden: ["kop", "opkomst"], set: false, partij: false });
  const zetels = nieuwBlok("Getal");
  if (zetels.soort.blok === "Getal") zetels.soort.bron = "Zetels";
  assert.deepEqual(benodigd({ ...s, blokken: [zetels] }), { velden: [], set: true, partij: true });
  assert.deepEqual(benodigd({ ...s, blokken: [nieuwBlok("Zetelbalk")] }), { velden: [], set: true, partij: false });
});

test("de Kabinetsteller is een los Blok: toe te voegen, klein rechtsboven, en hij vraagt een set", () => {
  const blok = nieuwBlok("Kabinetsteller");
  assert.equal(blok.soort.blok, "Kabinetsteller");
  if (blok.soort.blok !== "Kabinetsteller") return;
  assert.equal(blok.soort.formaat, "Klein");
  assert.ok(blok.plek.x + blok.plek.breedte <= 1824 && blok.plek.y >= 54, "binnen title safe");
  const s = nieuwSjabloon([]);
  s.blokken.push(blok);
  assert.equal(benodigd(s).set, true);
  assert.equal(fout(s), null);
});

test("de Kabinetsstand staat alleen in Uitzendmodus Provinciale Staten in de lijst, met de kleine teller op Zetelbalk en Zetelverdeling", () => {
  assert.ok(!lijst([], "TweedeKamer").some((r) => r.sjabloon.id === "kabinetsstand"));
  const ps = lijst([], "ProvincialeStaten").find((r) => r.sjabloon.id === "kabinetsstand");
  assert.ok(ps);
  assert.ok(ps.sjabloon.blokken.some((b) => b.soort.blok === "Kabinetsteller" && b.soort.formaat === "Groot"));
  for (const id of ["zetelbalk", "zetelverdeling"]) {
    assert.ok(standaardVan(id)!.blokken.some((b) => b.soort.blok === "Kabinetsteller" && b.soort.formaat === "Klein"), id);
  }
});
