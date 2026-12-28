"""Het manifest noemt alles wat op elke machine gelijk moet zijn, en niet wat de engine per machine zelf maakt."""

import hashlib
import json
import runpy
import tempfile
import unittest
from pathlib import Path

schrijf_manifest = runpy.run_path(str(Path(__file__).parents[1] / "pak-heaven.py"))["schrijf_manifest"]


class Manifest(unittest.TestCase):
    def test_elk_bestand_behalve_wat_de_engine_zelf_maakt(self):
        with tempfile.TemporaryDirectory() as map_:
            doel = Path(map_)
            for naam in ("zaal.json", "zaal.heav", "raw/vorm0.heav", "baked/vorm0.mesh"):
                (doel / naam).parent.mkdir(exist_ok=True)
                (doel / naam).write_text(naam)
            schrijf_manifest(doel)
            bestanden = json.loads((doel / "manifest.json").read_text())["bestanden"]
            self.assertEqual(sorted(bestanden), ["raw/vorm0.heav", "zaal.heav", "zaal.json"])
            self.assertEqual(bestanden["zaal.json"], hashlib.sha256(b"zaal.json").hexdigest())


if __name__ == "__main__":
    unittest.main()
