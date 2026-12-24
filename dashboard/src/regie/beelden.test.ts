import { test } from "node:test";
import assert from "node:assert/strict";
import { Beeldstroom } from "./beelden.ts";

test("loopt het ontcijferen achter, dan telt alleen het nieuwste beeld", async () => {
  const klaar: (() => void)[] = [];
  const getekend: string[] = [];
  const stroom = new Beeldstroom((jpeg) => new Promise((ok) => klaar.push(() => void jpeg.text().then((naam) => ok({ naam, close() {} } as unknown as ImageBitmap)))));
  const stop = stroom.volg("Ether", (b) => getekend.push((b as unknown as { naam: string }).naam));
  for (const naam of ["1", "2", "3", "4"]) stroom.neem("Ether", new Blob([naam]));
  const rust = () => new Promise((r) => setTimeout(r, 5));
  assert.equal(klaar.length, 1, "één tegelijk");
  klaar.shift()!();
  await rust();
  klaar.shift()!();
  await rust();
  assert.deepEqual(getekend, ["1", "4"]);
  assert.equal(klaar.length, 0);
  stop();
  stroom.neem("Ether", new Blob(["5"]));
  assert.equal(klaar.length, 0, "zonder kijker wordt er niets ontcijferd");
  stroom.volg("Ether", (b) => getekend.push((b as unknown as { naam: string }).naam));
  klaar.shift()!();
  await rust();
  assert.deepEqual(getekend, ["1", "4", "5"], "een nieuwe kijker begint met het laatste beeld");
});

test("in een verborgen tabblad wordt er pas weer ontcijferd zodra het zichtbaar wordt", async () => {
  const luisteraars = new Map<string, () => void>();
  const origDoc = globalThis.document;
  const nepDoc = {
    visibilityState: "hidden",
    addEventListener(type: string, fn: () => void) { luisteraars.set(type, fn); },
    removeEventListener(type: string) { luisteraars.delete(type); },
  };
  Object.defineProperty(globalThis, "document", { value: nepDoc, configurable: true });
  try {
    const getekend: string[] = [];
    const stroom = new Beeldstroom(async (jpeg) => ({ naam: await jpeg.text(), close() {} }) as unknown as ImageBitmap);
    const stop = stroom.volg("Voorbeeld", (b) => getekend.push((b as unknown as { naam: string }).naam));
    stroom.neem("Voorbeeld", new Blob(["a"]));
    stroom.neem("Voorbeeld", new Blob(["b"]));
    stroom.neem("Voorbeeld", new Blob(["c"]));
    await new Promise((r) => setTimeout(r, 10));
    assert.deepEqual(getekend, [], "verborgen tab ontcijfert niets");
    nepDoc.visibilityState = "visible";
    luisteraars.get("visibilitychange")?.();
    await new Promise((r) => setTimeout(r, 10));
    assert.deepEqual(getekend, ["c"], "bij terugkomst wordt alleen het nieuwste beeld getekend");
    stop();
    assert.equal(luisteraars.has("visibilitychange"), false, "luisteraar wordt opgeruimd");
  } finally {
    Object.defineProperty(globalThis, "document", { value: origDoc, configurable: true });
  }
});
