// Een Sjabloon bewerken in de Studio: `npm test` (node --test).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  herhaal, kiesBlok, laatBlokLos, ongedaan, openSjabloon, pakBlok, pasBlokAan, pasSjabloonAan, sleepBlok, verplaatsBlok, voegBlokToe, wisBlok, zetAnker,
} from "./editor.ts";
import { nieuwBlok, nieuwSjabloon, standaardVan } from "./sjablonen.ts";
import type { Blok } from "../typen/Blok";
import type { Sjabloon } from "../typen/Sjabloon";
import { STANDAARD_SJABLONEN } from "../typen/standaardSjablonen.ts";

/** Naar welke Blokken elk Vlak verwijst (de Blokken zelf, niet hun plaats), op naam van het Vlak. */
function verwijzingen(s: Sjabloon, naam: (b: Blok) => string): string[] {
  return s.blokken.flatMap((b) => {
    if (b.soort.blok !== "Vlak") return [];
    const doelen = [...(b.soort.om_tekst?.blokken ?? []), ...(b.soort.bij_tekst != null ? [b.soort.bij_tekst] : [])];
    return doelen.map((i) => `${naam(b)} -> ${s.blokken[i] ? naam(s.blokken[i]) : "niets"}`);
  }).sort();
}

/** Elk Blok krijgt een eigen begin in de animatie, zodat het na een wijziging te herkennen is. */
function gemerkt(s: Sjabloon): Sjabloon {
  return { ...s, blokken: s.blokken.map((b, i) => ({ ...b, animatie: { ...b.animatie, start_na_ms: i } })) };
}
const merk = (b: Blok) => String(b.animatie.start_na_ms);

/** De vaste Sjablonen met een verwijzing, en de Titelkaart met een naambalk om de teksten 2 en 3. */
function metVerwijzing(): Sjabloon[] {
  const titelkaart = structuredClone(standaardVan("titelkaart")!);
  titelkaart.blokken.splice(1, 0, { ...nieuwBlok("Vlak"), soort: { blok: "Vlak", hoek: 0, dekking: 93, draaiing: 0, om_tekst: { blokken: [2, 3], marge: 48 } } });
  const vast = STANDAARD_SJABLONEN.filter((s) => verwijzingen(s, () => "").length > 0);
  assert.deepEqual(vast.map((s) => s.id), ["zetelverdeling", "zetelbalk", "persoonskaart"]);
  return [titelkaart, ...vast].map(gemerkt);
}

test("een Blok verplaatsen laat elke verwijzing naar hetzelfde Blok wijzen, ook na ongedaan maken en opnieuw", () => {
  for (const s of metVerwijzing()) {
    const goed = verwijzingen(s, merk);
    for (let van = 0; van < s.blokken.length; van++) {
      for (let naar = 0; naar < s.blokken.length; naar++) {
        const na = verplaatsBlok(openSjabloon(s), van, naar);
        const wat = `${s.id}: ${van} naar ${naar}`;
        assert.equal(merk(na.concept.blokken[naar]), String(van), wat);
        assert.deepEqual(verwijzingen(na.concept, merk), goed, wat);
        assert.deepEqual(ongedaan(na).concept, s, wat);
        assert.deepEqual(verwijzingen(herhaal(ongedaan(na)).concept, merk), goed, wat);
      }
    }
  }
});

test("een Blok wissen laat de andere verwijzingen heel en haalt alleen die naar dat Blok weg", () => {
  for (const s of metVerwijzing()) {
    for (let i = 0; i < s.blokken.length; i++) {
      const goed = verwijzingen(s, merk).filter((v) => !v.split(" -> ").includes(String(i)));
      const na = wisBlok(openSjabloon(s), i);
      assert.equal(na.concept.blokken.length, s.blokken.length - 1);
      assert.deepEqual(verwijzingen(na.concept, merk), goed, `${s.id}: ${i}`);
      assert.deepEqual(ongedaan(na).concept, s);
      assert.deepEqual(verwijzingen(herhaal(ongedaan(na)).concept, merk), goed);
    }
  }
});

test("een naambalk zonder teksten verliest zijn verwijzing", () => {
  const [titelkaart] = metVerwijzing();
  const leeg = wisBlok(wisBlok(openSjabloon(titelkaart), 3), 2).concept.blokken[1].soort;
  assert.ok(leeg.blok === "Vlak" && leeg.om_tekst === undefined);
});

test("een nieuw Blok komt vooraan, is gekozen en laat de verwijzingen staan", () => {
  for (const s of metVerwijzing()) {
    const na = voegBlokToe(openSjabloon(s), "Lijn");
    assert.equal(na.concept.blokken.at(-1)!.soort.blok, "Lijn");
    assert.equal(na.gekozen, s.blokken.length);
    assert.deepEqual(verwijzingen(na.concept, merk), verwijzingen(s, merk));
  }
});

test("het gekozen Blok loopt mee bij verplaatsen; na wissen is het Blok eronder gekozen", () => {
  const e = openSjabloon(standaardVan("zetelbalk")!);
  assert.equal(verplaatsBlok(e, 2, 3).gekozen, 3);
  assert.equal(wisBlok(e, 2).gekozen, 1);
  assert.equal(wisBlok(e, 0).gekozen, 0);
});

test("wat niet kan, verandert niets en kost geen stap", () => {
  const e = openSjabloon(nieuwSjabloon([]));
  for (const na of [ongedaan(e), herhaal(e), wisBlok(e, 9), verplaatsBlok(e, 0, -1), verplaatsBlok(e, 1, 2), pasBlokAan(kiesBlok(e, 9), (b) => { b.plek.x = 1; }), sleepBlok(e, 5, 5)]) {
    assert.equal(na.concept, e.concept);
    assert.equal(na.eerder.length, 0);
  }
});

test("ongedaan maken gaat hooguit dertig stappen terug, en een nieuwe wijziging wist wat opnieuw kon", () => {
  let e = openSjabloon(nieuwSjabloon([]));
  for (let i = 1; i <= 35; i++) e = pasSjabloonAan(e, () => ({ snelheid: 100 + i }));
  assert.equal(e.eerder.length, 30);
  for (let i = 0; i < 40; i++) e = ongedaan(e);
  assert.equal(e.concept.snelheid, 105);
  assert.equal(e.later.length, 30);
  e = pasSjabloonAan(herhaal(e), () => ({ naam: "Anders" }));
  assert.equal(e.concept.snelheid, 106);
  assert.equal(e.later.length, 0);
});

test("velden van het Sjabloon veranderen raakt de Blokken niet", () => {
  const e = openSjabloon(nieuwSjabloon([]));
  const na = pasSjabloonAan(e, (s) => ({ ...s, naam: "Nieuw", standpunt: undefined }));
  assert.equal(na.concept.naam, "Nieuw");
  assert.equal(na.concept.blokken, e.concept.blokken);
});

test("een Blok aanpassen verandert alleen het gekozen Blok en niet het Sjabloon waarmee je begon", () => {
  const s = nieuwSjabloon([]);
  const oud = structuredClone(s);
  const na = pasBlokAan(kiesBlok(openSjabloon(s), 1), (b) => { b.plek.x = 7; });
  assert.equal(na.concept.blokken[1].plek.x, 7);
  assert.equal(na.concept.blokken[0], s.blokken[0]);
  assert.deepEqual(s, oud);
});

test("een anker zet het gekozen Blok op zijn vaste plek", () => {
  // het Vlak is 1100 bij 200
  const e = openSjabloon(nieuwSjabloon([]));
  const plek = (anker: Parameters<typeof zetAnker>[1]) => zetAnker(e, anker).concept.blokken[0].plek;
  assert.deepEqual(plek("linksonder"), { x: 96, y: 826, breedte: 1100, hoogte: 200 });
  assert.deepEqual(plek("onderin"), { x: 96, y: 826, breedte: 1728, hoogte: 200 });
  assert.deepEqual(plek("rechts"), { x: 1260, y: 96, breedte: 564, hoogte: 888 });
  assert.deepEqual(plek("midden"), { x: 410, y: 440, breedte: 1100, hoogte: 200 });
});

test("een gesleept Blok klikt vast aan title safe en aan een ander Blok, en blijft in beeld", () => {
  // het Vlak ligt op (96, 760), de kop op (140, 790) met breedte 1000
  const e = pakBlok(openSjabloon(nieuwSjabloon([])), 0, "plaats");
  const na = (dx: number, dy: number) => {
    const s = sleepBlok(e, dx, dy);
    return [s.concept.blokken[0].plek.x, s.concept.blokken[0].plek.y, s.sleep!.lijnen];
  };
  assert.deepEqual(na(10, 100.4), [96, 860, { x: 96, y: null }]);
  assert.deepEqual(na(60, 40), [140, 790, { x: 140, y: 790 }]);
  assert.deepEqual(na(300, 300), [396, 880, { x: null, y: null }]);
  assert.deepEqual(na(-500, -900), [0, 0, { x: null, y: null }]);
});

test("aan een hoek trekken houdt de hoek ertegenover op zijn plek", () => {
  // het Vlak: (96, 760), 1100 bij 200
  const trek = (greep: "nw" | "ne" | "sw" | "se", dx: number, dy: number) =>
    sleepBlok(pakBlok(openSjabloon(nieuwSjabloon([])), 0, greep), dx, dy).concept.blokken[0].plek;
  assert.deepEqual(trek("se", 50, 30), { x: 96, y: 760, breedte: 1150, hoogte: 230 });
  assert.deepEqual(trek("nw", 50, 30), { x: 146, y: 790, breedte: 1050, hoogte: 170 });
  assert.deepEqual(trek("sw", 5000, -5000), { x: 1176, y: 760, breedte: 20, hoogte: 10 });
  assert.deepEqual(trek("ne", 5000, -5000), { x: 96, y: 0, breedte: 1824, hoogte: 960 });
});

test("een hele sleep is één stap; vastpakken zonder slepen is er geen", () => {
  const begin = openSjabloon(nieuwSjabloon([]));
  const klik = laatBlokLos(pakBlok(begin, 1, "plaats"));
  assert.equal(klik.gekozen, 1);
  assert.equal(klik.eerder.length, 0);
  const na = laatBlokLos(sleepBlok(sleepBlok(pakBlok(begin, 0, "plaats"), 200, 0), 300, 0));
  assert.equal(na.concept.blokken[0].plek.x, 396);
  assert.equal(na.sleep, null);
  assert.equal(na.eerder.length, 1);
  assert.equal(ongedaan(na).concept, begin.concept);
});

test("wie tijdens een sleep iets anders doet, laat het Blok eerst los", () => {
  const sleep = sleepBlok(pakBlok(openSjabloon(nieuwSjabloon([])), 0, "plaats"), 300, 0);
  const na = wisBlok(sleep, 0);
  assert.equal(na.sleep, null);
  assert.equal(na.eerder.length, 2);
  assert.equal(sleepBlok(na, 900, 0).concept, na.concept);
  assert.equal(ongedaan(na).concept.blokken[0].plek.x, 396);
});
