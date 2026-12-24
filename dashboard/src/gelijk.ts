// Snelle structurele gelijkheid zonder JSON.stringify-allocaties.
// Behandelt `undefined` bij objectvelden als gelijk aan ontbrekend (net als JSON.stringify).
export function diepGelijk(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") {
    return typeof a === "number" && typeof b === "number" && Number.isNaN(a) && Number.isNaN(b);
  }
  const aIsArr = Array.isArray(a);
  if (aIsArr !== Array.isArray(b)) return false;
  if (aIsArr) {
    const aa = a as unknown[];
    const bb = b as unknown[];
    const len = aa.length;
    if (len !== bb.length) return false;
    for (let i = 0; i < len; i++) {
      if (!diepGelijk(aa[i], bb[i])) return false;
    }
    return true;
  }
  const oa = a as Record<string, unknown>;
  const ob = b as Record<string, unknown>;
  let aantalA = 0;
  for (const k in oa) {
    const va = oa[k];
    if (va === undefined) continue;
    aantalA++;
    const vb = ob[k];
    if (vb === undefined || !diepGelijk(va, vb)) return false;
  }
  let aantalB = 0;
  for (const k in ob) {
    if (ob[k] !== undefined) aantalB++;
  }
  return aantalA === aantalB;
}
