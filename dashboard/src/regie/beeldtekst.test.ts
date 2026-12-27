import { test } from "node:test";
import assert from "node:assert/strict";
import type { Graphic } from "../typen/Graphic";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import { liveTekst, volgendeTekst } from "./beeldtekst.ts";

const titelkaart: Graphic = { sjabloon: "Titelkaart", kop: "Welkom", regel: "" };
const binnen: Kaartbeeld = { modus: "Binnen", legenda: true, labels: true };
const grootste: Kaartbeeld = { modus: "GrootstePartij", legenda: true, labels: true };
const kaartpreset = (nummer: number, naam: string, kaartbeeld: Kaartbeeld) =>
  ({ nummer, naam, graphic: titelkaart, zonder_graphic: true, standpunt: "kaart-NL", kaartbeeld }) as unknown as Preset;

const stand = (extra: object): Stand =>
  ({
    presets: [kaartpreset(2, "Wie is binnen", binnen), kaartpreset(3, "Grootste partij per provincie", grootste)],
    camera: { standpunt: "A" },
    standpunten: [{ letter: "A", naam: "Totaal" }, { letter: "kaart-NL", naam: "Heel Nederland", wereld: "Kaart" }],
    cameraritten: [],
    sjablonen: [],
    stoelkleuren: [],
    cijfers: { partijen: [], sets: [] },
    ...extra,
  }) as unknown as Stand;

test("zonder iets klaar of live is er geen tekst", () => {
  assert.equal(volgendeTekst(stand({})), null);
  assert.equal(liveTekst(stand({})), null);
});

test("Volgende noemt de juiste van twee Presets op dezelfde plek van de Kaart", () => {
  const s = stand({ camera: { standpunt: "A", klaar_standpunt: "kaart-NL" }, klaar_kaartbeeld: grootste });
  assert.deepEqual(volgendeTekst(s), {
    titel: "Grootste partij per provincie",
    onder: "Kaart: Grootste partij · Camera: Heel Nederland",
  });
});

test("Live noemt de Preset die op de Kaart staat", () => {
  const s = stand({ camera: { standpunt: "kaart-NL" }, ether_kaartbeeld: binnen });
  assert.equal(liveTekst(s)?.titel, "Wie is binnen");
});

test("een Graphic zonder Preset heet naar haar Sjabloon", () => {
  const s = stand({ klaar: { id: 1, versie: 1, graphic: titelkaart, standpunt: "blijf" } });
  assert.deepEqual(volgendeTekst(s), { titel: "Titelkaart", onder: "Welkom" });
});

test("een Graphic over een Provincie heet naar die Provincie", () => {
  const graphic: Graphic = { sjabloon: "Zetelbalk", set: "nh" };
  const cijfers = { partijen: [], sets: [{ id: "nh", onderdeel: "PV27", soort: "prognose", label: "Prognose", zetels: {} }] };
  const standpunten = [{ letter: "A", naam: "Totaal" }, { letter: "kaart-PV27", naam: "Noord-Holland", wereld: "Kaart" }];
  const s = stand({ cijfers, standpunten, klaar: { id: 1, versie: 1, graphic, standpunt: "kaart-PV27" } });
  assert.deepEqual(volgendeTekst(s), { titel: "Noord-Holland", onder: "Zetelbalk · nh" });
});

test("alleen een andere camera heet naar die plek", () => {
  assert.deepEqual(volgendeTekst(stand({ camera: { standpunt: "A", klaar_standpunt: "kaart-NL" } })), {
    titel: "Heel Nederland",
    onder: "Alleen de camera",
  });
});

test("de studio zonder paneel heet op Volgende en Live hetzelfde", () => {
  const standpunten = [{ letter: "A", naam: "Totaal" }, { letter: "studio-6", naam: "Tafel", wereld: "Studio" }];
  const klaar = stand({ standpunten, camera: { standpunt: "A", klaar_standpunt: "studio-6" }, klaar_ar: { soort: "Leeg" } });
  assert.deepEqual(volgendeTekst(klaar), { titel: "Studio zonder AR", onder: "Camera: Tafel" });
  assert.deepEqual(liveTekst(stand({ standpunten, camera: { standpunt: "studio-6" } })), { titel: "Studio zonder AR", onder: "Tafel" });
});

test("Live noemt een los Stoelbeeld ook onder een Graphic", () => {
  const ether = { id: 1, versie: 1, graphic: titelkaart, stijl: {} };
  const ether_stoelbeeld = { bron: { soort: "Partijen", set: "ek", partijen: ["vvd"] }, label: "VVD uitgelicht" };
  assert.deepEqual(liveTekst(stand({ ether, ether_stoelbeeld, stoelkleuren: ["#111"] })), {
    titel: "Titelkaart",
    onder: "Welkom · Stoelen: VVD uitgelicht",
  });
});
