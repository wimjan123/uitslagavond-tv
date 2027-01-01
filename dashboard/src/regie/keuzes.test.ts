import { test } from "node:test";
import assert from "node:assert/strict";
import { alsFavoriet, arKeuzes, duidingKeuzes, favorietVan, graphicKeuzes, keuzetabs, onderwerpen, partijenBij, studioZonderAr, zoekKeuzes } from "./keuzes.ts";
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

test("de regie kiest het onderwerp direct en alleen Uitzending heeft Duiding", () => {
  assert.deepEqual(keuzetabs("uitzending", "ProvincialeStaten"), ["Favorieten", "Nederland", "Provincies", "Eerste Kamer", "Duiding", "Camera"]);
  assert.deepEqual(keuzetabs("ar", "ProvincialeStaten"), ["Favorieten", "Nederland", "Provincies", "Eerste Kamer", "Camera"]);
  assert.deepEqual(keuzetabs("uitzending", "TweedeKamer"), ["Favorieten", "Tweede Kamer", "Duiding", "Camera"]);
});

test("een Provincie met cijfers heeft drie beelden, zonder cijfers alleen haar plek op de kaart", () => {
  const keuzes = graphicKeuzes(stand(), "PV27", "pro");
  assert.deepEqual(namen(keuzes), ["Provincie in staven", "Winst en verlies", "Partij uitgelicht"]);
  assert.deepEqual(keuzes[0].opdracht, { soort: "ZetProvincieKlaar", provincie: "PV27" });
  assert.deepEqual(namen(graphicKeuzes(stand(), "PV26", undefined)), ["Provincie op de kaart"]);
});

test("de Eerste Kamer heeft vier hoofdkeuzes, elke weergave zet de bijbehorende Graphic klaar", () => {
  const keuzes = graphicKeuzes(stand(), "EersteKamer", "pro");
  assert.deepEqual(namen(keuzes), ["Zetelverdeling", "Winst en verlies", "Partij uitgelicht", "Meerderheid"]);
  const alle = keuzes.flatMap((k) => [k, ...k.varianten ?? []]);
  assert.deepEqual(alle.map((k) => k.opdracht.soort === "KiesGraphic" && k.opdracht.graphic.sjabloon),
    ["Zetelverdeling", "Zetelbalk", "UitslagPerPartij", "WinstEnVerlies", "PartijUitgelicht", "Analyse", "Coalitie", "Kabinetsstand"]);
  assert.deepEqual(keuzes[2].varianten?.[0].opdracht, {
    soort: "KiesGraphic", graphic: { sjabloon: "Analyse", keuze: { beeld: "Vergelijk", set: "doorrekening", tegen: "ek23", partij: "pro" } },
  });
  assert.deepEqual(keuzes[3].varianten?.[0].opdracht, { soort: "KiesGraphic", graphic: { sjabloon: "Kabinetsstand", set: "doorrekening" } });
});

test("de vier Duidingen hebben een eigen plek en volgen de beschikbare cijfers", () => {
  assert.deepEqual(namen(duidingKeuzes(stand())), ["De laatste zetel", "Kabinet plus één partij", "Zo zwaar telt elke provincie", "Waar de prognose op steunt"]);
  const leeg = stand({ cijfers: { partijen: [], sets: [] } });
  assert.deepEqual(namen(duidingKeuzes(leeg)), ["Zo zwaar telt elke provincie", "Waar de prognose op steunt"]);
  assert.deepEqual(graphicKeuzes(leeg, "EersteKamer"), []);
  assert.deepEqual(arKeuzes(leeg, "EersteKamer"), []);
  assert.deepEqual(duidingKeuzes(stand({ uitzendmodus: "TweedeKamer" })), []);
});

test("de Tweede Kamer heeft dezelfde hoofdkeuzes en toont alleen zinvolle vergelijkingen", () => {
  const nu = set("nu", "TweedeKamer", "uitslag", { vvd: 27 });
  const tk = (vergelijk_met: string) => stand({
    uitzendmodus: "TweedeKamer",
    cijfers: {
      partijen: [partij("vvd", "VVD")],
      vergelijk_met,
      sets: [
        set("vorig", "TweedeKamer", "uitslag", { vvd: 25 }, { jaar: 2023, historisch: true }),
        set("zonder-jaar", "TweedeKamer", "uitslag", { vvd: 19 }, { historisch: true }),
        set("poll", "TweedeKamer", "exitpoll", { vvd: 26 }),
        nu,
      ],
    },
  });
  const keuzes = graphicKeuzes(tk("vorig"), "TweedeKamer", "vvd");
  assert.deepEqual(namen(keuzes), ["Zetelverdeling", "Winst en verlies", "Partij uitgelicht", "Meerderheid"]);
  assert.deepEqual(keuzes[2].varianten?.map((k) => k.vorm), ["Vergelijk met 2023", "Vergelijk met poll"]);
  assert.deepEqual(keuzes[3].varianten, []);
  assert.deepEqual(namen(graphicKeuzes(tk("nu"), "TweedeKamer", "vvd")), ["Zetelverdeling", "Partij uitgelicht", "Meerderheid"]);
});

test("een coalitie met andere partijen of een andere teller markeert de kabinetskeuze niet", () => {
  const basis = { sjabloon: "Coalitie", set: "doorrekening", partijen: ["vvd"], zonder_tk_context: true };
  const ander = { ...basis, partijen: ["pro"] };
  const s = stand({
    klaar: { graphic: ander },
    ether: { graphic: { ...basis, zonder_tk_context: false } },
    presets: [{ nummer: 1, nieuwste_cijfers: true, graphic: ander }],
  });
  const meerderheid = graphicKeuzes(s, "EersteKamer").find((k) => k.naam === "Meerderheid")!;
  assert.equal(meerderheid.klaar, false);
  assert.equal(meerderheid.live, false);
  assert.equal(favorietVan(meerderheid, s), undefined);
});

test("AR biedt negen uitslagbeelden. Studio zonder AR blijft apart klaar te zetten", () => {
  const s = stand();
  const alle = (["Nederland", "PV27", "EersteKamer"] as const).flatMap((o) => arKeuzes(s, o, "pro"));
  assert.deepEqual(alle.map((k) => "ar" in k.beeld && k.beeld.ar.soort),
    ["Nederland", "Binnen", "Partijsterkte", "Partijverschil", "Provincie", "ProvincieVerschil", "EersteKamerZaal", "Kabinet", "KabinetMet"]);
  assert.equal(arKeuzes(s, "EersteKamer", "vvd")[2].uitleg, "Deze partij zit al in het kabinet");
  assert.deepEqual(studioZonderAr(s).opdracht, { soort: "ZetArKlaar", ar: { soort: "Leeg" }, standpunt: "studio-6" });
});

test("Voortgang telling kan de kaart of de openstaande provincies tonen", () => {
  const s = stand({ klaar: { graphic: { sjabloon: "Analyse", keuze: { beeld: "Open" } } } });
  const voortgang = graphicKeuzes(s, "Nederland")[1];
  assert.equal(voortgang.naam, "Voortgang telling");
  assert.equal(voortgang.opdracht.soort, "ZetKaartKlaar");
  assert.equal(voortgang.varianten?.[0].klaar, true);
  assert.equal(graphicKeuzes(s, "PV27", "vvd")[2].varianten?.[0].klaar, false);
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
  const s = stand({ klaar: { graphic: { sjabloon: "UitslagPerPartij", set: "nh", cijfers: { set: {} } } }, ether_ar: { soort: "Provincie", provincie: "PV27" } });
  assert.deepEqual(graphicKeuzes(s, "PV27").filter((k) => k.klaar).map((k) => k.naam), ["Provincie in staven"]);
  assert.deepEqual(arKeuzes(s, "PV27").filter((k) => k.live).map((k) => k.naam), ["Uitslag"]);
});

test("de grootste partij staat vooraan", () => {
  assert.deepEqual(partijenBij(stand(), "PV27").map((p) => p.sleutel), ["pro", "vvd"]);
  assert.deepEqual(partijenBij(stand(), "PV26"), []);
});

test("een favoriet volgt de nieuwste cijfers en is terug te vinden als er een nieuwe set is", () => {
  const s = stand();
  const staven = graphicKeuzes(s, "PV27")[0];
  const o = alsFavoriet(staven, s);
  assert.equal(o.nieuwste_cijfers, true);
  assert.equal(o.naam, "Noord-Holland · Provincie in staven");
  assert.equal(favorietVan(staven, s), undefined);
  const uitslag = set("nh-uitslag", "PV27", "uitslag", { vvd: 7, pro: 15 });
  const later = stand({ presets: [{ nummer: 1, ...o }], cijfers: { ...s.cijfers, sets: [...s.cijfers.sets, uitslag] } });
  const nieuw = graphicKeuzes(later, "PV27")[0];
  assert.equal("graphic" in nieuw.beeld && "set" in nieuw.beeld.graphic && nieuw.beeld.graphic.set, "nh-uitslag");
  assert.equal(favorietVan(nieuw, later)?.nummer, 1);
  assert.equal(favorietVan(graphicKeuzes(later, "EersteKamer")[0].varianten![1], later), undefined);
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

test("zoeken toont een onderwerp één keer en vindt ook gericht de vorm en de duiding", () => {
  const zoek = (q: string) => zoekKeuzes("uitzending", stand(), q).map((k) => k.id);
  assert.deepEqual(zoek("zetelverdeling eerste kamer"), ["EersteKamer:Zetelverdeling"]);
  assert.deepEqual(zoek("zetelbalk"), ["EersteKamer:Zetelbalk"]);
  assert.deepEqual(zoek("beide kamers"), ["EersteKamer:Kabinetsstand"]);
  assert.deepEqual(zoek("laatste zetel"), ["EersteKamer:LaatsteZetel"]);
  assert.deepEqual(zoek("twee sets"), []);
  assert.deepEqual(zoek("meerderheidsbalk"), []);
  assert.deepEqual(zoek("noord-holland zetelbalk"), []);
  assert.deepEqual(zoekKeuzes("ar", stand(), "eerste kamer staven"), []);
  assert.deepEqual(namen(zoekKeuzes("ar", stand(), "studio zonder ar")), ["Studio zonder AR"]);
});

test("een favoriet met de vergelijking van één partij staat los van andere partijen en van Nog open", () => {
  const vergelijk = (partij: string) => graphicKeuzes(stand(), "PV27", partij)[2].varianten![0];
  const favoriet = alsFavoriet(vergelijk("pro"), stand());
  assert.match(favoriet.naam!, /PRO/);
  const s = stand({ presets: [{ nummer: 7, ...favoriet }] });
  assert.equal(favorietVan(vergelijk("pro"), s)?.nummer, 7);
  assert.equal(favorietVan(vergelijk("vvd"), s), undefined);
  assert.equal(favorietVan(graphicKeuzes(s, "Nederland")[1].varianten![0], s), undefined);
});

test("Zetellijn volgt de provincie, de partij en de vaste studiocamera", () => {
  const s = stand({ studio: { ledwand: { breedte: 3 } } });
  const opties = (o: "Nederland" | "PV27" | "PV20" | "EersteKamer", partij = "pro") =>
    arKeuzes(s, o, partij).filter((k) => "ar" in k.beeld && k.beeld.ar.soort.startsWith("Zetellijn"));
  assert.deepEqual(namen(opties("Nederland")), ["Koplopers per provincie"]);
  assert.deepEqual(opties("PV27")[0].opdracht, { soort: "ZetArKlaar", ar: { soort: "ZetellijnProvincie", provincie: "PV27" }, standpunt: "studio-6" });
  assert.deepEqual(opties("PV20"), []);
  assert.deepEqual(namen(opties("EersteKamer", "vvd")), ["Eerste Kamer per partij", "Zetellijn kabinet"]);
  assert.deepEqual(opties("EersteKamer")[2].beeld, { ar: { soort: "ZetellijnMet", partij: "pro" } });
  s.cijfers.sets = s.cijfers.sets.filter((set) => set.onderdeel !== "EersteKamer");
  assert.deepEqual(namen(opties("PV27")), ["Statenzetels per partij"]);
  assert.deepEqual(namen(opties("Nederland")), ["Koplopers per provincie"]);
  assert.deepEqual(opties("EersteKamer"), []);
  s.standpunten[0].letter = s.camera.standpunt = "camera-2";
  assert.deepEqual(opties("Nederland"), []);
});
