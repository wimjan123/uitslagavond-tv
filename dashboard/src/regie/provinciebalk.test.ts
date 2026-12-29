import { test } from "node:test";
import { deepEqual, equal } from "node:assert/strict";
import {
  PROVINCIEBALK,
  filterOpOnderdeel,
  onderdelenVoorSjabloon,
  onderdeelVanGraphic,
  onderdeelVanPreset,
  onderdeelPillen,
  provincieKlik,
  provincieStatus,
} from "./provinciebalk.ts";
import { cameraProfielVanGraphic, passendeCameraKeuzes } from "./camerarit.ts";
import { standaardStandpunt, takeStandpunt } from "../graphic.ts";
import { takeWordtFade } from "./kaart.ts";
import type { Cijferset } from "../typen/Cijferset";
import type { Graphic } from "../typen/Graphic";
import type { Preset } from "../typen/Preset";
import type { Stand } from "../typen/Stand";
import type { Standpunt } from "../typen/Standpunt";

// VOORBEELDGEGEVENS
const set = (id: string, onderdeel: Cijferset["onderdeel"], soort: Cijferset["soort"], extra: Partial<Cijferset> = {}) =>
  ({ id, onderdeel, soort, label: id, zetels: { alfa: 1 }, vergrendeld: false, versie: 1, ...extra }) as Cijferset;

const sets = [
  set("ps2023-PV26", "PV26", "uitslag", { jaar: 2023, historisch: true }),
  set("exit-PV26", "PV26", "exitpoll", { tijd: "21:00" }),
  set("prognose-PV26", "PV26", "prognose", { tijd: "22:00" }),
  set("tussen-PV26", "PV26", "tussenstand", { tijd: "23:00" }),
  set("ps2023-PV29", "PV29", "uitslag", { jaar: 2023, historisch: true }),
  set("uitslag-PV20", "PV20", "uitslag"),
  set("ek2027", "EersteKamer", "prognose"),
];

const kaartpunt = (letter: string, provincie?: string) =>
  ({ letter, naam: letter, vast: true, wereld: "Kaart", provincie, stand: {} }) as unknown as Standpunt;

const stand = (extra: Partial<Stand> = {}) =>
  ({
    uitzendmodus: "ProvincialeStaten",
    cijfers: { sets, partijen: [] },
    standpunten: [
      { letter: "A", naam: "Totaal", vast: true, stand: {} },
      kaartpunt("kaart-NL"),
      kaartpunt("kaart-PV26", "PV26"),
      kaartpunt("kaart-PV29", "PV29"),
      { letter: "E1", naam: "Eigen boven Utrecht", vast: false, wereld: "Kaart", stand: {} },
      { letter: "E2", naam: "Eigen in de Zaal", vast: false, stand: {} },
    ],
    cameraritten: [],
    camera: { standpunt: "A", klaar_standpunt: null },
    klaar: null,
    ether: null,
    presets: [],
    ...extra,
  }) as unknown as Stand;

test("de provinciebalk heeft NL en de twaalf Provincies van GR tot en met LI", () => {
  deepEqual(PROVINCIEBALK.map((p) => p.code), ["NL", "GR", "FR", "DR", "OV", "FL", "GE", "UT", "NH", "ZH", "ZE", "NB", "LI"]);
  equal(PROVINCIEBALK[0].onderdeel, null);
  equal(PROVINCIEBALK[7].onderdeel, "PV26");
  equal(PROVINCIEBALK[7].naam, "Utrecht");
});

test("één klik zet de betrouwbaarste set in staven op het Kaart-Standpunt van de Provincie", () => {
  // de prognose gaat voor de latere tussenstand en de exitpoll; de historische uitslag telt niet
  deepEqual(provincieKlik(stand(), "PV26"), {
    graphic: { sjabloon: "UitslagPerPartij", set: "prognose-PV26" },
    standpunt: "kaart-PV26",
  });
  deepEqual(provincieKlik(stand(), "PV20"), {
    graphic: { sjabloon: "UitslagPerPartij", set: "uitslag-PV20" },
    standpunt: "kaart-PV20",
  });
});

test("zonder cijfers van 2027 een neutrale zoom zonder staven; NL is heel Nederland", () => {
  deepEqual(provincieKlik(stand(), "PV29"), { standpunt: "kaart-PV29" });
  deepEqual(provincieKlik(stand(), "PV31"), { standpunt: "kaart-PV31" });
  deepEqual(provincieKlik(stand(), null), { standpunt: "kaart-NL" });
});

test("de statusstip toont de soort van de betrouwbaarste set, en Preview en Live per Provincie", () => {
  equal(provincieStatus(stand(), "PV20").stip, "uitslag");
  equal(provincieStatus(stand(), "PV26").stip, "voorlopig");
  equal(provincieStatus(stand(), "PV26").soort, "Prognose");
  equal(provincieStatus(stand(), "PV29").stip, "geen");
  equal(provincieStatus(stand(), null).stip, null, "NL heeft geen eigen cijfers");

  const s = stand({ camera: { standpunt: "kaart-PV26", klaar_standpunt: "kaart-NL" } as Stand["camera"] });
  equal(provincieStatus(s, "PV26").live, true);
  equal(provincieStatus(s, "PV26").klaar, false);
  equal(provincieStatus(s, null).klaar, true);
  // een klaargezette Graphic op haar eigen Standpunt telt ook
  const k = stand({
    klaar: { graphic: { sjabloon: "Zetelbalk", set: "prognose-PV26", cijfers: { set: sets[2] } }, standpunt: "kaart-PV29" },
  } as unknown as Partial<Stand>);
  equal(provincieStatus(k, "PV29").klaar, true);
});

test("het onderdeel van een Graphic volgt haar set, ook voordat de server hem invult", () => {
  const cijfers = stand().cijfers;
  equal(onderdeelVanGraphic({ sjabloon: "Zetelbalk", set: "prognose-PV26" } as Graphic, cijfers), "PV26");
  equal(onderdeelVanGraphic({ sjabloon: "PartijUitgelicht", set: "ek2027", partij: "a" } as Graphic, cijfers), "EersteKamer");
  equal(onderdeelVanGraphic({ sjabloon: "Titelkaart", kop: "x", regel: "" } as Graphic, cijfers), null);
});

test("een Provincie-Graphic past bij de Kaart: profiel Kaart en standaard haar Kaart-Standpunt", () => {
  const s = stand();
  const g = { sjabloon: "WinstEnVerlies", set: "prognose-PV26" } as Graphic;
  equal(cameraProfielVanGraphic(g, [], undefined, s.cijfers), "Kaart");
  equal(standaardStandpunt(g, s.cijfers), "kaart-PV26");
  const keuzes = passendeCameraKeuzes(s.standpunten, s.cameraritten, "Kaart").map((k) => k.letter);
  deepEqual(keuzes, ["blijf", "kaart-NL", "kaart-PV26", "kaart-PV29", "E1"], "alleen de Kaart, ook bij eigen Standpunten");
  // de Eerste Kamer blijft in de Zaal
  const ek = { sjabloon: "Zetelbalk", set: "ek2027" } as Graphic;
  equal(cameraProfielVanGraphic(ek, [], undefined, s.cijfers), "BovenPaneel");
  equal(standaardStandpunt(ek, s.cijfers), "A");
  // de Zetelverdeling hoort altijd bij de Zaal
  const zv = { sjabloon: "Zetelverdeling", set: "prognose-PV26" } as Graphic;
  equal(cameraProfielVanGraphic(zv, [], undefined, s.cijfers), "HeleZaal");
});

const preset = (nummer: number, extra: Partial<Preset>) => ({ nummer, ...extra }) as unknown as Preset;

test("Presets per onderdeel: de set van hun Graphic, of de Provincie van hun Kaart-Standpunt", () => {
  const s = stand();
  const presets = [
    preset(1, { graphic: { sjabloon: "Zetelbalk", set: "prognose-PV26" } as Graphic }),
    preset(2, { graphic: { sjabloon: "Zetelbalk", set: "ek2027" } as Graphic }),
    preset(3, { zonder_graphic: true, standpunt: "kaart-PV29" }),
    preset(4, { graphic: { sjabloon: "Titelkaart", kop: "Welkom", regel: "" } as Graphic }),
    preset(5, { zonder_graphic: true, standpunt: "kaart-NL" }),
  ];
  deepEqual(presets.map((p) => onderdeelVanPreset(p, s)), ["PV26", "EersteKamer", "PV29", null, null]);
  deepEqual(onderdeelPillen(presets, s).map((p) => p.label), ["Eerste Kamer", "UT", "ZE", "Overig"]);
  deepEqual(filterOpOnderdeel(presets, s, "PV26").map((p) => p.nummer), [1]);
  deepEqual(filterOpOnderdeel(presets, s, "overig").map((p) => p.nummer), [4, 5]);
  deepEqual(filterOpOnderdeel(presets, s, null).map((p) => p.nummer), [1, 2, 3, 4, 5]);
});

test("de Zetelverdeling en de Kabinetsstand kennen alleen de Eerste Kamer: Provincies hebben geen Zaal", () => {
  deepEqual(onderdelenVoorSjabloon("Zetelverdeling"), ["EersteKamer"]);
  deepEqual(onderdelenVoorSjabloon("Kabinetsstand"), ["EersteKamer"]);
  const zetelbalk = onderdelenVoorSjabloon("Zetelbalk");
  equal(zetelbalk.length, 13);
  equal(zetelbalk[0], "EersteKamer");
  equal(zetelbalk[1], "PV20");
});

test("Take gaat naar het Standpunt van wat klaarstaat, ook als alleen een Graphic of Preset klaarstaat", () => {
  const klaar = (graphic: Graphic, eigen: Partial<NonNullable<Stand["klaar"]>> = {}) =>
    ({ klaar: { id: 1, versie: 1, graphic, klaargezet_door: "Regie", gewijzigd_door: "Regie", ...eigen }, sjablonen: [] }) as Partial<Stand>;
  equal(takeStandpunt(stand()), "blijf", "niets klaar: de camera blijft");
  equal(takeStandpunt(stand({ camera: { standpunt: "A", klaar_standpunt: "kaart-NL" } } as Partial<Stand>)), "kaart-NL");
  // een Zetelbalk van Utrecht gaat naar de Kaart van Utrecht: Take wisselt van wereld, dus Fade
  const utrecht = stand(klaar({ sjabloon: "Zetelbalk", set: "prognose-PV26", restzetel_voetnoot: false, kabinetsteller: false } as Graphic));
  equal(takeStandpunt(utrecht), "kaart-PV26");
  equal(takeWordtFade(utrecht, takeStandpunt(utrecht)), true);
  // een eigen keuze van de Graphic gaat voor
  equal(takeStandpunt(stand(klaar({ sjabloon: "Titelkaart", kop: "x", regel: "" }, { standpunt: "E2" }))), "E2");
  // een Titelkaart zonder keuze: het Standpunt van het Sjabloon
  equal(takeStandpunt(stand(klaar({ sjabloon: "Titelkaart", kop: "x", regel: "" }))), "A");
});
