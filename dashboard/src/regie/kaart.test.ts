import { test } from "node:test";
import { equal } from "node:assert/strict";
import {
  kaartbeeldCompleet,
  kaartbeeldNaam,
  middelsteLaag,
  nieuweWereldwissel,
  provincieVan,
  takeWordtFade,
  wereldVan,
} from "./kaart.ts";
import { etherIsLeeg } from "./uitzendmodus.ts";
import type { Stand } from "../typen/Stand";

const stand = (live: string, overgang: "Bewegen" | "Overvloeien" | "Knippen" | null = null) =>
  ({
    standpunten: [
      { letter: "A", naam: "Totaal", vast: true, stand: {} },
      { letter: "kaart-NL", naam: "Nederland", vast: true, wereld: "Kaart", stand: {} },
      { letter: "kaart-PV26", naam: "Utrecht", vast: true, wereld: "Kaart", provincie: "PV26", stand: {} },
    ],
    cameraritten: [{ letter: "Q", naam: "Rit", wereld: "Zaal" }],
    camera: { standpunt: live, overgang },
  }) as unknown as Pick<Stand, "standpunten" | "cameraritten" | "camera">;

test("een Standpunt zonder wereld is de Zaal, Kaart-Standpunten zijn de Kaart", () => {
  const s = stand("A");
  equal(wereldVan(s, "A"), "Zaal");
  equal(wereldVan(s, "Q"), "Zaal");
  equal(wereldVan(s, "kaart-PV26"), "Kaart");
  equal(wereldVan(stand("kaart-NL"), "blijf"), "Kaart", "blijf volgt Live");
  equal(provincieVan(s, "kaart-PV26"), "PV26");
  equal(provincieVan(s, "kaart-NL"), null);
});

test("de middelste laagchip wisselt tussen Stoelen en Kaartbeeld", () => {
  equal(middelsteLaag(stand("A"), "A"), "Stoelen");
  equal(middelsteLaag(stand("A"), "kaart-NL"), "Kaartbeeld");
  equal(middelsteLaag(stand("kaart-NL"), undefined), "Kaartbeeld");
});

test("Take meldt Fade bij een wereldwissel op Bewegen, niet bij Knippen of binnen een wereld", () => {
  equal(takeWordtFade(stand("A"), "kaart-PV26"), true);
  equal(takeWordtFade(stand("A", "Bewegen"), "kaart-NL"), true);
  equal(takeWordtFade(stand("kaart-NL"), "A"), true);
  equal(takeWordtFade(stand("A", "Knippen"), "kaart-NL"), false);
  equal(takeWordtFade(stand("A", "Overvloeien"), "kaart-NL"), false);
  equal(takeWordtFade(stand("kaart-NL"), "kaart-PV26"), false);
  equal(takeWordtFade(stand("A"), "blijf"), false);
  equal(takeWordtFade(stand("A"), null), false);
});

test("alleen een nieuwere wereldwissel na de eerste Stand toont de melding", () => {
  equal(nieuweWereldwissel(undefined, 5), false);
  equal(nieuweWereldwissel(5, 5), false);
  equal(nieuweWereldwissel(5, 9), true);
});

test("een Kaartbeeld heeft een naam en Sterkte en Winst vragen een Partij", () => {
  const partijen = [{ sleutel: "gl", kort: "GL-PvdA" }];
  equal(kaartbeeldNaam({ modus: "GrootstePartij", legenda: true, labels: true }, partijen), "Grootste partij");
  equal(kaartbeeldNaam({ modus: "Partijsterkte", partij: "gl", legenda: true, labels: true }, partijen), "Sterkte GL-PvdA");
  equal(
    kaartbeeldNaam({ modus: "WinstEnVerlies", partij: "gl", vergelijk_jaar: 2019, legenda: true, labels: true }, partijen),
    "Winst en verlies GL-PvdA sinds 2019",
  );
  equal(kaartbeeldNaam({ modus: "Binnen", label: " Uitslagen ", legenda: true, labels: true }, partijen), "Uitslagen");
  equal(kaartbeeldCompleet({ modus: "Partijsterkte", legenda: true, labels: true }), false);
  equal(kaartbeeldCompleet({ modus: "Binnen", legenda: true, labels: true }), true);
});

test("een Kaartbeeld in de Ether blokkeert de Uitzendmodus", () => {
  equal(etherIsLeeg({ ether: null, stoelkleuren: [], ether_kaartbeeld: { modus: "Binnen", legenda: true, labels: true } }), false);
});
