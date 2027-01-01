"""Het zaalprofiel bepaalt de extra reflectielagen, ook bij eigen materiaalnamen."""

import runpy
import unittest
from pathlib import Path

Pakket = runpy.run_path(str(Path(__file__).parents[1] / "pak-heaven.py"))["Pakket"]


class Oppervlak(unittest.TestCase):
    def setUp(self):
        self.pakket = Pakket.__new__(Pakket)
        self.pakket.profiel = {
            "materialen": {
                "bekleding": [],
                "afwerking": {
                    "bank_*": {"lak": 0.3},
                    "bank_rug": {"vezels": 0.15},
                    "lamp": {"opaalglas": True},
                },
            }
        }

    def test_exacte_naam_vervangt_voorvoegsel_zonder_andere_materialen_te_veranderen(self):
        for naam, verwacht in [
            ("bank_rand", {"lak": [0.3]}),
            ("bank_rug", {"vezels": [0.15]}),
            ("lamp", {"opaal": [1]}),
            ("vloer", {}),
        ]:
            with self.subTest(naam=naam):
                waarden = self.pakket.materiaal({"name": naam})["values"]
                self.assertEqual({k: waarden[k] for k in ("lak", "vezels", "opaal") if k in waarden}, verwacht)

    def test_lagen_buiten_het_bereik_worden_geweigerd(self):
        for laag, waarde in (("lak", 1.1), ("vezels", -0.1)):
            self.pakket.profiel["materialen"]["afwerking"]["verf"] = {laag: waarde}
            with self.assertRaisesRegex(ValueError, laag):
                self.pakket.materiaal({"name": "verf"})
