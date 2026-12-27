// De Coalitiebouwer in het dashboard: `npm test` (node --test). Alle cijfers hier zijn voorbeeldgegevens.
import { test } from "node:test";
import assert from "node:assert/strict";
import { HUIDIGE_KAMER, beantwoord, boog, bouwer, meerderheidSlaatOm, nieuweKeuze, nuVanLive, regel, telling, tik, volg, wis, wissel, zetelsVan } from "./coalitie.ts";
import type { Eigenkeuze } from "./coalitie.ts";
import type { Graphic } from "../typen/Graphic";
import type { Stand } from "../typen/Stand";
import { STANDAARD_STIJL } from "../typen/standaardStijl.ts";

const stand = (extra: Partial<Stand> = {}): Stand =>
  ({
    cijfers: {
      verkiezing: null,
      partijen: [],
      sets: [{ id: "exit", soort: "exitpoll", label: "Exitpoll", tijd: null, bron: null, zetels: { d66: 26, cda: 18, vvd: 22, ja21: 9 }, stemmen: null, vergrendeld: false, versie: 1 }],
      vergelijk_met: null,
      laatste_invoer: null,
    },
    kamer: {
      peildatum: "2026-11-22",
      kamerleden: [],
      fracties: [
        { id: "f1", afkorting: "D66", naam: "D66", zetels: 26 },
        { id: "f2", afkorting: "VVD", naam: "VVD", zetels: 22 },
        { id: "f3", afkorting: "Groep X", naam: "Groep X", zetels: 1 },
      ],
      partij_van: { f1: "d66", f2: "vvd", f3: "vvd" },
      laatste_ophaal: null,
      vertrokken: [],
    },
    klaar: null,
    ether: null,
    ...extra,
  }) as unknown as Stand;

test("de teller telt de Zetels van de gekozen Partijen samen", () => {
  const s = stand();
  assert.equal(telling(zetelsVan(s, "exit"), ["d66", "cda", "vvd", "ja21"]), 75);
  assert.equal(telling(zetelsVan(s, "exit"), []), 0);
  assert.equal(telling(zetelsVan(s, "exit"), ["d66", "d66"]), 26, "dubbel telt één keer");
});

test("de huidige Kamer telt de Zetels van elke Fractie bij haar Partij", () => {
  assert.deepEqual(zetelsVan(stand(), HUIDIGE_KAMER), { d66: 26, vvd: 23 });
});

test("onder de teller: nog N Zetels tot een meerderheid, of meerderheid", () => {
  assert.equal(regel(75), "nog 1 Zetel tot een meerderheid");
  assert.equal(regel(0), "nog 76 Zetels tot een meerderheid");
  assert.equal(regel(76), "meerderheid");
  assert.equal(regel(120), "meerderheid");
});

test("een Partij aantikken zet haar erbij of haalt haar eraf", () => {
  assert.deepEqual(wissel(["d66"], "vvd"), ["d66", "vvd"]);
  assert.deepEqual(wissel(["d66", "vvd"], "d66"), ["vvd"]);
});

test("de Partijen liggen van links naar rechts op een halve cirkel", () => {
  const plekken = boog(3, 100);
  assert.equal(plekken.length, 3);
  assert.deepEqual(plekken.map((p) => Math.round(p.x)), [-100, 0, 100]);
  assert.deepEqual(plekken.map((p) => Math.round(p.y)), [0, -100, 0]);
  assert.deepEqual(boog(1, 100).map((p) => [Math.round(p.x), Math.round(p.y)]), [[0, -100]]);
});

const coalitie = (...partijen: string[]): Graphic => ({ sjabloon: "Coalitie", set: "exit", partijen });
const titelkaart: Graphic = { sjabloon: "Titelkaart", kop: "x", regel: "" };
/** De Stand met dit volgnummer, met een Graphic in de Ether en een die klaarstaat. */
const nu = (volgnummer: number, ether: Graphic | null, klaar: Graphic | null) => ({
  volgnummer,
  stand: stand({
    ether: ether && { id: 1, versie: 1, graphic: ether, getoond: 1, sinds_ms: 0, getoond_door: "Regie", stijl: STANDAARD_STIJL },
    klaar: klaar && { id: 2, versie: 2, graphic: klaar, klaargezet_door: "Regie", gewijzigd_door: "Regie" },
  }),
});
const dashboard = nieuweKeuze(true);
const tablet = nieuweKeuze(false);
const partijen = (s: ReturnType<typeof nu>, k: Eigenkeuze) => bouwer(s, "exit", k).partijen;
const opdracht = (...p: string[]) => ({ soort: "ZetCoalitie", partijen: p });

test("de bouwer toont de Partijen met Zetels van groot naar klein, met de teller van de gekozen set", () => {
  const partij = (sleutel: string) => ({ sleutel, naam: sleutel, kort: sleutel.toUpperCase(), kleur: "#888888" });
  const cijfers = { ...stand().cijfers, partijen: ["ja21", "cda", "vvd", "leeg", "d66"].map(partij) };
  const s = { volgnummer: 1, stand: stand({ cijfers, klaar: nu(1, null, coalitie("vvd", "d66")).stand.klaar } as Partial<Stand>) };
  const b = bouwer(s, "exit", dashboard);
  assert.deepEqual(b.volgorde.map((p) => p.sleutel), ["d66", "vvd", "cda", "ja21"]);
  assert.equal(b.totaal, 48);
  assert.deepEqual(bouwer(s, undefined, dashboard), { partijen: ["vvd", "d66"], zetels: {}, volgorde: [], totaal: 0 });
});

test("de coalitie in de Ether gaat voor die die klaarstaat; een Titelkaart is geen coalitie", () => {
  for (const k of [dashboard, tablet]) {
    assert.deepEqual(partijen(nu(1, null, coalitie("vvd")), k), ["vvd"]);
    assert.deepEqual(partijen(nu(1, coalitie("d66"), coalitie("vvd")), k), ["d66"]);
    assert.deepEqual(partijen(nu(1, null, titelkaart), k), []);
  }
});

test("met een live coalitie en iets anders in Preview houdt een tik de andere Partijen", () => {
  const s = nu(1, coalitie("d66", "cda"), titelkaart);
  for (const k of [dashboard, tablet]) {
    assert.deepEqual(partijen(s, k), ["d66", "cda"]);
    assert.deepEqual(tik(s, k, "vvd").opdracht, opdracht("d66", "cda", "vvd"));
    assert.deepEqual(tik(s, k, "cda").opdracht, opdracht("d66"));
  }
});

test("Wis haalt ook de Partijen uit een live coalitie, en daarna begint een tik opnieuw", () => {
  const s = nu(1, coalitie("d66", "cda"), titelkaart);
  for (const k of [dashboard, tablet]) {
    const w = wis(s, k);
    assert.deepEqual(w.opdracht, opdracht());
    assert.deepEqual(partijen(s, w.keuze), []);
    assert.deepEqual(tik(s, w.keuze, "vvd").opdracht, opdracht("vvd"));
  }
});

test("dashboard en tablet wijzigen om de beurt dezelfde coalitie zonder elkaars Partijen te verliezen", () => {
  // het dashboard koos eerst zelf d66 en zette dat klaar
  let k = tik(nu(1, null, null), dashboard, "d66").keuze;
  let s = nu(2, null, coalitie("d66"));
  k = volg(k, s);
  // de tablet zet cda erbij, en daarna het dashboard vvd
  const t = tik(s, tablet, "cda");
  assert.deepEqual(t.opdracht, opdracht("d66", "cda"));
  s = nu(3, null, coalitie("d66", "cda"));
  k = volg(k, s);
  const d = tik(s, k, "vvd");
  assert.deepEqual(d.opdracht, opdracht("d66", "cda", "vvd"));
  k = beantwoord(d.keuze, d.keuze, { uitgevoerd: true, volgnummer: 4 });
  // de tablet haalt d66 eraf: het dashboard ziet dat en bouwt daarop verder
  s = nu(5, null, coalitie("cda", "vvd"));
  assert.deepEqual(partijen(s, k), ["cda", "vvd"]);
  k = volg(k, s);
  assert.deepEqual(tik(s, k, "ja21").opdracht, opdracht("cda", "vvd", "ja21"));
  // de tablet wist alles: ook dat neemt het dashboard over
  assert.deepEqual(partijen(nu(6, null, coalitie()), k), []);
  // uit beeld: het dashboard gaat verder met de laatste Partijen, de tablet heeft niets te kiezen
  assert.deepEqual(partijen(nu(7, null, null), k), ["cda", "vvd"]);
  assert.deepEqual(partijen(nu(7, null, null), volg(tablet, s)), []);
});

test("twee snelle tikken bouwen op elkaar voort tot de server ze verwerkt heeft", () => {
  const s = nu(1, coalitie("d66"), null);
  const een = tik(s, tablet, "cda");
  const twee = tik(s, een.keuze, "vvd");
  assert.deepEqual(twee.opdracht, opdracht("d66", "cda", "vvd"));
  // het antwoord op de eerste tik en de Stand erbij: de tweede is nog onderweg
  const na = nu(2, coalitie("d66", "cda"), null);
  const k = volg(beantwoord(twee.keuze, een.keuze, { uitgevoerd: true, volgnummer: 2 }), na);
  assert.deepEqual(partijen(na, k), ["d66", "cda", "vvd"]);
  // het antwoord op de tweede komt vóór de Stand: de eigen keuze blijft tot de Stand er is
  const klaar = beantwoord(k, k, { uitgevoerd: true, volgnummer: 3 });
  assert.deepEqual(partijen(na, klaar), ["d66", "cda", "vvd"]);
  assert.deepEqual(partijen(nu(3, coalitie("d66", "cda", "vvd"), null), klaar), ["d66", "cda", "vvd"]);
  assert.deepEqual(partijen(nu(4, coalitie("vvd"), null), klaar), ["vvd"]);
});

test("een geweigerde tik valt terug op de coalitie van de server", () => {
  const s = nu(1, coalitie("d66"), null);
  const { keuze } = tik(s, tablet, "cda");
  assert.deepEqual(partijen(s, beantwoord(keuze, keuze, { uitgevoerd: false, reden: "De verbinding viel weg" })), ["d66"]);
});

test("zonder coalitie in beeld bouwt het dashboard zelf een keuze op; de tablet vraagt het de server", () => {
  const s = nu(1, titelkaart, null);
  const een = tik(s, dashboard, "d66");
  const twee = tik(s, een.keuze, "vvd");
  assert.equal(een.opdracht, null);
  assert.equal(twee.opdracht, null);
  assert.deepEqual(partijen(s, volg(twee.keuze, s)), ["d66", "vvd"]);
  assert.deepEqual(partijen(s, wis(s, twee.keuze).keuze), []);
  // de server weigert dit met zijn eigen reden
  const t = tik(s, tablet, "d66");
  assert.deepEqual(t.opdracht, opdracht("d66"));
  assert.deepEqual(partijen(s, t.keuze), []);
});

test("een live coalitie: de cijfers van nu komen uit haar eigen set, en een omslag van de meerderheid telt", () => {
  const oud = { set: { id: "exit", zetels: { d66: 26, cda: 18, vvd: 22, ja21: 6 } } };
  const g = { sjabloon: "Coalitie", set: "exit", partijen: ["d66", "cda", "vvd", "ja21"], cijfers: oud } as unknown as Graphic;
  const s = stand({ ether: { id: 1, versie: 1, graphic: g, sinds_ms: 0 } } as unknown as Partial<Stand>);
  assert.deepEqual(nuVanLive(s), { live: 72, nu: 75 });
  assert.equal(meerderheidSlaatOm(s), false, "72 en 75 zijn allebei geen meerderheid");
  const s2 = stand({ ether: { id: 1, versie: 1, graphic: { ...g, partijen: ["d66", "cda", "vvd", "ja21", "vvd"] }, sinds_ms: 0 } } as unknown as Partial<Stand>);
  assert.equal(meerderheidSlaatOm(s2), false);
  const s3 = stand({
    ether: { id: 1, versie: 1, graphic: { ...g, cijfers: { set: { id: "exit", zetels: { d66: 26, cda: 18, vvd: 22, ja21: 6 } } } }, sinds_ms: 0 },
    cijfers: { ...stand().cijfers, sets: [{ ...stand().cijfers.sets[0], zetels: { d66: 26, cda: 18, vvd: 22, ja21: 10 } }] },
  } as unknown as Partial<Stand>);
  assert.deepEqual(nuVanLive(s3), { live: 72, nu: 76 });
  assert.equal(meerderheidSlaatOm(s3), true);
  assert.equal(nuVanLive(stand()), null, "zonder coalitie in Live");
});
