// Benadering op basis van lineair RGB. De opgeslagen partijkleur verandert nooit.
const matrices = {
  Normaal: [
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
  ],
  Roodzwak: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  Groenzwak: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
  Blauwzwak: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.3039],
  ],
  Grijs: Array(3).fill([0.2126, 0.7152, 0.0722]) as number[][],
};
export type Zicht = keyof typeof matrices;
export const zichten = Object.keys(matrices) as Zicht[];
function lineair(kleur: string) {
  return [1, 3, 5].map((i) => {
    const v = parseInt(kleur.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
}
export function proef(kleur: string, zicht: Zicht) {
  const invoer = lineair(kleur);
  return (
    "#" +
    matrices[zicht]
      .map((rij) => {
        const v = Math.max(
          0,
          Math.min(
            1,
            rij.reduce((a, b, i) => a + b * invoer[i], 0),
          ),
        );
        return Math.round(255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055))
          .toString(16)
          .padStart(2, "0");
      })
      .join("")
  );
}
export function contrast(a: string, b: string) {
  const licht = (k: string) => lineair(k).reduce((som, v, i) => som + v * [0.2126, 0.7152, 0.0722][i], 0.05);
  const c = licht(a) / licht(b);
  return Math.max(c, 1 / c);
}
export function verwisselbaar(a: string, b: string) {
  return Math.hypot(...[1, 3, 5].map((i) => parseInt(a.slice(i, i + 2), 16) - parseInt(b.slice(i, i + 2), 16))) < 38;
}
