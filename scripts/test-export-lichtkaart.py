# /// script
# requires-python = "==3.13.*"
# dependencies = ["numpy==2.3.5"]
# ///
"""Controleer bit-exacte RGB9E5-codering, geheugengebruik en voorbeeldverkleining van zaal/lichtkaart.py."""

from pathlib import Path
import sys
import tempfile
import tracemalloc
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "zaal"))
from lichtkaart import encodeer_rgb9e5, schrijf_lichtkaart, verklein_voorbeeld  # noqa: E402


def referentie_float64(rgb):
    """Oorspronkelijke float64-referentie uit zaal/export.py."""
    rgb = np.clip(np.nan_to_num(rgb.astype(np.float64)), 0, 65408.0)
    mx = rgb.max(-1)
    exp = np.maximum(-16, np.floor(np.log2(np.maximum(mx, 1e-30)))) + 1 + 15
    exp = np.clip(exp, 0, 31)
    schaal = 2.0 ** (exp - 15 - 9)
    m = np.floor(mx / schaal + 0.5)
    exp = np.where(m == 512, exp + 1, exp)
    schaal = 2.0 ** (exp - 15 - 9)
    q = np.clip(np.floor(rgb / schaal[..., None] + 0.5), 0, 511).astype(np.uint32)
    return q[..., 0] | (q[..., 1] << 9) | (q[..., 2] << 18) | (exp.astype(np.uint32) << 27)


class ExportLichtkaartTest(unittest.TestCase):
    def test_float32_codering_is_bit_identiek_aan_float64(self):
        rng = np.random.default_rng(2027)
        willekeurig = (10.0 ** rng.uniform(-7.0, 5.0, size=(200_000, 3))).astype(np.float32)
        randgevallen = np.array([
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 1.0],
            [np.nan, np.inf, -np.inf],
            [65408.0, 65408.0, 65408.0],
            [1e-35, 1e-20, 1e-10],
            [0.5, 1.0, 2.0],
            [511.5 / 512.0, 0.25, 0.0],
            [1023.0 / 1024.0, 1023.0 / 1024.0, 1023.0 / 1024.0],
        ], dtype=np.float32)
        test = np.concatenate([willekeurig, randgevallen], axis=0)
        np.testing.assert_array_equal(encodeer_rgb9e5(test), referentie_float64(test))

    def test_strooksgewijs_schrijven_levert_exact_hetzelfde_bestand_op(self):
        rng = np.random.default_rng(99)
        rgb = (rng.random((530, 64, 3), dtype=np.float32) * 15.0)
        verwacht = (
            b"LK95"
            + np.array([64, 530], "<u4").tobytes()
            + referentie_float64(rgb).astype("<u4").tobytes()
        )
        with tempfile.TemporaryDirectory() as map_:
            pad = Path(map_) / "lichtkaart.bin"
            grootte = schrijf_lichtkaart(pad, rgb, blok_rijen=128)
            self.assertEqual(grootte, len(verwacht))
            self.assertEqual(pad.read_bytes(), verwacht)

    def test_strooksgewijs_schrijven_bespaart_tijdelijk_geheugen(self):
        rng = np.random.default_rng(7)
        rgb = (rng.random((1024, 1024, 3), dtype=np.float32) * 10.0)
        with tempfile.TemporaryDirectory() as map_:
            pad = Path(map_) / "kaart.bin"
            tracemalloc.start()
            schrijf_lichtkaart(pad, rgb, blok_rijen=128)
            _, piek_nieuw = tracemalloc.get_traced_memory()
            tracemalloc.stop()

            tracemalloc.start()
            _ = referentie_float64(rgb)
            _, piek_oud = tracemalloc.get_traced_memory()
            tracemalloc.stop()

            self.assertLess(piek_nieuw, piek_oud / 5, f"nieuw={piek_nieuw} vs oud={piek_oud}")

    def test_verklein_voorbeeld_schaalt_netjes_naar_max_px(self):
        groot = np.ones((4096, 4096, 3), dtype=np.float32) * 0.5
        klein = verklein_voorbeeld(groot, max_px=2048)
        self.assertEqual(klein.shape, (2048, 2048, 3))
        self.assertEqual(klein.dtype, np.float32)
        self.assertAlmostEqual(float(klein.mean()), 0.5, places=6)

        al_klein = np.zeros((1024, 1024, 3), dtype=np.float32)
        self.assertIs(verklein_voorbeeld(al_klein, max_px=2048), al_klein)

        oneven = np.zeros((300, 300, 3), dtype=np.float32)
        self.assertEqual(verklein_voorbeeld(oneven, max_px=200).shape, (150, 150, 3))


if __name__ == "__main__":
    unittest.main()
