import { test } from "node:test";
import assert from "node:assert/strict";
import type { Graphic } from "../typen/Graphic";
import type { Kaartbeeld } from "../typen/Kaartbeeld";
import type { Stand } from "../typen/Stand";
import { ietsKlaar, leesLagen } from "./lagen.ts";

const titelkaart: Graphic = { sjabloon: "Titelkaart", kop: "Welkom", regel: "" };
const zetels = (onderdeel: string, label: string) => ({ set: { id: label, versie: 1, onderdeel, label }, partijen: [] });
const zetelverdeling = { sjabloon: "Zetelverdeling", set: "ek", cijfers: zetels("EersteKamer", "Exitpoll") } as unknown as Graphic;
const binnen: Kaartbeeld = { modus: "Binnen", legenda: true, labels: true };
const los = { bron: { soort: "Partijen", set: "ek", partijen: ["vvd"] }, label: "VVD uitgelicht" };
const klaar = (graphic: Graphic, standpunt = "blijf") => ({ id: 2, versie: 2, graphic, standpunt });
const inEther = (graphic: Graphic, id = 1) => ({ id, versie: id, graphic, stijl: {} });

const stand = (camera: object, extra: object = {}): Stand =>
  ({
    camera: { standpunt: "A", vrij: false, ...camera },
    standpunten: [
      { letter: "A", naam: "Totaal" },
      { letter: "G", naam: "Voorzitter" },
      { letter: "kaart-NL", naam: "Heel Nederland", wereld: "Kaart" },
      { letter: "kaart-PV27", naam: "Noord-Holland", wereld: "Kaart" },
      { letter: "studio-3", naam: "Totaal rechts", wereld: "Studio" },
      { letter: "studio-6", naam: "Tafel", wereld: "Studio" },
    ],
    cameraritten: [{ letter: "R1", naam: "Rondje" }],
    sjablonen: [],
    stoelkleuren: [],
    cijfers: { partijen: [{ sleutel: "vvd", kort: "VVD" }], sets: [] },
    klaar: null,
    ether: null,
    stijl: {},
    ...extra,
  }) as unknown as Stand;

test("zonder iets klaar verandert Take niets en is Volgende gelijk aan Live", () => {
  const s = stand({}, { ether: inEther(titelkaart), stoelkleuren: ["#111"], ether_stoelbeeld: los });
  const { volgende, live, verandert } = leesLagen(s);
  assert.equal(ietsKlaar(s), false);
  assert.deepEqual(verandert, []);
  assert.deepEqual(volgende, live);
});

test("de Graphic die al live staat, staat niet klaar en neemt haar camera niet mee", () => {
  const s = stand({ standpunt: "G" }, { ether: inEther(titelkaart, 2), klaar: klaar(titelkaart, "A") });
  assert.equal(ietsKlaar(s), false);
  assert.deepEqual(leesLagen(s).verandert, []);
  assert.equal(leesLagen(s).volgende.camera.letter, "G");
});

test("staat alleen het AR-paneel live, dan gaat dat voor", () => {
  const { live } = leesLagen(stand({ standpunt: "studio-6" }, { ether_ar: { soort: "Nederland" } }));
  assert.equal(live.wereld, "Studio");
  assert.equal(live.voorop, "ar");
  assert.deepEqual(live.ar, { naam: "AR: Nederland", inBeeld: true, vanGraphic: false });
});

test("een klaargezet AR-paneel komt in plaats van de Graphic", () => {
  const s = stand({ klaar_standpunt: "studio-6" }, { ether: inEther(titelkaart), klaar_ar: { soort: "Kabinet" } });
  const { volgende, live, verandert } = leesLagen(s);
  assert.equal(live.voorop, "graphic");
  assert.equal(volgende.voorop, "ar");
  assert.equal(volgende.graphic, null);
  assert.deepEqual(verandert, ["graphic", "ar", "camera"]);
});

test("het AR-paneel verdwijnt als de camera de studio verlaat, en blijft onder een Graphic met dezelfde camera", () => {
  const ar = { ether_ar: { soort: "Nederland" } };
  const weg = leesLagen(stand({ standpunt: "studio-6", klaar_standpunt: "kaart-NL" }, ar));
  assert.equal(weg.volgende.ar, null);
  assert.deepEqual(weg.verandert, ["ar", "camera"]);
  const blijft = leesLagen(stand({ standpunt: "studio-6" }, { ...ar, klaar: klaar(titelkaart) }));
  assert.equal(blijft.volgende.ar?.inBeeld, true);
  assert.deepEqual(blijft.verandert, ["graphic"]);
});

test("Studio zonder AR haalt het paneel weg", () => {
  const s = stand({ standpunt: "studio-6", klaar_standpunt: "studio-6" }, { ether_ar: { soort: "Nederland" }, klaar_ar: { soort: "Leeg" } });
  assert.equal(leesLagen(s).volgende.ar, null);
  assert.deepEqual(leesLagen(s).verandert, ["ar"]);
});

test("een camera die met de Graphic meekomt, telt als wijziging", () => {
  const { volgende, verandert } = leesLagen(stand({}, { klaar: klaar(titelkaart, "G") }));
  assert.deepEqual(verandert, ["graphic", "camera"]);
  assert.equal(volgende.camera.plek, "Voorzitter");
  assert.deepEqual(leesLagen(stand({}, { klaar: klaar(titelkaart, "A") })).verandert, ["graphic"], "de camera staat er al");
  assert.deepEqual(leesLagen(stand({ klaar_standpunt: "blijf" }, { klaar: klaar(titelkaart, "G") })).verandert, ["graphic"], "een los gekozen camera gaat voor");
});

test("een Camerarit begint bij Take opnieuw", () => {
  const { volgende, verandert } = leesLagen(stand({ standpunt: "R1", klaar_standpunt: "R1" }));
  assert.deepEqual(verandert, ["camera"]);
  assert.equal(volgende.camera.isRit, true);
});

test("een los Stoelbeeld blijft staan onder een Graphic die de Stoelen niet kleurt", () => {
  const s = stand({}, { stoelkleuren: ["#111"], ether_stoelbeeld: los, klaar: klaar(titelkaart) });
  const { volgende, verandert } = leesLagen(s);
  assert.deepEqual(volgende.stoelen, { naam: "VVD uitgelicht", inBeeld: true, vanGraphic: false });
  assert.equal(volgende.voorop, "graphic");
  assert.deepEqual(verandert, ["graphic"]);
});

test("een Graphic met zetels kleurt de Stoelen, tenzij er een los Stoelbeeld klaarstaat", () => {
  const live = { stoelkleuren: ["#111"], ether_stoelbeeld: los };
  const zelf = leesLagen(stand({}, { ...live, klaar: klaar(zetelverdeling) }));
  assert.deepEqual(zelf.volgende.stoelen, { naam: "Exitpoll", inBeeld: true, vanGraphic: true });
  assert.deepEqual(zelf.verandert, ["graphic", "stoelen"]);
  const metLos = leesLagen(stand({}, { klaar: klaar(zetelverdeling), klaar_stoelbeeld: los }));
  assert.equal(metLos.volgende.stoelen?.naam, "VVD uitgelicht");
});

test("een live Stoelbeeld zonder naam krijgt niet de naam van de Graphic erboven", () => {
  const s = stand({}, { stoelkleuren: ["#111"], ether_stoelbeeld: { bron: los.bron }, ether: inEther(zetelverdeling) });
  assert.deepEqual(leesLagen(s).live.stoelen, { naam: "Gekleurd", inBeeld: true, vanGraphic: false });
});

test("Stoelen zonder kleur haalt de kleuren weg", () => {
  const s = stand({}, { stoelkleuren: ["#111"], ether_stoelbeeld: los, klaar_stoelbeeld: { bron: { soort: "Uit" } } });
  assert.equal(leesLagen(s).volgende.stoelen, null);
  assert.deepEqual(leesLagen(s).verandert, ["stoelen"]);
});

test("op de Kaart gaat het Kaartbeeld voor en zijn de Stoelen niet te zien, en andersom", () => {
  const s = stand({ standpunt: "kaart-NL", klaar_standpunt: "A" }, { stoelkleuren: ["#111"], ether_stoelbeeld: los, ether_kaartbeeld: binnen });
  const { volgende, live, verandert } = leesLagen(s);
  assert.equal(live.voorop, "kaartbeeld");
  assert.equal(live.stoelen?.inBeeld, false);
  assert.equal(volgende.voorop, "stoelen");
  assert.equal(volgende.kaartbeeld?.inBeeld, false);
  assert.deepEqual(verandert, ["camera"]);
});

test("Partij uitgelicht in een Provincie kleurt de Kaart en niet de Stoelen", () => {
  const graphic = { sjabloon: "PartijUitgelicht", set: "nh", partij: "vvd", cijfers: zetels("PV27", "Prognose") } as unknown as Graphic;
  const { volgende, verandert } = leesLagen(stand({}, { klaar: klaar(graphic, "kaart-PV27") }));
  assert.deepEqual(volgende.kaartbeeld, { naam: "Sterkte VVD", inBeeld: true, vanGraphic: true });
  assert.equal(volgende.graphic?.provincie, "Noord-Holland");
  assert.deepEqual(verandert, ["graphic", "kaartbeeld", "camera"]);
});

test("de Vrije camera blijft in haar wereld, en Take naar hetzelfde Standpunt haalt haar terug", () => {
  const s = stand({ standpunt: "kaart-NL", vrij: true }, { ether_kaartbeeld: binnen });
  assert.equal(leesLagen(s).live.camera.naam, "Vrije camera");
  assert.equal(leesLagen(s).live.voorop, "kaartbeeld");
  assert.deepEqual(leesLagen({ ...s, camera: { ...s.camera, klaar_standpunt: "kaart-NL" } }).verandert, ["camera"]);
});
