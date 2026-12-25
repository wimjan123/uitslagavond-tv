"""Controleer de keuze van de CI-beeldproeven zonder Rust of Vulkan te starten."""

import unittest
from unittest.mock import patch

from beeldproeven import PROEVEN, draai, groepen, kies, proefsets


class BeeldproevenTest(unittest.TestCase):
    def test_geen_beeldwerk_voor_dashboard_documentatie_of_opslag(self):
        for pad in ("README.md", "zaal/README.md", "dashboard/src/deck.css", "crates/server/src/opslag.rs"):
            self.assertEqual(groepen(pad), set())

    def test_gerichte_keuze(self):
        self.assertEqual(groepen("crates/renderer/src/kabinetsteller.rs"), {"kabinet"})
        self.assertEqual(groepen("crates/gedeeld/src/coalitie.rs"), {"coalitie"})
        self.assertEqual(groepen("crates/renderer/assets/fonts/nieuw.ttf"), {"tekst"})
        self.assertEqual(groepen("scripts/renderer-beeld.sh"), {"keten"})
        self.assertIn("kaart", groepen("assets/kaart-2027.json"))
        self.assertIn("kaart", groepen("crates/renderer/src/kaart/achtergrond.wesl"))
        self.assertTrue(groepen("crates/renderer/src/nieuw.rs"))

    @patch("subprocess.check_output")
    def test_verplaatsing_en_meerdere_onderdelen(self, diff):
        diff.return_value = (b"crates/renderer/src/kaart/bijschrift.rs\0docs/oud bestand\n.rs\0"
                             b"crates/gedeeld/src/zetelbalk.rs\0")
        self.assertEqual(kies("abc123"), {"kaart", "labels", "zetels"})
        self.assertIn("--no-renames", diff.call_args.args[0])
        diff.return_value = b""
        self.assertEqual(kies("abc123"), set())

    def test_eerste_push(self):
        self.assertEqual(kies("0" * 40), set(PROEVEN) | {"keten"})

    def test_ontbrekende_proef_blokkeert(self):
        with self.assertRaises(SystemExit):
            proefsets(["kaart"], ["proef_kaart::een_provinciezoom"], False)

    def test_gedeelde_proef_een_keer(self):
        namen = sorted(set(PROEVEN["stijl"] + PROEVEN["tekst"]))
        self.assertEqual(proefsets(["stijl", "tekst", "keten"], namen, False), [namen])

    def test_release_ook_nieuwe_modules_en_alleen_met_model_de_zaal(self):
        gewoon = ["proef_beeld::voorbeeld", "proef_kaart::zoom", "proef_nieuw::extra"]
        met_zaal = ["proef_gpu::zaal", "proef_kaart::overvloeien_van_de_echte_eerste_kamerzaal",
                    "proef_provincie::proef_provincie_de_zetelbalk_van_de_eerste_kamer"]
        for zaal, verwacht in [(False, gewoon), (True, gewoon + met_zaal)]:
            sets = proefsets(["volledig"], gewoon + met_zaal, zaal)
            self.assertCountEqual([naam for groep in sets for naam in groep], verwacht)

    @patch("subprocess.run")
    def test_keten_bouwt_server_en_renderer_apart(self, run):
        draai(["keten"], release=False)
        opdrachten = [call.args[0] for call in run.call_args_list]
        self.assertEqual(opdrachten[0], ["cargo", "build", "--locked", "-p", "server"])
        self.assertEqual(opdrachten[1], ["cargo", "build", "--locked", "-p", "renderer"])
        self.assertEqual(opdrachten[2][0], "scripts/renderer-beeld.sh")


if __name__ == "__main__":
    unittest.main()
