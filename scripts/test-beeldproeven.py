"""Controleer de keuze van de beeldproeven zonder Rust of Vulkan te starten."""

import re
import unittest
from pathlib import Path
from unittest.mock import patch

from beeldproeven import APART, PROEVEN, ZAAL, draai, groepen, kies, proefsets

BRON = Path(__file__).resolve().parents[1] / "crates/renderer/src"


def uitgezette_proeven():
    """De naam van elke test met `#[ignore]` in de Renderer, zoals `cargo test -- --list` hem geeft."""
    namen = []
    for bestand in BRON.rglob("*.rs"):
        tekst = bestand.read_text(encoding="utf-8")
        delen = bestand.relative_to(BRON).with_suffix("").parts
        module = ["tests"] if delen[0] == "bin" else [d for d in delen if d != "mod"]
        for naam in re.findall(r"#\[ignore[^\]]*\]\s*(?:pub )?fn (\w+)", tekst):
            namen.append("::".join([*module, naam]))
    return namen


class BeeldproevenTest(unittest.TestCase):
    def test_geen_beeldwerk_voor_dashboard_documentatie_of_opslag(self):
        for pad in ("README.md", "zaal/README.md", "dashboard/src/deck.css", "crates/server/src/opslag.rs"):
            self.assertEqual(groepen(pad), set())

    def test_gerichte_keuze(self):
        r = "crates/renderer/"
        for pad, verwacht in {
            r + "src/layout2d/kabinetsteller.rs": {"sjablonen"},
            "crates/gedeeld/src/coalitie.rs": {"sjablonen"},
            r + "assets/fonts/nieuw.ttf": {"tekst", "sjablonen"},
            "scripts/renderer-beeld.sh": {"keten"},
            r + "src/uitzending.rs": {"zaal", "keten"},
            r + "src/kwaliteit.rs": {"zaal", "keten"},
            r + "src/main.rs": {"zaal", "keten"},
            r + "src/samenstelling/tests.rs": {"stijl", "tekst", "sjablonen", "kaart", "zaal", "keten"},
            r + "src/opname.rs": {"zaal", "keten"},
            r + "src/ar/vlucht.rs": {"ar"},
            r + "src/bin/studio.rs": {"ar"},
            r + "shaders/studio_land.slang": {"ar"},
            r + "src/kaart/studio.rs": {"kaart", "labels"},
            r + "shaders/kaart_land.slang": {"kaart", "labels"},
            r + "shaders/looks/zaal.slang": {"zaal"},
            r + "shaders/glasplaten.slang": {"stijl"},
            r + "src/zaal/tests.rs": {"zaal"},
            r + "proef/reeks.py": set(),
            "zaal/pak-heaven.py": set(),
        }.items():
            self.assertEqual(groepen(pad), verwacht, pad)
        self.assertIn("kaart", groepen("assets/kaart-2027.json"))
        self.assertIn("keten", groepen(r + "src/app.rs"))
        self.assertTrue(groepen(r + "src/nieuw.rs"))

    def test_elke_groep_wijst_naar_bestaande_proeven(self):
        proeven = uitgezette_proeven()
        self.assertTrue(proeven)
        for prefix in {p for groep in PROEVEN.values() for p in groep} | set(APART):
            self.assertTrue([n for n in proeven if n.startswith(prefix)], prefix)

    def test_volledig_draait_alles_behalve_metingen_en_kijkbeelden(self):
        proeven = uitgezette_proeven()
        gekozen = {n for deel in proefsets(["volledig"], proeven, "zaal") for n in deel}
        self.assertEqual({n for n in proeven if n not in gekozen}, {n for n in proeven if n.startswith(APART)})
        for module in ("graphic::proef::", "kaart::proef::gpu::", "tests::"):
            self.assertTrue([n for n in gekozen if n.startswith(module)], module)

    @patch("subprocess.check_output")
    def test_verplaatsing_en_meerdere_onderdelen(self, diff):
        diff.return_value = (b"crates/renderer/src/kaart/bijschrift.rs\0docs/oud bestand\n.rs\0"
                             b"crates/gedeeld/src/zetelbalk.rs\0")
        self.assertEqual(kies("abc123"), {"kaart", "labels", "sjablonen"})
        self.assertIn("--no-renames", diff.call_args.args[0])
        diff.return_value = b""
        self.assertEqual(kies("abc123"), set())

    def test_eerste_push(self):
        self.assertEqual(kies("0" * 40), {"volledig"})

    def test_ontbrekende_proef_blokkeert(self):
        with self.assertRaises(SystemExit):
            proefsets(["kaart"], PROEVEN["kaart"][:1], False)

    def test_gedeelde_proef_een_keer(self):
        namen = sorted(set(PROEVEN["stijl"] + PROEVEN["tekst"]))
        self.assertEqual(proefsets(["stijl", "tekst", "keten"], namen, False), [namen])

    def test_zaalproeven_alleen_met_model(self):
        self.assertEqual(proefsets(["zaal"], list(ZAAL), None), [])
        self.assertEqual(proefsets(["zaal"], list(ZAAL), "zaal"), [sorted(ZAAL)])

    def test_release_ook_nieuwe_modules_en_alleen_met_model_de_zaal(self):
        gewoon = ["graphic::proef::voorbeeld", "kaart::proef::gpu::zoom", "nieuw::extra", "tests::studio"]
        met_zaal = [naam + "_x" for naam in ZAAL]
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
