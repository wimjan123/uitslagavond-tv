// De Videowand-pil en -lade in Regie (#74): `npm test`. Voorbeeldgegevens, geen echte uitslagen.
import { test } from "node:test";
import assert from "node:assert/strict";
import { GEEN_VIDEOWAND, kanStuurPreview, videowandStatus } from "./videowand.ts";
import type { Renderermelding } from "./systeem.ts";
import type { Stand } from "../typen/Stand";
import type { Standpunt } from "../typen/Standpunt";

const melding = (m: Partial<Renderermelding> = {}): Renderermelding => ({ versie: "0.1.0+4a46080", verbonden: [], geweigerd: [], ...m });

const kaartpunt = (letter: string, provincie?: Standpunt["provincie"]) =>
  ({ letter, naam: letter, vast: true, wereld: "Kaart", provincie }) as unknown as Standpunt;

function ps(extra: Partial<Stand> = {}): Stand {
  return {
    uitzendmodus: "ProvincialeStaten",
    standpunten: [kaartpunt("kaart-NL"), kaartpunt("kaart-PV26", "PV26"), { letter: "A", naam: "Totaal", vast: true } as unknown as Standpunt],
    cameraritten: [],
    camera: { standpunt: "A" },
    cijfers: { partijen: [{ sleutel: "glpvda", kort: "GL-PvdA" }], sets: [{ id: "ps-PV26", onderdeel: "PV26" }] },
    kabinet: ["vvd", "d66"],
    klaar: null,
    ...extra,
  } as unknown as Stand;
}

test("de pil staat alleen in Provinciale Staten en kleurt naar de verbonden Videowand-renderer", () => {
  assert.equal(videowandStatus({ ...ps(), uitzendmodus: "TweedeKamer" }, melding()).zichtbaar, false);
  const zonder = videowandStatus(ps(), melding());
  assert.deepEqual([zonder.zichtbaar, zonder.verbonden, zonder.stip], [true, false, "warn"]);
  const met = videowandStatus(ps(), melding({ verbonden: [{ rol: "Videowand", machine: "wand-pc", versie: "x" }] }));
  assert.deepEqual([met.verbonden, met.machines, met.stip], [true, ["wand-pc"], "ok"]);
  const oud = videowandStatus(ps(), melding({ geweigerd: [{ rol: "Videowand", machine: "wand-pc", versie: "oud" }] }));
  assert.equal(oud.stip, "live");
});

test("de samenvatting noemt stand, Provincie en kleurmodus, en het slot volgt de Stand", () => {
  const s = ps({ videowand: { ...GEEN_VIDEOWAND, standpunt: "kaart-PV26", kaartbeeld: { modus: "Partijsterkte", partij: "glpvda", legenda: true, labels: true }, aanraking_vergrendeld: true } });
  const st = videowandStatus(s, melding());
  assert.equal(st.samenvatting, "Kaart · Utrecht · Sterkte GL-PvdA");
  assert.equal(st.vergrendeld, true);
  assert.equal(videowandStatus(ps(), melding()).samenvatting, "Kaart · Heel Nederland · Grootste partij");
  assert.equal(videowandStatus(ps({ videowand: { ...GEEN_VIDEOWAND, stand: "Meerderheid" } }), melding()).samenvatting, "Meerderheid · Kabinet");
  assert.equal(
    videowandStatus(ps({ videowand: { ...GEEN_VIDEOWAND, stand: "Meerderheid", partijen: ["vvd", "d66", "cda"] } }), melding()).samenvatting,
    "Meerderheid · 3 partijen",
  );
});

test("Stuur Preview naar Videowand kan met een Kaart-Standpunt, een Provincie-Graphic, Meerderheid of een Kaartbeeld", () => {
  assert.equal(kanStuurPreview(ps()), false, "niets in Preview");
  assert.equal(kanStuurPreview(ps({ camera: { standpunt: "A", klaar_standpunt: "kaart-PV26" } as Stand["camera"] })), true);
  assert.equal(kanStuurPreview(ps({ camera: { standpunt: "A", klaar_standpunt: "A" } as Stand["camera"] })), false, "een Zaal-Standpunt niet");
  const klaar = (graphic: unknown) => ({ klaar: { graphic, versie: 1 } as unknown as Stand["klaar"] });
  assert.equal(kanStuurPreview(ps(klaar({ sjabloon: "Zetelbalk", set: "ps-PV26" }))), true);
  assert.equal(kanStuurPreview(ps(klaar({ sjabloon: "Coalitiebalk", set: "ek", partijen: [] }))), true);
  assert.equal(kanStuurPreview(ps(klaar({ sjabloon: "Titelkaart", kop: "x", regel: "" }))), false);
  assert.equal(kanStuurPreview(ps({ klaar_kaartbeeld: { modus: "Binnen", legenda: true, labels: true } })), true);
  assert.equal(kanStuurPreview({ ...ps({ camera: { standpunt: "A", klaar_standpunt: "kaart-PV26" } as Stand["camera"] }), uitzendmodus: "TweedeKamer" }), false);
});
