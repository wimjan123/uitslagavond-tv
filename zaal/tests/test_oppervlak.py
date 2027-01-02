"""Het zaalprofiel bepaalt de extra reflectielagen, ook bij eigen materiaalnamen."""

import runpy
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

pak = runpy.run_path(str(Path(__file__).parents[1] / "pak-heaven.py"))
Pakket = pak["Pakket"]


class Oppervlak(unittest.TestCase):
    def setUp(self):
        self.pakket = Pakket.__new__(Pakket)
        self.pakket.profiel = {
            "materialen": {
                "bekleding": [],
                "afwerking": {
                    "bank_*": {"lak": 0.3, "nerfvariatie": 0.1},
                    "bank_rug": {"vezels": 0.15},
                    "lamp": {"opaalglas": True},
                },
            }
        }

    def test_exacte_naam_vervangt_voorvoegsel_zonder_andere_materialen_te_veranderen(self):
        for naam, verwacht in [
            ("bank_rand", {"lak": [0.3], "nerfvariatie": [0.1]}),
            ("bank_rug", {"vezels": [0.15]}),
            ("lamp", {"opaal": [1]}),
            ("vloer", {}),
        ]:
            with self.subTest(naam=naam):
                waarden = self.pakket.materiaal({"name": naam})["values"]
                self.assertEqual({k: waarden[k] for k in ("lak", "vezels", "opaal", "nerfvariatie") if k in waarden}, verwacht)

    def test_lagen_buiten_het_bereik_worden_geweigerd(self):
        for laag, waarde in (("lak", 1.1), ("vezels", -0.1), ("nerfvariatie", 1.001)):
            self.pakket.profiel["materialen"]["afwerking"]["verf"] = {laag: waarde}
            with self.assertRaisesRegex(ValueError, laag):
                self.pakket.materiaal({"name": "verf"})

    def test_stiksel_behoudt_het_contrast_zonder_de_kleur_van_het_leer(self):
        draad = Image.new("RGBA", (4, 1), (12, 30, 96, 255))
        draad.putpixel((0, 0), (6, 15, 48, 255))
        grijs = pak["stiksel"](draad)
        self.assertEqual(grijs.getpixel((1, 0)), (204, 204, 204, 255))
        r, g, b, _ = grijs.getpixel((0, 0))
        self.assertEqual((r, g), (b, b))
        self.assertTrue(0 < r < 204)

    def test_opdruk_volgt_de_gebogen_rug_en_behoudt_het_scherpstelpunt(self):
        p = self.pakket
        p.profiel["materialen"].update(stoelwapen="kroon", bekleding=["leer"])
        p.g = {
            "materials": [{"name": "leer"}, {"name": "kroon"}],
            "meshes": [{"primitives": [
                {"material": 0},
                {"material": 1, "attributes": {"POSITION": 0, "TEXCOORD_0": 1}},
            ]}],
        }
        xyz = np.array([[-0.3, 0.7, -0.05], [-0.3, 0.7, 0.05], [-0.32, 0.9, -0.05],
                        [-0.32, 0.9, 0.05], [-0.34, 0.8, 0]])
        uv = np.array([[1, 1], [0, 1], [1, 0], [0, 0], [0.5, 0.5]])
        p.lees = [xyz, uv].__getitem__
        punt, druk = p.wapen(0)
        np.testing.assert_allclose(punt, [-0.32, 0.8, 0])
        np.testing.assert_allclose(xyz[:, 1:] @ druk[:2] + druk[2], uv, atol=1e-6)
        # Een logo met een afwijkende UV-indeling houdt zijn eigen geometrie.
        uv[-1] = [0.8, 0.1]
        self.assertEqual(p.wapen(0), (punt, None))
