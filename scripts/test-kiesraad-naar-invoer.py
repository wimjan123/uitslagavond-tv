# /// script
# requires-python = "==3.13.*"
# dependencies = []
# ///
"""Offline CLI-tests met Kiesraad-EML uit Noord-Brabant (2023) en de EK (2019)."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
CLI = SCRIPTS / "kiesraad-naar-invoer.py"
EML = SCRIPTS / "fixtures" / "kiesraad"


def draai(*argumenten):
    return subprocess.run(
        [sys.executable, CLI, *argumenten], text=True, capture_output=True, check=False,
    )


class KiesraadInvoer(unittest.TestCase):
    def json_uitvoer(self, *argumenten):
        proces = draai(*argumenten)
        self.assertEqual(proces.returncode, 0, proces.stderr)
        return json.loads(proces.stdout)

    def test_ps_archief_uit_resultaat_en_totaaltelling(self):
        bestanden = [EML / "ps-resultaat.xml", EML / "ps-totaaltelling.xml"]
        invoer = self.json_uitvoer("historisch", *bestanden)
        self.assertEqual(invoer, self.json_uitvoer("historisch", *reversed(bestanden)))
        self.assertEqual(invoer["sets"], [{
            "id": "ps2023-PV30", "onderdeel": "PV30", "jaar": 2023,
            "historisch": True, "vergrendeld": True, "soort": "uitslag",
            "label": "Uitslag 2023", "tijd": "2023-03-15",
            "bron": "Kiesraad, open data (CC0)",
            "zetels": {"vvd": 9, "lokaal-brabant": 2, "cu-sgp": 1},
            "stemmen": {"vvd": 154370, "lokaal-brabant": 45723, "cu-sgp": 17372},
        }])
        self.assertTrue(all(p["doet_mee_in"] == [] for p in invoer["partijen"]))
        fout = draai("historisch", bestanden[0])
        self.assertNotEqual(fout.returncode, 0)
        self.assertIn("Resultaat en Totaaltelling zijn beide nodig", fout.stderr)
        self.assertEqual(fout.stdout, "")

    def test_ek_archief_behoudt_zetels_van_osf_onder_de_opnl_sleutel(self):
        invoer = self.json_uitvoer(
            "historisch", EML / "ek-resultaat.xml", EML / "ek-totaaltelling.xml",
        )
        self.assertEqual(invoer["partijen"][0]["sleutel"], "opnl")
        ek, = invoer["sets"]
        self.assertEqual((ek["id"], ek["onderdeel"], ek["jaar"]), ("ek2019", "EersteKamer", 2019))
        self.assertTrue(ek["historisch"] and ek["vergrendeld"])
        self.assertEqual(ek["zetels"], {"opnl": 1})
        self.assertEqual(ek["stemmen"], {"opnl": 13})

    def test_kandidatenlijst_per_onderdeel_met_ek_koppelingen(self):
        invoer = self.json_uitvoer("kandidaten", EML / "ps-kandidaten.xml")
        partijen = {p["sleutel"]: p for p in invoer["partijen"]}
        self.assertEqual(partijen["vvd"]["doet_mee_in"], ["PV30"])
        self.assertEqual(partijen["lokaal-brabant"]["doet_mee_in"], ["PV30"])
        self.assertIs(partijen["lokaal-brabant"]["regionaal"], True)
        self.assertIn("opnl", partijen)
        self.assertEqual(partijen["cu-sgp"]["doet_mee_in"], ["PV30"])
        self.assertEqual(partijen["cu-sgp"]["ek_koppeling"]["PV30"], "cu")
        self.assertIn("cu", partijen)
        self.assertNotIn("sgp", partijen)

    def test_kandidaten_vervangen_alleen_deelname_in_aangeleverde_provincies(self):
        with tempfile.TemporaryDirectory() as mapnaam:
            basis = Path(mapnaam) / "basis.json"
            basis.write_text(json.dumps({"partijen": [
                {"sleutel": "vvd", "naam": "VVD", "kleur": "#123456", "logo": "logos/vvd.png"},
                {"sleutel": "sgp", "naam": "SGP", "doet_mee_in": ["PV29", "PV30"]},
            ]}), encoding="utf-8")
            invoer = self.json_uitvoer("kandidaten", "--basis", basis, EML / "ps-kandidaten.xml")
        deelname = {p["sleutel"]: p["doet_mee_in"] for p in invoer["partijen"]}
        self.assertEqual(deelname["vvd"], ["PV30", "TweedeKamer"])
        self.assertEqual(deelname["sgp"], ["PV29"])
        vvd = next(p for p in invoer["partijen"] if p["sleutel"] == "vvd")
        self.assertEqual((vvd["kleur"], vvd["logo"]), ("#123456", "logos/vvd.png"))

    def test_stemwaarden_configuratie(self):
        waarden = {f"PV{n}": n for n in range(20, 32)}
        with tempfile.TemporaryDirectory() as mapnaam:
            config = Path(mapnaam) / "stemwaarden.json"
            config.write_text(json.dumps({"stemwaarden": waarden}), encoding="utf-8")
            self.assertEqual(self.json_uitvoer("stemwaarden", config), {"stemwaarden": waarden})
            waarden["PV20"] = True
            config.write_text(json.dumps({"stemwaarden": waarden}), encoding="utf-8")
            mislukt = draai("stemwaarden", config)
        self.assertNotEqual(mislukt.returncode, 0)
        self.assertIn("PV20", mislukt.stderr)
        self.assertEqual(mislukt.stdout, "")


if __name__ == "__main__":
    unittest.main()
