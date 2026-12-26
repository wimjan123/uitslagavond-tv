"""Het splitsen van de Schil mag geen gaten of dubbel getekende vlakken geven."""

import runpy
import unittest
from pathlib import Path

import numpy as np

splits = runpy.run_path(str(Path(__file__).parents[1] / "pak-heaven.py"))["splits"]


class Schil(unittest.TestCase):
    def test_plafond_en_voorwand_behouden_oppervlak_richting_en_textuur(self):
        grens = {"plafond_y": 1, "voor_z": 1}
        # Een schuine zijde precies door de hoek, en een die beide vlakken kruist.
        for zijde in (2, 3):
            p = np.array([[0, 0, 0], [0, zijde, 0], [0, 0, zijde]], dtype="<f4")
            n = np.tile([1, 0, 0], (3, 1)).astype("<f4")
            d = np.array([[0, 1, 2]], dtype="<u4")
            for schil in (False, True):
                punten, normaal, uv, indices = splits(p, n, p[:, 1:], d, grens, schil)
                a, b, c = punten[indices].transpose(1, 0, 2)
                oppervlak = np.cross(b - a, c - a)[:, 0] / 2
                self.assertTrue((oppervlak > 0).all())
                self.assertAlmostEqual(oppervlak.sum(), zijde**2 / 2 - 1 if schil else 1)
                np.testing.assert_allclose(uv, punten[:, 1:])
                np.testing.assert_allclose(normaal[:, 0], 1)
                binnen = (punten[indices].mean(1)[:, 1:] < 1).all(1)
                self.assertTrue((binnen != schil).all())


if __name__ == "__main__":
    unittest.main()
