import test from "node:test";
import assert from "node:assert/strict";
import {
  geldigeTab,
  kaartOpdracht,
  standaardKaartpartij,
  tabletKaartbeeld,
  tabletKaartkeuze,
  tabletMeerderheid,
  tabletTabs,
  zichtbareKaartkeuze,
} from "./tablet.ts";
import type { Cijferset } from "../typen/Cijferset";
import type { Partij } from "../typen/Partij";
import type { Stand } from "../typen/Stand";

// Voorbeeldgegevens, geen echte uitslagen.
const set = (id: string, onderdeel: Cijferset["onderdeel"], zetels: Cijferset["zetels"], soort: Cijferset["soort"] = "uitslag"): Cijferset => ({
  id, onderdeel, label: id, zetels, tijd: null, bron: null, stemmen: null, vergrendeld: true, versie: 1, soort,
});
const partij = (sleutel: string, doet_mee_in?: Partij["doet_mee_in"]): Partij => ({
  sleutel, kort: sleutel.toUpperCase(), naam: sleutel, kleur: "#f0b44c", kleur_tijdelijk: false, logo: null,
  fractie_zonder_lijst: false, voorgangers: [], doet_mee_in,
});

test("in Tweede Kamer blijven exact de twee tabs, in Provinciale Staten komen er drie", () => {
  assert.deepEqual(tabletTabs("TweedeKamer").map((t) => t.naam), ["Presets", "Coalitiebouwer"]);
  assert.deepEqual(tabletTabs(undefined).map((t) => t.id), ["presets", "coalitie"]);
  assert.deepEqual(tabletTabs("ProvincialeStaten").map((t) => t.naam), ["Presets", "Kaart", "Meerderheid"]);
});

test("na een wissel van Uitzendmodus valt een verdwenen tab terug op Presets", () => {
  assert.equal(geldigeTab("kaart", "ProvincialeStaten"), "kaart");
  assert.equal(geldigeTab("kaart", "TweedeKamer"), "presets");
  assert.equal(geldigeTab("coalitie", "ProvincialeStaten"), "presets");
  assert.equal(geldigeTab("coalitie", "TweedeKamer"), "coalitie");
});

test("een tik op de Kaart stuurt één ZetKaartKlaar met Standpunt en Kaartbeeld", () => {
  const kb = tabletKaartbeeld(null, "Binnen", null);
  assert.deepEqual(kb, { modus: "Binnen", legenda: true, labels: true });
  assert.deepEqual(kaartOpdracht("kaart-PV26", kb), { soort: "ZetKaartKlaar", standpunt: "kaart-PV26", kaartbeeld: kb });
});

test("het tablet-Kaartbeeld neemt legenda en labels over, maar geen oud label of overbodige Partij", () => {
  const basis = { modus: "WinstEnVerlies" as const, partij: "gl", vergelijk_jaar: 2019, legenda: false, labels: true, label: "Winst GL" };
  assert.deepEqual(tabletKaartbeeld(basis, "GrootstePartij", "gl"), { modus: "GrootstePartij", legenda: false, labels: true });
  assert.deepEqual(tabletKaartbeeld(basis, "WinstEnVerlies", "bbb"),
    { modus: "WinstEnVerlies", partij: "bbb", vergelijk_jaar: 2019, legenda: false, labels: true });
  assert.deepEqual(tabletKaartbeeld(basis, "Partijsterkte", "bbb"), { modus: "Partijsterkte", partij: "bbb", legenda: false, labels: true });
});

test("Sterkte en Winst kiezen vanzelf de Partij met de meeste provinciale Zetels", () => {
  const cijfers = {
    partijen: [partij("vvd", ["PV26"]), partij("bbb", ["PV21", "PV26"]), partij("tk-only")],
    sets: [
      set("ut", "PV26", { vvd: 8, bbb: 5 }),
      set("fr-peiling", "PV21", { vvd: 40 }, "peiling"),
      set("fr", "PV21", { bbb: 15 }),
      set("tk", "TweedeKamer", { "tk-only": 100 }),
    ],
  };
  // Friesland telt alleen de Uitslag (de hoogste set), niet de peiling.
  assert.equal(standaardKaartpartij(cijfers), "bbb");
  assert.equal(standaardKaartpartij({ partijen: [partij("vvd", ["PV26"])], sets: [] }), "vvd");
  assert.equal(standaardKaartpartij({ partijen: [partij("tk-only")], sets: [] }), null);
});

const kaartstand = (klaar: string | null, live: string, kb?: Stand["klaar_kaartbeeld"]) => ({
  standpunten: [
    { letter: "A", naam: "Totaal", vast: true, stand: {} },
    { letter: "kaart-NL", naam: "Nederland", vast: true, wereld: "Kaart", stand: {} },
    { letter: "kaart-PV26", naam: "Utrecht", vast: true, wereld: "Kaart", provincie: "PV26", stand: {} },
  ],
  cameraritten: [],
  camera: { standpunt: live, klaar_standpunt: klaar, vrij: false },
  klaar_kaartbeeld: kb,
  ether_kaartbeeld: undefined,
}) as unknown as Stand;

test("de Kaart-tab begint bij wat klaarstaat, anders bij Live op de Kaart, anders Heel Nederland", () => {
  const sterkte = { modus: "Partijsterkte" as const, partij: "gl", legenda: true, labels: true };
  assert.deepEqual(tabletKaartkeuze(kaartstand("kaart-PV26", "A", sterkte)), { standpunt: "kaart-PV26", modus: "Partijsterkte", partij: "gl" });
  assert.deepEqual(tabletKaartkeuze(kaartstand(null, "kaart-PV26")), { standpunt: "kaart-PV26", modus: "GrootstePartij", partij: null });
  assert.deepEqual(tabletKaartkeuze(kaartstand("A", "A")), { standpunt: "kaart-NL", modus: "GrootstePartij", partij: null });
});

const ps = (sets: Cijferset[], extra: Partial<Stand> = {}) => ({
  uitzendmodus: "ProvincialeStaten",
  cijfers: { partijen: ["gl-pvda", "pro", "vvd", "bbb"].map((s) => partij(s)), sets },
  kabinet: ["vvd", "bbb"],
  coalitie_keuze: undefined,
  coalitiecontext: {
    koppelingen: { "gl-pvda": "pro" },
    tweede_kamer: { set: set("huidige-kamer", "TweedeKamer", { pro: 25, vvd: 50, bbb: 7 }), partijen: [] },
  },
  klaar: null,
  ether: null,
  ...extra,
}) as unknown as Stand;

test("de Meerderheid koppelt aan de Doorrekening zodra die er is", () => {
  const direct = set("ek-peiling", "EersteKamer", { vvd: 20 }, "peiling");
  const prognose = set("doorrekening", "EersteKamer", { "gl-pvda": 15, vvd: 12, bbb: 30 }, "doorrekening");
  const m = tabletMeerderheid(ps([direct, prognose]));
  assert.equal(m.set?.id, "doorrekening");
  assert.equal(m.bron, "doorrekening");
  assert.deepEqual(m.gekozen, ["vvd", "bbb"], "zonder eigen keuze het Kabinet");
  assert.deepEqual(m.telling, { ek: 42, tk: 57 });
  const pro = m.tegels.find((t) => t.partij.sleutel === "pro");
  assert.deepEqual([pro?.ek, pro?.tk], [15, 25], "GL-PvdA in de EK en PRO in de TK delen één tegel");
});

test("zonder actuele EK-cijfers toont de tablet geen oude of lege uitslag", () => {
  const oud = { ...set("oud", "EersteKamer", { vvd: 20 }, "uitslag"), historisch: true };
  const leeg = set("nieuw", "EersteKamer", {}, "prognose");
  for (const sets of [[oud, leeg], [leeg]]) {
    const m = tabletMeerderheid(ps(sets));
    assert.equal(m.bron, "geen");
    assert.equal(m.telling.ek, 0);
  }
});

test("zonder Doorrekening volgt de Meerderheid de actieve directe Eerste Kamer-set", () => {
  const peiling = set("ek-peiling", "EersteKamer", { vvd: 20, bbb: 10 }, "peiling");
  const exitpoll = set("ek-exit", "EersteKamer", { vvd: 18, bbb: 14 }, "exitpoll");
  assert.equal(tabletMeerderheid(ps([peiling, exitpoll])).set?.id, "ek-exit", "de hoogste directe set");
  assert.equal(tabletMeerderheid(ps([peiling, exitpoll])).bron, "direct");

  // Staat er een Meerderheidsgraphic klaar op een directe set, dan telt die set en haar keuze.
  const klaar = { id: 3, graphic: { sjabloon: "Coalitie", set: "ek-peiling", partijen: ["bbb"], zonder_tk_context: false } };
  const m = tabletMeerderheid(ps([peiling, exitpoll], { klaar } as unknown as Partial<Stand>));
  assert.equal(m.set?.id, "ek-peiling");
  assert.deepEqual(m.gekozen, ["bbb"]);
  assert.deepEqual(m.telling, { ek: 10, tk: 7 });

  assert.equal(tabletMeerderheid(ps([])).bron, "geen");
});

test("een eigen tik geldt tot de Stand van de server hem bevestigt", () => {
  const server = { standpunt: "kaart-PV26", modus: "GrootstePartij" as const, partij: null };
  const eigen = { standpunt: "kaart-NL", modus: "GrootstePartij" as const, partij: null };
  // De Stand loopt nog achter: de tablet toont en gebruikt zijn eigen tik.
  assert.deepEqual(zichtbareKaartkeuze(server, eigen), { keuze: eigen, bevestigd: false });
  // De server heeft hem: de eigen keuze mag weg.
  assert.deepEqual(zichtbareKaartkeuze(eigen, eigen), { keuze: eigen, bevestigd: true });
  // Een onthouden Partij telt niet bij een kleurmodus zonder Partij.
  assert.equal(zichtbareKaartkeuze({ ...eigen, partij: "gl" }, eigen).bevestigd, true);
  assert.equal(zichtbareKaartkeuze({ ...eigen, modus: "Partijsterkte", partij: "gl" }, { ...eigen, modus: "Partijsterkte", partij: "bbb" }).bevestigd, false);
  assert.deepEqual(zichtbareKaartkeuze(server, null), { keuze: server, bevestigd: false });
});
