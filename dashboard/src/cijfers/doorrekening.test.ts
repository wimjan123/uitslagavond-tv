import { test } from "node:test";
import assert from "node:assert/strict";
import { doorrekeningMelding, provincialeDoorrekenbron } from "./onderdelen.ts";
import type { Cijfers } from "../typen/Cijfers";

const cijfers: Cijfers = {
  verkiezing: null,
  partijen: [],
  sets: [],
  vergelijk_met: null,
  laatste_invoer: null,
  doorrekening: {
    bronnen: { PV20: { set: "exit", soort: "exitpoll" } },
    ontbrekend: { PV21: "Geen actuele bron", PV22: "40 van 43 zetels ingevoerd" },
    stemwaarden: { PV20: 140 },
  },
};

test("Doorrekening meldt ontbrekende provincies en gebruikt de bronkeuze van de server", () => {
  assert.equal(doorrekeningMelding(cijfers), "Nog 2 provincies zonder cijfers");
  assert.deepEqual(provincialeDoorrekenbron(cijfers, "PV20"), { naam: "Exitpoll", set: "exit" });
  assert.deepEqual(provincialeDoorrekenbron(cijfers, "PV22"), {
    naam: "40 van 43 zetels ingevoerd", set: undefined,
  });
});
