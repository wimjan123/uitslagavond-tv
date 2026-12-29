import { test } from "node:test";
import assert from "node:assert/strict";
import type { Miniatuurstatus } from "../typen/Miniatuurstatus";
import type { Miniatuurwens } from "../typen/Miniatuurwens";
import type { Opdracht } from "../typen/Opdracht";
import { GEDULD_MS, MAX_WENSEN, Miniaturen, NABLIJVEN_MS } from "./miniaturen.ts";
import type { Plaatje } from "./miniaturen.ts";

const preset = (nummer: number): Opdracht => ({ soort: "ZetPresetKlaar", nummer });
const status = (id: string, sleutel: string, klaar = true): Miniatuurstatus => ({ id, sleutel, klaar, beelden: 1 });

/** Een winkel met een klok die de proef zelf verzet. */
function proef() {
  let nu = 0;
  let straks: { om: number; doe: () => void }[] = [];
  const verstuurd: Miniatuurwens[][] = [];
  const m = new Miniaturen({
    zend: (w) => verstuurd.push(w),
    haal: async (s): Promise<Plaatje> => ({ url: s.sleutel }),
    laatLos: () => {},
    nu: () => nu,
    straks: (doe, ms) => straks.push({ om: nu + ms, doe }),
  });
  const verder = (ms: number) => {
    nu += ms;
    const nu_ = straks.filter((s) => s.om <= nu);
    straks = straks.filter((s) => s.om > nu);
    for (const s of nu_) s.doe();
  };
  const klaar = () => new Promise((r) => setImmediate(r));
  return { m, verstuurd, verder, klaar };
}

test("een scherm vol keuzes gaat in één bericht naar de server", () => {
  const { m, verstuurd, verder } = proef();
  for (const n of [1, 2, 3]) m.volg(`p${n}`, preset(n), () => {});
  verder(20);
  assert.deepEqual(verstuurd.map((w) => w.map((k) => k.id)), [["p1", "p2", "p3"]]);
});

test("na nieuwe cijfers is het beeld oud tot het nieuwe er is", async () => {
  const { m, klaar } = proef();
  let keer = 0;
  m.volg("p1", preset(1), () => keer++);
  m.neem([status("p1", "a")]);
  await klaar();
  assert.deepEqual(m.lees("p1"), { plaatje: { url: "a" }, oud: false });
  m.neem([status("p1", "b", false)]);
  assert.deepEqual(m.lees("p1"), { plaatje: { url: "a" }, oud: true });
  m.neem([status("p1", "b")]);
  await klaar();
  assert.deepEqual(m.lees("p1"), { plaatje: { url: "b" }, oud: false });
  assert.equal(keer, 3, "de kijker hoort elke verandering één keer");
});

test("komt het nieuwe beeld niet, dan verdwijnt het oude", async () => {
  const { m, klaar, verder } = proef();
  m.volg("p1", preset(1), () => {});
  m.neem([status("p1", "a")]);
  await klaar();
  m.neem([status("p1", "b", false)]);
  verder(GEDULD_MS - 1000);
  assert.equal(m.lees("p1").oud, true);
  verder(1100);
  assert.deepEqual(m.lees("p1"), { plaatje: null, oud: false });
});

test("een keuze die de server niet kent, heeft geen beeld", async () => {
  const { m, klaar } = proef();
  m.volg("p1", preset(1), () => {});
  m.neem([status("p1", "a")]);
  await klaar();
  m.neem([]);
  assert.equal(m.lees("p1").plaatje, null);
});

test("wie even weg is, blijft bijgewerkt; daarna vergeet de server hem", () => {
  const { m, verstuurd, verder } = proef();
  const weg = m.volg("p1", preset(1), () => {});
  m.volg("p2", preset(2), () => {});
  verder(20);
  weg();
  assert.deepEqual(m.wensen().map((w) => w.id), ["p2", "p1"], "wat in beeld is gaat voor");
  verder(NABLIJVEN_MS + 100);
  verder(20);
  assert.deepEqual(verstuurd.at(-1)?.map((w) => w.id), ["p2"]);
});

test("nooit meer wensen dan de server aanneemt", () => {
  const { m } = proef();
  for (let n = 0; n < MAX_WENSEN + 20; n++) m.volg(`p${n}`, preset(n), () => {});
  assert.equal(m.wensen().length, MAX_WENSEN);
});
