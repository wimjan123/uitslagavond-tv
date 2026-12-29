import { test } from "node:test";
import assert from "node:assert/strict";
import type { Graphic } from "../typen/Graphic";
import type { Stand } from "../typen/Stand";
import { takeUitleg } from "./takeuitleg.ts";

const partij = (sleutel: string, kleur = "#111111") => ({ sleutel, naam: sleutel.toUpperCase(), kort: sleutel.toUpperCase(), kleur, voorgangers: [] });
const PARTIJEN = ["d66", "cda", "vvd", "sgp", "pvv", "ja21"].map((p, i) => partij(p, `#00000${i}`));
const EXITPOLL = { d66: 27, cda: 19, vvd: 22, sgp: 3, pvv: 26, ja21: 7 };
const cijfers = (zetels: Record<string, number>, id = "ep", label = "Exitpoll") => ({ set: { id, label, onderdeel: "TweedeKamer", versie: 1, zetels }, partijen: PARTIJEN });
const coalitie = (partijen: string[], zetels: Record<string, number> = EXITPOLL) => ({ sjabloon: "Coalitie", set: "ep", partijen, cijfers: cijfers(zetels) }) as unknown as Graphic;
const balk = (zetels: Record<string, number>, id?: string, label?: string) => ({ sjabloon: "Zetelbalk", set: id ?? "ep", cijfers: cijfers(zetels, id, label) }) as unknown as Graphic;
const uitgelicht = (p: string) => ({ sjabloon: "PartijUitgelicht", set: "ep", partij: p, cijfers: cijfers(EXITPOLL) }) as unknown as Graphic;
const titel: Graphic = { sjabloon: "Titelkaart", kop: "Goedenavond", regel: "" };

function stand(live: Graphic | null, klaar: Graphic | null, camera: object = {}, extra: object = {}): Stand {
  return {
    uitzendmodus: "TweedeKamer",
    camera: { standpunt: "A", vrij: false, overvloei_ms: 600, ...camera },
    standpunten: [
      { letter: "A", naam: "Totaal" },
      { letter: "D", naam: "Linkerflank" },
      { letter: "kaart-NL", naam: "Heel Nederland", wereld: "Kaart" },
    ],
    cameraritten: [{ letter: "R1", naam: "Rondje" }],
    presets: [],
    sjablonen: [],
    stoelkleuren: [],
    cijfers: { partijen: PARTIJEN, sets: [] },
    ether: live && { id: 1, versie: 1, graphic: live, stijl: {} },
    klaar: klaar && { id: 2, versie: 2, graphic: klaar, standpunt: "blijf" },
    stijl: {},
    ...extra,
  } as unknown as Stand;
}

test("een Partij erbij in de coalitie: wie, van hoeveel naar hoeveel, en of het genoeg is", () => {
  // 27 + 19 + 22 = 68, met PVV 94, met SGP 71
  const u = takeUitleg(stand(coalitie(["d66", "cda", "vvd"]), coalitie(["d66", "cda", "vvd", "pvv"])));
  assert.equal(u.kop, "PVV erbij · 68 → 94 zetels");
  assert.equal(u.onder, "Haalt de meerderheid · Camera blijft staan");
  assert.deepEqual(u.partijen, [{ kort: "PVV", kleur: "#000004" }]);
  assert.equal(takeUitleg(stand(coalitie(["d66", "cda", "vvd"]), coalitie(["d66", "cda", "vvd", "sgp"]))).onder, "5 tekort voor een meerderheid · Camera blijft staan");
});

test("een wissel in de coalitie noemt beide kanten, en het verlies van de meerderheid", () => {
  const u = takeUitleg(stand(coalitie(["d66", "cda", "vvd", "pvv"]), coalitie(["d66", "cda", "vvd", "sgp", "ja21"])));
  assert.equal(u.kop, "SGP en JA21 erbij, PVV eruit · 94 → 78 zetels");
  assert.equal(u.onder, "Houdt de meerderheid · Camera blijft staan");
  assert.equal(takeUitleg(stand(coalitie(["d66", "cda", "vvd", "pvv"]), coalitie(["d66", "cda", "vvd"]))).onder, "Geen meerderheid meer, 8 tekort · Camera blijft staan");
});

test("dezelfde coalitie met nieuwe cijfers noemt alleen de Zetels", () => {
  const u = takeUitleg(stand(coalitie(["d66", "cda"]), coalitie(["d66", "cda"], { ...EXITPOLL, d66: 28 })));
  assert.equal(u.kop, "Nieuwe cijfers · 46 → 47 zetels");
});

test("dezelfde Graphic met andere cijfers noemt de grootste verschillen eerst", () => {
  const u = takeUitleg(stand(balk(EXITPOLL), balk({ d66: 25, cda: 20, vvd: 22, sgp: 3, pvv: 29, ja21: 6 }, "uitslag", "Uitslag 2025")));
  assert.equal(u.kop, "PVV +3 · D66 -2 · CDA +1 · JA21 -1");
  assert.match(u.onder, /^Van Exitpoll naar Uitslag 2025 · /);
  assert.equal(u.partijen.length, 4);
  assert.equal(takeUitleg(stand(balk(EXITPOLL), balk(EXITPOLL, "uitslag", "Uitslag 2025"))).kop, "Zelfde zetels, nu Uitslag 2025");
});

test("een andere uitgelichte Partij noemt beide namen", () => {
  const u = takeUitleg(stand(uitgelicht("d66"), uitgelicht("vvd")));
  assert.equal(u.kop, "VVD in plaats van D66");
  assert.match(u.onder, /^22 zetels · /);
});

test("een andere Graphic zegt wat er in de plaats komt, en zonder Graphic dat er een komt", () => {
  const wissel = takeUitleg(stand(balk(EXITPOLL), titel));
  assert.deepEqual([wissel.kop, wissel.onder], ["Naar Titelkaart", "In plaats van Zetelbalk · Camera blijft staan"]);
  assert.equal(takeUitleg(stand(null, titel)).kop, "Titelkaart komt in beeld");
});

test("de camera staat er altijd bij: hoe hij komt, of dat hij blijft", () => {
  const naar = (camera: object) => takeUitleg(stand(balk(EXITPOLL), titel, camera)).onder.split(" · ").at(-1);
  assert.equal(naar({ klaar_standpunt: "D" }), "Camera beweegt naar Linkerflank");
  assert.equal(naar({ klaar_standpunt: "D", overgang: "Knippen" }), "Knip naar Linkerflank");
  assert.equal(naar({ klaar_standpunt: "D", overgang: "Overvloeien" }), "Fade naar Linkerflank");
  assert.equal(naar({ klaar_standpunt: "R1" }), "Camera begint aan Rondje");
  assert.equal(naar({ klaar_standpunt: "kaart-NL" }), "Fade naar Heel Nederland", "tussen Zaal en Kaart vloeit het altijd over");
  assert.equal(naar({ standpunt: "R1" }), "Camera loopt door");
});

test("alleen een camera of alleen stoelen", () => {
  const camera = takeUitleg(stand(balk(EXITPOLL), null, { klaar_standpunt: "D" }));
  assert.deepEqual([camera.kop, camera.onder], ["Camera beweegt naar Linkerflank", "Alleen de camera"]);
  const stoelen = takeUitleg(stand(null, null, {}, { klaar_stoelbeeld: { bron: { soort: "Partijen", set: "ep", partijen: ["vvd"] }, label: "VVD" } }));
  assert.deepEqual([stoelen.kop, stoelen.onder], ["Stoelen: VVD", "Camera blijft staan"]);
});

test("zijn er nieuwe cijfers voor wat live is, dan zegt de regel welke", () => {
  const live = balk(EXITPOLL);
  const nieuw = { id: "ep", label: "Exitpoll", onderdeel: "TweedeKamer", versie: 2, zetels: { ...EXITPOLL, d66: 28, vvd: 21 } };
  const s = stand(live, live, {}, { cijfers: { partijen: PARTIJEN, sets: [nieuw] } });
  s.klaar = { ...s.klaar!, id: 1, versie: 1 };
  const u = takeUitleg(s);
  assert.deepEqual([u.kop, u.onder, u.klaar], ["D66 +1 · VVD -1", "Binnen, maar nog niet op tv", false]);
});

test("staat er niets klaar, dan zegt de regel wat er live is", () => {
  const u = takeUitleg(stand(titel, null));
  assert.equal(u.klaar, false);
  assert.match(u.kop, / staat live$/);
  assert.equal(takeUitleg(stand(null, null)).kop, "Er staat niets live");
});
