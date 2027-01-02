"""De afwerking geldt ook voor glas. Zonder afwerking blijven de standaardwaarden van de engine gelden."""

import runpy
import unittest
from pathlib import Path

Pakket = runpy.run_path(str(Path(__file__).parents[1] / "pak-heaven.py"))["Pakket"]


class Glas(unittest.TestCase):
    def test_alleen_het_glas_van_de_tribune_krijgt_de_aangepaste_weerspiegeling(self):
        # Materialen zonder texturen hebben geen glTF-buffer nodig.
        pakket = Pakket.__new__(Pakket)
        pakket.profiel = {
            "materialen": {
                "bekleding": [],
                "afwerking": {"tribune": {"kleur": [0.5, 0.75, 1], "ruwheid": 0.03, "glans": 0.25}},
            }
        }
        glas = {
            "extensions": {"KHR_materials_transmission": {"transmissionFactor": 1}},
            "pbrMetallicRoughness": {"baseColorFactor": [0.75, 1, 1, 0.25]},
        }
        dak = pakket.materiaal(dict(glas, name="dak"))
        self.assertEqual(dak["values"], {"tint": [0.75, 1, 1]})
        pakket.profiel["materialen"]["emissie"] = {"dak": [0.8, 1.0, 1.2]}
        melkglas = pakket.materiaal(dict(glas, name="dak"))
        self.assertEqual(melkglas["values"]["glow"], [0.8, 1.0, 1.2])
        plaat = pakket.materiaal(dict(glas, name="tribune"))
        self.assertTrue(plaat["clear"])
        self.assertEqual(plaat["values"], {"tint": [0.375, 0.75, 1], "rough": [0.03], "facing": [0.02]})
