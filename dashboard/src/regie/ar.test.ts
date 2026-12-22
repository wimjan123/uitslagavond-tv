import { test } from "node:test";
import assert from "node:assert/strict";
import type { Stand } from "../typen/Stand";
import { arNaam, gelijkAr, liveAr, studiocamera } from "./ar.ts";

const stand = (standpunt: string, extra: object = {}, klaar?: string): Stand =>
  ({
    standpunten: [
      { letter: "A", naam: "Totaal" },
      { letter: "studio-3", naam: "Totaal rechts", wereld: "Studio" },
      { letter: "studio-6", naam: "Tafel", wereld: "Studio" },
    ],
    cameraritten: [],
    camera: { standpunt, klaar_standpunt: klaar },
    ...extra,
  }) as unknown as Stand;

test("een AR-beeld heet naar wat erop staat", () => {
  assert.equal(arNaam({ soort: "Nederland" }), "AR: Nederland");
  assert.equal(arNaam({ soort: "Provincie", provincie: "PV27" }), "AR: Noord-Holland");
});

test("alleen in de studio is er AR live, ook als het paneel weg is", () => {
  assert.equal(liveAr(stand("A", { ether_ar: { soort: "Nederland" } })), undefined);
  assert.deepEqual(liveAr(stand("studio-6")), { soort: "Leeg" });
  assert.ok(gelijkAr(liveAr(stand("studio-6", { ether_ar: { soort: "Provincie", provincie: "PV27" } })), { soort: "Provincie", provincie: "PV27" }));
  assert.ok(!gelijkAr({ soort: "Provincie", provincie: "PV26" }, { soort: "Provincie", provincie: "PV27" }));
});

test("de klaargezette studiocamera gaat voor die van Live", () => {
  assert.equal(studiocamera(stand("studio-6")), "studio-6");
  assert.equal(studiocamera(stand("studio-6", {}, "studio-3")), "studio-3");
  assert.equal(studiocamera(stand("A")), undefined);
});
