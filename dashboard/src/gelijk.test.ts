import { test } from "node:test";
import assert from "node:assert/strict";
import { diepGelijk } from "./gelijk.ts";

test("diepGelijk vergelijkt primitieven, arrays en objecten zoals JSON.stringify", () => {
  const gedeeld = { x: 1 };
  assert.equal(diepGelijk(gedeeld, gedeeld), true);
  assert.equal(diepGelijk(null, null), true);
  assert.equal(diepGelijk(null, undefined), false);
  assert.equal(diepGelijk(1, 1), true);
  assert.equal(diepGelijk(1, "1"), false);
  assert.equal(diepGelijk([1, { a: 2 }], [1, { a: 2 }]), true);
  assert.equal(diepGelijk([1, 2], [1, 2, 3]), false);
  assert.equal(diepGelijk({ a: 1, b: undefined }, { a: 1 }), true);
  assert.equal(diepGelijk({ a: 1 }, { a: 1, b: undefined }), true);
  assert.equal(diepGelijk({ a: 1 }, { a: 1, b: null }), false);
  assert.equal(diepGelijk({ a: 1 }, [1]), false);
  assert.equal(diepGelijk(NaN, NaN), true);
});
