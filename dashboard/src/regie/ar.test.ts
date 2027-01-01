import { test } from "node:test";
import assert from "node:assert/strict";
import type { Stand } from "../typen/Stand";
import type { RendererOpMachine } from "../typen/RendererOpMachine";
import { arNaam, feedVan, gelijkAr, kanVolledig, liveAr, studiocamera, trackingLive } from "./ar.ts";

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

test("alleen een camera met bewegend beeld heeft tracking", () => {
  assert.equal(feedVan("camera-2"), 2);
  assert.equal(feedVan("studio-6"), null);
  assert.equal(trackingLive(stand("studio-6"), []), null);
  assert.equal(trackingLive(stand("camera-1"), [])?.soort, "let-op");
});

test("de tracking van de Live-renderer telt, niet die van een andere camera", () => {
  const r = (rol: string, camera: number, stand: string) =>
    ({ rol, machine: "pc", versie: "1", tracking: { camera, stand, punten: 120 } }) as unknown as RendererOpMachine;
  assert.deepEqual(trackingLive(stand("camera-1"), [r("Voorbeeld", 1, "Vast"), r("Ether", 1, "Kwijt")]), {
    tekst: "Camera kwijt, het paneel is weg",
    soort: "fout",
  });
  assert.equal(trackingLive(stand("camera-1"), [r("Ether", 2, "Vast"), r("Voorbeeld", 1, "Vast")])?.tekst, "Tracking vast, 120 punten");
});

test("volledig beeld wisselt alleen tussen de studio en de Kaart", () => {
  const met = (letter: string) => ({ ...stand(letter, { studio: {} }), standpunten: [...stand(letter).standpunten, { letter: "kaart-NL", wereld: "Kaart" }] }) as unknown as Stand;
  assert.equal(kanVolledig(met("studio-6")), true);
  assert.equal(kanVolledig(met("kaart-NL")), false);
  assert.equal(kanVolledig({ ...met("studio-6"), ether_ar: { soort: "Partijsterkte", partij: "vvd" } }), true);
  assert.equal(kanVolledig({ ...met("studio-6"), ether_ar: { soort: "EersteKamerZaal" } }), null, "zonder land kan het niet");
  assert.equal(kanVolledig({ ...met("studio-6"), ether_ar: { soort: "ZetellijnProvincie", provincie: "PV20" } }), null);
  assert.equal(kanVolledig(met("A")), null);
  assert.equal(kanVolledig({ ...met("kaart-NL"), studio: undefined }), null);
});

test("M ontvouwt de hele Zetellijn en brengt haar terug naar het podium", () => {
  const vast = stand("studio-3", { studio: { ledwand: {} } });
  for (const ether_ar of [
    { soort: "Zetellijn" },
    { soort: "ZetellijnProvincie", provincie: "PV20" },
    { soort: "ZetellijnEersteKamer" },
    { soort: "ZetellijnKabinet" },
    { soort: "ZetellijnMet", partij: "pro" },
  ] as const) {
    assert.equal(kanVolledig({ ...vast, ether_ar }), true);
    assert.equal(kanVolledig({ ...vast, ether_ar, zetellijn_volledig: true }), false);
  }
  const feed = { ...vast, camera: { ...vast.camera, standpunt: "camera-1" } };
  assert.equal(kanVolledig({ ...feed, ether_ar: { soort: "Zetellijn" } }), null);
});
