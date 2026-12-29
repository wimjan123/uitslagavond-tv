// Het Inspectorconcept: laden, wijzigen en verzenden, voor elke soort Graphic. VOORBEELDGEGEVENS.
import { test } from "node:test";
import assert from "node:assert/strict";
import { beginConcept, bekijk, bewaren, klaarzetten, laadPreset, laadProvincie, nieuwConcept, volgPresets, wijzig } from "./inspectorconcept.ts";
import type { Inspectorconcept, Inspectorstand, Sjabloonkeuze, Wijziging } from "./inspectorconcept.ts";
import { presetInhoud } from "./presets.ts";
import type { Cijferset } from "../typen/Cijferset";
import type { Graphic } from "../typen/Graphic";
import type { Partij } from "../typen/Partij";
import type { Preset } from "../typen/Preset";
import type { Sjabloon } from "../typen/Sjabloon";
import type { Stemmingsuitslag } from "../typen/Stemmingsuitslag";
import type { Zetelstand } from "../typen/Zetelstand";

const set = (id: string, extra: Partial<Cijferset> = {}): Cijferset =>
  ({ id, soort: "prognose", label: `Set ${id}`, tijd: null, bron: null, zetels: { vvd: 30, d66: 20 }, stemmen: null, vergrendeld: false, versie: 1, ...extra });
const partij = (sleutel: string): Partij =>
  ({ sleutel, naam: `Partij ${sleutel}`, kort: sleutel.toUpperCase(), kleur: "#123456", kleur_tijdelijk: false, logo: null, voorgangers: [], fractie_zonder_lijst: false }) as Partij;
const punt = (letter: string, extra: object = {}) => ({ letter, naam: `Standpunt ${letter}`, vast: true, stand: {}, ...extra });

const basis = {
  uitzendmodus: "TweedeKamer",
  cijfers: {
    partijen: [partij("vvd"), partij("d66")],
    sets: [
      set("exit"), set("uitslag"), set("tk2023"),
      set("ek", { onderdeel: "EersteKamer" }), set("ek2023", { onderdeel: "EersteKamer", soort: "uitslag", jaar: 2023, historisch: true }),
      set("pv26", { onderdeel: "PV26" }),
    ],
  },
  standpunten: [
    ...["A", "S", "D", "F", "G", "H"].map((l) => punt(l)),
    punt("kaart-NL", { wereld: "Kaart" }),
    punt("kaart-PV26", { wereld: "Kaart", provincie: "PV26" }),
    punt("E1", { vast: false }),
  ],
  cameraritten: [],
  sjablonen: [],
  personen: [{ id: "p1", naam: "Eva Eigen", foto: false, regel: "" }, { id: "p2", naam: "Ed Eigen", foto: false, regel: "" }],
  persoonskaart_extra: { leeftijd: false, woonplaats: false, geboorteplaats: false, in_de_kamer_sinds: false },
  kamer: {
    kamerleden: [
      { id: "k1", roepnaam: "Kim", initialen: "K.", achternaam: "Een" },
      { id: "k2", roepnaam: "Kai", initialen: "K.", tussenvoegsel: "van", achternaam: "Twee" },
    ],
  },
  stoelenplan: { stoelen: [{ kamerlid: "k2", vak: 2, rij: 3, nummer: 1 }] },
  kabinet: ["vvd"],
};
const stand = (extra: object = {}) => ({ ...basis, ...extra }) as unknown as Inspectorstand;
const tk = stand();
const ps = stand({ uitzendmodus: "ProvincialeStaten" });

const zetelstand = (id: string): Zetelstand => ({ set: basis.cijfers.sets.find((s) => s.id === id)!, partijen: basis.cijfers.partijen });
const uitslag: Stemmingsuitslag = {
  stemming: "m1", titel: "Motie", nummer: "12", indieners: null, voor: 80, tegen: 70, besluit: "Aangenomen", algemene_stemmen: false,
  fracties: [], afwijkend: [], indeling: "Stoelenplan", voorlopig: false, stoelen: ["Voor", null], kamerleden: [],
};

/** Elke soort Graphic, zoals de server haar bewaart. Een nieuwe soort in `Graphic` breekt hier de typecheck. */
const GRAPHICS: { [S in Graphic["sjabloon"]]: Extract<Graphic, { sjabloon: S }> } = {
  Analyse: { sjabloon: "Analyse", keuze: { beeld: "Open" } },
  Titelkaart: { sjabloon: "Titelkaart", kop: "Welkom", regel: "Den Haag" },
  Zetelverdeling: { sjabloon: "Zetelverdeling", set: "uitslag", namen: false, zetels: false, indeling: "Stoelenplan", cijfers: zetelstand("uitslag") },
  Zetelbalk: { sjabloon: "Zetelbalk", set: "uitslag", grootste: 5, cijfers: zetelstand("uitslag") },
  TweeSets: { sjabloon: "TweeSets", set: "tk2023", tweede: "uitslag", grootste: 6, cijfers: zetelstand("uitslag") },
  UitslagPerPartij: { sjabloon: "UitslagPerPartij", set: "uitslag", grootste: 4, cijfers: zetelstand("uitslag") },
  WinstEnVerlies: { sjabloon: "WinstEnVerlies", set: "uitslag", vergelijk_met: "tk2023", cijfers: zetelstand("uitslag") },
  PartijUitgelicht: { sjabloon: "PartijUitgelicht", set: "uitslag", partij: "d66", zonder_verloopgrafiek: true, cijfers: zetelstand("uitslag") },
  Persoonskaart: {
    sjabloon: "Persoonskaart", wie: { soort: "Kamerlid", id: "k2" }, regel: "Woordvoerder",
    extra: { leeftijd: true, woonplaats: false, geboorteplaats: true, in_de_kamer_sinds: false },
    gegevens: { naam: "Kai van Twee", voorletters: "KT", stoel: { vak: 2, rij: 3, nummer: 1 } },
  },
  Eigen: { sjabloon: "Eigen", id: "eigen-1", velden: { Kop: "Hallo" } },
  Duiding: { sjabloon: "Duiding", soort: "Zekerheid", inhoud: { regel: "r", rijen: [], stempel: "s" } },
  Kabinetsstand: { sjabloon: "Kabinetsstand", set: "ek", cijfers: zetelstand("ek") },
  Coalitie: { sjabloon: "Coalitie", set: "uitslag", zonder_tk_context: true, partijen: ["vvd", "d66"], cijfers: zetelstand("uitslag") },
  Coalitiebalk: { sjabloon: "Coalitiebalk", set: "uitslag", partijen: ["d66"], cijfers: zetelstand("uitslag") },
  UitslagStemming: { sjabloon: "UitslagStemming", uitslag },
  HoofdelijkeStemming: { sjabloon: "HoofdelijkeStemming", uitslag },
  FractiesVoorEnTegen: { sjabloon: "FractiesVoorEnTegen", uitslag },
};
/** Deze soorten hebben geen formulier in de Inspector. */
const ELDERS: Graphic["sjabloon"][] = ["Analyse", "Duiding", "Coalitie", "Coalitiebalk", "UitslagStemming", "HoofdelijkeStemming", "FractiesVoorEnTegen"];

const preset = (graphic: Graphic, extra: Partial<Preset> = {}): Preset =>
  ({ nummer: 4, graphic, zonder_graphic: false, op_tablet: true, bewaard_ms: 1, bewaard_door: "Regie links", ...extra });
const leeg: Graphic = { sjabloon: "Titelkaart", kop: "Stoelbeeld", regel: "" };

/** Presets waarvan de Inspector een deel niet kan bewerken, of die een veld bewust leeg laten. */
const PRESETS: Record<string, Preset> = {
  "AR-beeld": preset({ ...leeg, kop: "AR" }, { zonder_graphic: true, ar: { soort: "Provincie", provincie: "PV26" }, standpunt: "studio-2" }),
  "Kaartbeeld": preset(leeg, { zonder_graphic: true, kaartbeeld: { modus: "Partijsterkte", partij: "vvd", legenda: true, labels: false }, standpunt: "kaart-PV26" }),
  "Stoelbeeld": preset(leeg, { zonder_graphic: true, stoelbeeld: { bron: { soort: "Coalitie", set: "uitslag", partijen: ["vvd"] }, kleurkracht: 80, label: "Coalitie" } }),
  "alleen een camera": preset(leeg, { zonder_graphic: true, naam: "Totaal", standpunt: "E1" }),
  "alle lagen": preset(GRAPHICS.Zetelbalk, {
    naam: "Alles", standpunt: "boven-het-paneel", stoelbeeld: { bron: { soort: "Uit" } }, kaartbeeld: { modus: "Binnen", legenda: false, labels: true },
    nieuwste_cijfers: true, overgang: "Overvloeien", overvloei_ms: 900,
  }),
  "camera van het Sjabloon": preset(GRAPHICS.UitslagPerPartij, { nieuwste_cijfers: true }),
  "ingevulde Partijbeweging": preset(GRAPHICS.PartijUitgelicht, { standpunt: "partij-boog-40-65" }),
  "fade zonder duur": preset(GRAPHICS.Titelkaart, { overgang: "Overvloeien" }),
  "duur zonder overgang": preset(GRAPHICS.Titelkaart, { overvloei_ms: 1200 }),
  "gewiste set": preset({ ...GRAPHICS.Zetelbalk, set: "weg", cijfers: { ...zetelstand("exit"), set: set("weg") } }, { standpunt: "G" }),
};

/** Zoals het over de verbinding gaat: zonder lege velden. */
const kaal = (x: unknown) => JSON.parse(JSON.stringify(x ?? null));
/** De Opdracht die precies deze Preset oplevert. */
const zelfde = (p: Preset, extra: object = {}) =>
  kaal({ soort: "BewerkPreset", nummer: p.nummer, naam: p.naam, zonder_graphic: p.zonder_graphic, ...presetInhoud(p), ...extra });
const laad = (p: Preset, s = tk) => laadPreset(beginConcept(), s, p);
/** Een nieuw concept na deze wijzigingen, en de Graphic die daaruit komt. */
const nieuw = (s: Inspectorstand, ...w: Wijziging[]) => w.reduce((c: Inspectorconcept, x) => wijzig(c, s, x), beginConcept());
const graphicVan = (c: Inspectorconcept, s = tk) => kaal(bewaren(c, s)).graphic;
const standpuntVan = (c: Inspectorconcept, s = tk) => kaal(bewaren(c, s)).standpunt;

for (const [soort, g] of Object.entries(GRAPHICS)) {
  const s = soort === "Kabinetsstand" || soort === "Duiding" ? ps : tk;
  test(`${soort}: laden en bewaren zonder wijziging geeft dezelfde Preset`, () => {
    const p = preset(g, { standpunt: "blijf" });
    assert.deepEqual(kaal(bewaren(laad(p, s), s)), zelfde(p));
  });
  test(`${soort}: alleen de naam of de camera wijzigen laat de rest gelijk`, () => {
    const p = preset(g, { naam: "Oud", standpunt: "blijf", overgang: "Knippen" });
    assert.deepEqual(kaal(bewaren(wijzig(laad(p, s), s, { naam: "Nieuw" }), s)), zelfde(p, { naam: "Nieuw" }));
    const camera = wijzig(laad(p, s), s, { camera: "kies" });
    const { standpunt, ...rest } = kaal(bewaren(camera, s));
    const { standpunt: _, ...verwacht } = zelfde(p);
    assert.deepEqual(rest, verwacht);
    assert.notEqual(standpunt, "blijf");
  });
}

for (const [wat, p] of Object.entries(PRESETS)) {
  test(`Preset met ${wat}: laden en bewaren zonder wijziging geeft dezelfde Preset`, () => {
    for (const s of [tk, ps]) assert.deepEqual(kaal(bewaren(laad(p, s), s)), zelfde(p));
  });
  test(`Preset met ${wat}: een andere naam laat de rest gelijk`, () => {
    assert.deepEqual(kaal(bewaren(wijzig(laad(p), tk, { naam: "Nieuw" }), tk)), zelfde(p, { naam: "Nieuw" }));
  });
}

test("een veld wijzigen houdt wat het formulier niet toont, en laat de oude cijfers los", () => {
  const na = (g: Graphic, w: Wijziging) => graphicVan(wijzig(laad(preset(g)), tk, w));
  assert.deepEqual(na(GRAPHICS.Zetelverdeling, { indeling: "Uitslagindeling" }), { sjabloon: "Zetelverdeling", set: "uitslag", namen: false, zetels: false, indeling: "Uitslagindeling" });
  assert.deepEqual(na(GRAPHICS.Zetelbalk, { set: "exit" }), { sjabloon: "Zetelbalk", set: "exit", grootste: 5 });
  assert.deepEqual(na(GRAPHICS.TweeSets, { set: "exit" }), { sjabloon: "TweeSets", set: "exit", tweede: "uitslag", grootste: 6 });
  assert.deepEqual(na(GRAPHICS.UitslagPerPartij, { set: "exit" }), { sjabloon: "UitslagPerPartij", set: "exit", grootste: 4 });
  const kaart = GRAPHICS.Persoonskaart;
  assert.deepEqual(na(kaart, { regel: "Leider" }), { sjabloon: "Persoonskaart", wie: kaart.wie, regel: "Leider", extra: kaart.extra });
  assert.deepEqual(na(GRAPHICS.Eigen, { eigen: { Kop: "Dag" } }), { sjabloon: "Eigen", id: "eigen-1", velden: { Kop: "Dag" } }, "geen set of Partij erbij verzinnen");
});

test("een veld wijzigen houdt de camera van het Sjabloon", () => {
  assert.equal(standpuntVan(wijzig(laad(preset(GRAPHICS.Titelkaart)), tk, { kop: "Anders" })), undefined);
});

test("Camera blijft lopen kiezen legt dat ook vast in een Preset zonder eigen camera", () => {
  for (const wat of ["camera van het Sjabloon", "Stoelbeeld"]) assert.equal(standpuntVan(wijzig(laad(PRESETS[wat]), tk, { camera: "blijf" })), "blijf");
});

test("een ander Sjabloon kiezen begint een nieuwe Graphic", () => {
  assert.deepEqual(graphicVan(wijzig(laad(preset(GRAPHICS.Zetelverdeling)), tk, { sjabloon: "Zetelbalk" })), { sjabloon: "Zetelbalk", set: "uitslag" });
  assert.deepEqual(graphicVan(wijzig(laad(preset(GRAPHICS.Coalitie)), tk, { sjabloon: "Titelkaart" })), { sjabloon: "Titelkaart", kop: "Titelkaart", regel: "" });
});

test("wat de Inspector niet kan bewerken, zegt hij, en zijn velden blijven weg", () => {
  for (const [soort, g] of Object.entries(GRAPHICS) as [Graphic["sjabloon"], Graphic][]) {
    const b = bekijk(laad(preset(g), ps), ps);
    assert.equal(b.uitleg !== null, ELDERS.includes(soort), soort);
    assert.equal(b.sjabloon === null, ELDERS.includes(soort), soort);
    assert.ok(b.camera, `${soort}: de camera is hier wel te kiezen`);
  }
  const ar = bekijk(laad(PRESETS["AR-beeld"], ps), ps);
  assert.match(ar.uitleg ?? "", /scherm AR/);
  assert.equal(ar.camera, null);
  const kaart = bekijk(laad(PRESETS.Kaartbeeld, ps), ps);
  assert.equal(kaart.heeftGraphic, false);
  assert.match(kaart.uitleg ?? "", /kleurt de kaart.*Zaal & Kaart/);
  assert.match(bekijk(laad(preset(GRAPHICS.Coalitie)), tk).uitleg ?? "", /^Coalitie in de Zaal stel je samen bij Coalitie\./);
  assert.match(bekijk(laad(preset(GRAPHICS.Coalitie), ps), ps).uitleg ?? "", /bij Meerderheid\./);
  assert.match(bekijk(laad(preset(GRAPHICS.UitslagStemming)), tk).uitleg ?? "", /bij Stemmingen\./);
  assert.equal(bekijk(laad(preset(GRAPHICS.Coalitie)), tk).set, null);
});

test("het scherm toont wat er in de Preset staat, ook als dat niet meer te kiezen is", () => {
  const camera = (p: Preset) => bekijk(laad(p), tk).camera!;
  assert.equal(camera(PRESETS.Kaartbeeld).keuze, "kaart-PV26");
  assert.ok(camera(PRESETS.Kaartbeeld).opties.some((o) => o.letter === "kaart-PV26" && o.naam === "Standpunt kaart-PV26"));
  assert.ok(camera(PRESETS["ingevulde Partijbeweging"]).opties.some((o) => o.letter === "partij-boog-40-65"));
  assert.equal(camera(PRESETS["camera van het Sjabloon"]).modus, "sjabloon");
  assert.equal(camera(PRESETS.Stoelbeeld).modus, "blijf");
  const cijferset = bekijk(laad(PRESETS["gewiste set"]), tk).set!;
  assert.equal(cijferset.waarde, "weg");
  assert.deepEqual(cijferset.opties.find((o) => o.id === "weg"), { id: "weg", naam: "Set weg", uit: true });
});

// De terugval: dezelfde keuzes als voor het Inspectorconcept bestond.

test("zonder keuze geldt de eerste set, in Provinciale Staten de betrouwbaarste", () => {
  assert.equal(graphicVan(nieuw(tk, { sjabloon: "Zetelbalk" })).set, "exit");
  assert.equal(graphicVan(nieuw(tk, { sjabloon: "Zetelbalk", set: "bestaat-niet" })).set, "exit");
  const meer = stand({ uitzendmodus: "ProvincialeStaten", cijfers: { ...basis.cijfers, sets: [set("peil", { onderdeel: "EersteKamer", soort: "peiling" }), ...basis.cijfers.sets] } });
  assert.equal(graphicVan(nieuw(meer, { sjabloon: "Zetelbalk" }), meer).set, "ek");
  assert.equal(graphicVan(nieuw(stand({ cijfers: { partijen: [], sets: [] } }), { sjabloon: "Zetelbalk" }), stand({ cijfers: { partijen: [], sets: [] } })).set, "");
});

test("de Huidige Kamer kan alleen bij de Zetelverdeling in de Tweede Kamer", () => {
  assert.equal(graphicVan(nieuw(tk, { sjabloon: "Zetelverdeling" }, { set: "huidige-kamer" })).set, "huidige-kamer");
  assert.equal(graphicVan(nieuw(tk, { sjabloon: "Zetelverdeling" }, { set: "huidige-kamer" }, { sjabloon: "Zetelbalk" })).set, "exit");
  assert.equal(graphicVan(nieuw(ps, { sjabloon: "Zetelverdeling" }, { set: "huidige-kamer" }), ps).set, "ek");
});

test("een ander onderdeel begint weer bij de beste set van dat onderdeel", () => {
  const c = nieuw(ps, { sjabloon: "Zetelbalk" }, { set: "ek2023" }, { onderdeel: "PV26" });
  assert.equal(graphicVan(c, ps).set, "pv26");
  assert.equal(graphicVan(wijzig(c, ps, { sjabloon: "Zetelverdeling" }), ps).set, "ek", "de Zetelverdeling kent geen Provincies");
});

test("de vergelijking valt terug op een andere set, of op de standaard", () => {
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "TweeSets" })), { sjabloon: "TweeSets", set: "exit", tweede: "uitslag" });
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "TweeSets" }, { set: "uitslag", tweede: "uitslag" })), { sjabloon: "TweeSets", set: "uitslag", tweede: "exit" });
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "WinstEnVerlies" })), { sjabloon: "WinstEnVerlies", set: "exit" });
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "WinstEnVerlies" }, { tweede: "tk2023" })), { sjabloon: "WinstEnVerlies", set: "exit", vergelijk_met: "tk2023" });
});

test("de eerste Partij en de eerste persoon staan vooraf ingevuld", () => {
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "PartijUitgelicht" })), { sjabloon: "PartijUitgelicht", set: "exit", partij: "vvd" });
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "Persoonskaart" })), { sjabloon: "Persoonskaart", wie: { soort: "Kamerlid", id: "k1" }, regel: "", extra: basis.persoonskaart_extra });
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "Persoonskaart" }, { wieSoort: "Eigen" })).wie, { soort: "Eigen", id: "p1" });
  assert.deepEqual(graphicVan(nieuw(ps, { sjabloon: "Persoonskaart" }), ps).wie, { soort: "Eigen", id: "p1" }, "Provinciale Staten kennen alleen eigen personen");
});

test("in Provinciale Staten is een Persoonskaart zonder eigen persoon onvolledig", () => {
  const c = nieuw(ps, { sjabloon: "Persoonskaart" });
  assert.equal(bekijk(c, ps).onvolledig, false);
  assert.equal(bekijk(c, { ...ps, personen: [] }).onvolledig, true);
  assert.equal(bekijk(wijzig(c, ps, { sjabloon: "Titelkaart" }), { ...ps, personen: [] }).onvolledig, false);
});

test("de restzetel hoort bij de Doorrekening, de Kabinetsteller bij een Eerste Kamer-set", () => {
  const aan = { restzetel: true, kabinetsteller: true };
  assert.deepEqual(graphicVan(nieuw(ps, { sjabloon: "Zetelbalk" }, { set: "doorrekening", ...aan }), ps), { sjabloon: "Zetelbalk", set: "doorrekening", restzetel_voetnoot: true, kabinetsteller: true });
  assert.deepEqual(graphicVan(nieuw(ps, { sjabloon: "Zetelbalk" }, { set: "ek", ...aan }), ps), { sjabloon: "Zetelbalk", set: "ek", kabinetsteller: true });
  assert.deepEqual(graphicVan(nieuw(tk, { sjabloon: "Zetelbalk" }, aan)), { sjabloon: "Zetelbalk", set: "exit" });
});

test("kies je een Sjabloon, dan gaat de camera mee naar een passende beweging", () => {
  const na = (sjabloon: Sjabloonkeuze) => standpuntVan(nieuw(tk, { sjabloon }));
  assert.equal(na("PartijUitgelicht"), "aanschuiven");
  assert.equal(na("Zetelverdeling"), "zaal-opbouw");
  assert.equal(na("Zetelbalk"), "boven-het-paneel");
  assert.equal(na("TweeSets"), "boven-het-paneel");
  assert.equal(na("UitslagPerPartij"), "blijf");
  assert.equal(na("WinstEnVerlies"), "blijf");
  const metStoel = nieuw(tk, { sjabloon: "Persoonskaart" }, { wie: "k2" });
  assert.equal(standpuntVan(metStoel), "stoel-shot");
  assert.equal(standpuntVan(wijzig(metStoel, tk, { wie: "k1" })), "S", "zonder Stoel het Standpunt van de Persoonskaart");
});

test("past de camera niet bij de Graphic, dan geldt die van het Sjabloon", () => {
  const uitgelicht = nieuw(tk, { sjabloon: "PartijUitgelicht" }, { sjabloon: "UitslagPerPartij" });
  assert.equal(standpuntVan(uitgelicht), "G");
  const eigen = stand({ sjablonen: [{ sjabloon: { id: "uitslag-per-partij", naam: "Uitslag", standpunt: "A", blokken: [] } as unknown as Sjabloon }] });
  assert.equal(standpuntVan(nieuw(eigen, { sjabloon: "PartijUitgelicht" }, { sjabloon: "UitslagPerPartij" }), eigen), "A");
  assert.equal(standpuntVan(nieuw(eigen, { sjabloon: "UitslagPerPartij" }, { camera: "kies", standpunt: "E1" }), eigen), "E1");
  assert.equal(standpuntVan(nieuw(ps, { sjabloon: "Zetelbalk" }, { onderdeel: "PV26" }), ps), "kaart-PV26", "een Provincie staat op de Kaart");
});

test("Zet klaar stuurt de overgang, het Stoelbeeld en dan de Graphic met haar camera", () => {
  const stoelbeeld = { bron: { soort: "Uit" } } as const;
  const p = preset(GRAPHICS.Titelkaart, { overgang: "Overvloeien", overvloei_ms: 900, stoelbeeld, standpunt: "D" });
  assert.deepEqual(kaal(klaarzetten(laad(p), tk)), [
    { soort: "ZetOvergang", overgang: "Overvloeien", overvloei_ms: 900 },
    { soort: "ZetStoelbeeldKlaar", stoelbeeld },
    { soort: "ZetKlaar", graphic: GRAPHICS.Titelkaart, standpunt: "D" },
  ]);
  assert.deepEqual(kaal(klaarzetten(laad(PRESETS["alleen een camera"]), tk)), [{ soort: "ZetCameraKlaar", letter: "E1" }]);
  assert.deepEqual(kaal(klaarzetten(laad(PRESETS["AR-beeld"]), tk)), [{ soort: "ZetPresetKlaar", nummer: 4 }]);
});

test("Zet klaar neemt een Coalitie, Stemming en Kaartbeeld mee", () => {
  for (const soort of ELDERS) assert.deepEqual(kaal(klaarzetten(laad(preset(GRAPHICS[soort])), tk)), [{ soort: "ZetKlaar", graphic: kaal(GRAPHICS[soort]) }]);
  const p = PRESETS.Kaartbeeld;
  assert.deepEqual(kaal(klaarzetten(laad(p), tk)), [{ soort: "ZetKaartbeeldKlaar", kaartbeeld: p.kaartbeeld }, { soort: "ZetCameraKlaar", letter: "kaart-PV26" }]);
});

test("een nieuwe Preset krijgt de velden, een leeg concept is niets om te bewaren", () => {
  const c = nieuw(tk, { naam: "  Kop  ", kop: " Hallo ", overgang: "Overvloeien" });
  assert.deepEqual(kaal(bewaren(c, tk)), {
    soort: "BewaarPresetUitgebreid", naam: "Kop", graphic: { sjabloon: "Titelkaart", kop: "Hallo", regel: "" }, standpunt: "blijf", overgang: "Overvloeien", overvloei_ms: 600,
  });
  assert.equal(kaal(bewaren(wijzig(c, tk, { overgang: "Knippen" }), tk)).overvloei_ms, undefined);
  assert.equal(bewaren(wijzig(laadProvincie(beginConcept(), ps, null), ps, { camera: "blijf" }), ps), null);
});

test("Nieuw maakt de Inspector leeg en laat de Preset los", () => {
  const c = nieuwConcept(laad(PRESETS["alle lagen"]));
  assert.deepEqual(kaal(bewaren(c, tk)), { soort: "BewaarPresetUitgebreid", graphic: { sjabloon: "Titelkaart", kop: "Titelkaart", regel: "" }, standpunt: "blijf" });
  assert.equal(bekijk(c, tk).nummer, null);
  assert.equal(graphicVan(wijzig(c, tk, { sjabloon: "Zetelbalk" })).set, "uitslag", "de laatst gekozen set blijft staan");
});

test("een gewiste Preset blijft open als nieuwe, met alles erin", () => {
  for (const p of [PRESETS["alle lagen"], PRESETS["AR-beeld"], preset(GRAPHICS.Coalitie)]) {
    const { nummer: _, zonder_graphic: __, ...inhoud } = zelfde(p);
    assert.deepEqual(kaal(bewaren(volgPresets(laad(p), [p], []), tk)), { ...inhoud, soort: "BewaarPresetUitgebreid" });
    assert.deepEqual(kaal(bewaren(volgPresets(laad(p), [p, { ...p, nummer: 99 }], [p]), tk)), zelfde(p));
  }
  const ar = PRESETS["AR-beeld"];
  assert.deepEqual(kaal(klaarzetten(volgPresets(laad(ar), [ar], []), tk)), [{ soort: "ZetArKlaar", ar: ar.ar, standpunt: "studio-2" }]);
});

test("een versleepte Preset blijft open onder zijn nieuwe nummer", () => {
  const [a, b, x] = [GRAPHICS.Titelkaart, GRAPHICS.Zetelbalk, GRAPHICS.TweeSets].map((g, i) => ({ ...preset(g), nummer: i + 1 }));
  const nummers = (...p: Preset[]) => p.map((q, i) => ({ ...q, nummer: i + 1 }));
  const nummerVan = (open: Preset, nu: Preset[]) => bekijk(volgPresets(laad(open), [a, b, x], nu), tk).nummer;
  assert.equal(nummerVan(a, nummers(b, x, a)), 3, "zelf versleept");
  assert.equal(nummerVan(b, nummers(x, a, b)), 3, "opgeschoven door een andere");
  assert.equal(nummerVan(a, nummers(a, x, b)), 1, "niet geraakt");
  assert.equal(nummerVan(a, nummers({ ...a, naam: "Anders" }, b, x)), 1, "bijgewerkt op zijn plek");
  assert.equal(nummerVan(b, [a, x]), null, "gewist");
});

test("de provinciebalk opent de Provincie als nieuwe Graphic, of alleen de zoom", () => {
  const utrecht = laadProvincie(laad(PRESETS["alle lagen"], ps), ps, "PV26");
  assert.deepEqual(kaal(bewaren(utrecht, ps)), {
    soort: "BewaarPresetUitgebreid", graphic: { sjabloon: "UitslagPerPartij", set: "pv26" }, standpunt: "kaart-PV26", overgang: "Overvloeien", overvloei_ms: 900,
  });
  assert.deepEqual(kaal(klaarzetten(laadProvincie(beginConcept(), ps, null), ps)), [{ soort: "ZetCameraKlaar", letter: "kaart-NL" }]);
  assert.equal(bekijk(laadProvincie(beginConcept(), ps, null), ps).heeftGraphic, false);
});
