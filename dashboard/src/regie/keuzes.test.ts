import { test } from "node:test";
import assert from "node:assert/strict";
import { alsFavoriet, arKeuzes, favorietVan, graphicKeuzes, onderwerpen, partijenBij, zoekKeuzes } from "./keuzes.ts";
import type { Stand } from "../typen/Stand";

const partij = (sleutel: string, kort: string) => ({ sleutel, kort, naam: kort, kleur: "#112233", voorgangers: [] });
const set = (id: string, onderdeel: string, soort: string, zetels: object, extra: object = {}) => ({ id, onderdeel, soort, label: id, zetels, versie: 1, tijd: null, ...extra });

const stand = (extra: object = {}): Stand =>
  ({
    uitzendmodus: "ProvincialeStaten",
    kabinet: ["vvd"],
    presets: [],
    standpunten: [{ letter: "studio-6", wereld: "Studio" }, { letter: "kaart-NL", wereld: "Kaart" }],
    cameraritten: [],
    camera: { standpunt: "studio-6" },
    cijfers: {
      partijen: [partij("vvd", "VVD"), partij("pro", "PRO")],
      sets: [
        set("nh23", "PV27", "uitslag", { vvd: 9, pro: 8 }, { jaar: 2023, historisch: true }),
        set("nh", "PV27", "exitpoll", { vvd: 8, pro: 14 }),
        set("ek23", "EersteKamer", "uitslag", { vvd: 10, pro: 14 }, { jaar: 2023, historisch: true }),
        set("doorrekening", "EersteKamer", "doorrekening", { vvd: 11, pro: 17 }, { doorrekening: { laatste_restzetel: { winnaar: "vvd", verliezer: "pro" } } }),
      ],
    },
    ...extra,
  }) as unknown as Stand;

const namen = (l: { naam: string }[]) => l.map((k) => k.naam);

test("Provinciale Staten heeft veertien onderwerpen, elk met hoe ver de cijfers zijn", () => {
  const o = onderwerpen(stand());
  assert.equal(o.length, 14);
  assert.deepEqual(o.slice(0, 2).map((x) => [x.id, x.stip]), [["Nederland", null], ["EersteKamer", "voorlopig"]]);
  assert.equal(o.find((x) => x.id === "PV27")?.stip, "voorlopig");
  assert.equal(o.find((x) => x.id === "PV26")?.stip, "geen");
  assert.deepEqual(onderwerpen(stand({ uitzendmodus: "TweedeKamer" })).map((x) => x.id), ["TweedeKamer"]);
});

test("een Provincie met cijfers heeft vijf beelden, zonder cijfers alleen haar plek op de kaart", () => {
  assert.deepEqual(namen(graphicKeuzes(stand(), "PV27", "pro")), ["Provincie in staven", "Zetelbalk", "Winst en verlies", "Twee sets naast elkaar", "Partij uitgelicht"]);
  assert.deepEqual(namen(graphicKeuzes(stand(), "PV26", undefined)), ["Provincie op de kaart"]);
});

test("de Eerste Kamer biedt de vier Duidingen, en zonder prognose alleen wat dan al kan", () => {
  const alles = namen(graphicKeuzes(stand(), "EersteKamer", "pro"));
  for (const n of ["De laatste zetel", "Kabinet plus één partij", "Zo zwaar telt elke provincie", "Waar de prognose op steunt", "Kabinetsstand"]) assert.ok(alles.includes(n), n);
  const leeg = stand({ cijfers: { partijen: [], sets: [] } });
  assert.deepEqual(namen(graphicKeuzes(leeg, "EersteKamer")), ["Zo zwaar telt elke provincie", "Waar de prognose op steunt"]);
  assert.deepEqual(arKeuzes(leeg, "EersteKamer"), []);
});

test("elk beeld is één keer te kiezen en vervangt alles wat klaarstaat", () => {
  for (const kant of [graphicKeuzes, arKeuzes]) {
    for (const o of ["Nederland", "EersteKamer", "PV27"] as const) {
      const k = kant(stand(), o, "pro");
      assert.equal(new Set(k.map((x) => x.id)).size, k.length);
      for (const x of k) assert.ok(["KiesGraphic", "ZetProvincieKlaar", "ZetKaartKlaar", "ZetArKlaar"].includes(x.opdracht.soort), x.id);
    }
  }
});

test("een beeld weet of het klaarstaat of live is, ook met andere cijfers erin", () => {
  const s = stand({ klaar: { graphic: { sjabloon: "Zetelbalk", set: "nh", cijfers: { set: {} } } }, ether_ar: { soort: "Provincie", provincie: "PV27" } });
  assert.deepEqual(graphicKeuzes(s, "PV27").filter((k) => k.klaar).map((k) => k.naam), ["Zetelbalk"]);
  assert.deepEqual(arKeuzes(s, "PV27").filter((k) => k.live).map((k) => k.naam), ["Uitslag"]);
});

test("de grootste partij staat vooraan", () => {
  assert.deepEqual(partijenBij(stand(), "PV27").map((p) => p.sleutel), ["pro", "vvd"]);
  assert.deepEqual(partijenBij(stand(), "PV26"), []);
});

test("een favoriet volgt de nieuwste cijfers en is terug te vinden als er een nieuwe set is", () => {
  const s = stand();
  const balk = graphicKeuzes(s, "PV27").find((k) => k.naam === "Zetelbalk")!;
  const o = alsFavoriet(balk, s);
  assert.equal(o.nieuwste_cijfers, true);
  assert.equal(o.naam, "Noord-Holland · Zetelbalk");
  assert.equal(favorietVan(balk, s), undefined);
  const uitslag = set("nh-uitslag", "PV27", "uitslag", { vvd: 7, pro: 15 });
  const later = stand({ presets: [{ nummer: 1, ...o }], cijfers: { ...s.cijfers, sets: [...s.cijfers.sets, uitslag] } });
  const nieuw = graphicKeuzes(later, "PV27").find((k) => k.naam === "Zetelbalk")!;
  assert.equal("graphic" in nieuw.beeld && "set" in nieuw.beeld.graphic && nieuw.beeld.graphic.set, "nh-uitslag");
  assert.equal(favorietVan(nieuw, later)?.nummer, 1);
  assert.equal(favorietVan(graphicKeuzes(later, "EersteKamer").find((k) => k.naam === "Zetelbalk")!, later), undefined);
});

test("een AR-favoriet onthoudt de studiocamera", () => {
  const o = alsFavoriet(arKeuzes(stand(), "EersteKamer")[0], stand());
  assert.deepEqual([o.ar, o.standpunt], [{ soort: "EersteKamerZaal" }, "studio-6"]);
});

test("zoeken vindt een beeld op provincie, soort en partij samen", () => {
  assert.deepEqual(zoekKeuzes("uitzending", stand(), "holland winst").map((k) => k.id), ["PV27:WinstEnVerlies"]);
  const vvd = zoekKeuzes("uitzending", stand(), "vvd noord-holland");
  assert.deepEqual(vvd.map((k) => "graphic" in k.beeld && "partij" in k.beeld.graphic && k.beeld.graphic.partij), ["vvd"]);
  assert.deepEqual(zoekKeuzes("ar", stand(), "  "), []);
});
