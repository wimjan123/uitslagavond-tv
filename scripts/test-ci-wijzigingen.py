"""Unit-tests voor scripts/ci-wijzigingen.py."""

import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch


PAD = Path(__file__).resolve().parent / "ci-wijzigingen.py"
SPEC = importlib.util.spec_from_file_location("ci_wijzigingen", PAD)
MOD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MOD)


class CiWijzigingenTest(unittest.TestCase):
    def test_documentatie_slaat_alle_zware_jobs_over(self):
        for pad in ("README.md", "AGENTS.md", "docs/agents/compute.md", "zaal/README.md"):
            self.assertEqual(MOD.jobs_voor_pad(pad), set(), pad)

    def test_dashboard_wijziging_slaat_rust_en_kaartbestand_over(self):
        self.assertEqual(MOD.jobs_voor_pad("dashboard/src/deck.css"), {"dashboard"})
        self.assertEqual(MOD.jobs_voor_pad("dashboard/package.json"), {"dashboard"})

    def test_dashboard_typen_raakt_ook_rust(self):
        self.assertEqual(MOD.jobs_voor_pad("dashboard/src/typen/Stand.ts"), {"rust", "dashboard"})
        self.assertEqual(MOD.jobs_voor_pad("scripts/controleer-typen.sh"), {"rust"})

    def test_rust_en_assets(self):
        self.assertEqual(MOD.jobs_voor_pad("crates/server/src/lib.rs"), {"rust"})
        self.assertEqual(MOD.jobs_voor_pad("Cargo.lock"), {"rust"})
        self.assertEqual(MOD.jobs_voor_pad("zaal/tweede-kamer.json"), {"rust"})
        self.assertEqual(MOD.jobs_voor_pad("zaal/export.py"), set())
        self.assertEqual(MOD.jobs_voor_pad("assets/kaart-2027.json"), {"rust", "kaartbestand"})
        self.assertEqual(MOD.jobs_voor_pad("scripts/kiesraad-naar-invoer.py"), {"kaartbestand"})

    def test_workflow_wijziging_draait_alles(self):
        self.assertEqual(MOD.jobs_voor_pad(".github/workflows/ci.yml"), {"rust", "dashboard", "kaartbestand"})

    @patch("subprocess.check_output")
    def test_lege_of_eerste_basis(self, diff):
        self.assertEqual(MOD.geraakt(""), {"rust", "dashboard", "kaartbestand"})
        self.assertEqual(MOD.geraakt("0" * 40), {"rust", "dashboard", "kaartbestand"})
        diff.assert_not_called()

    @patch("subprocess.check_output")
    def test_diff_combineert_paden(self, diff):
        diff.return_value = b"dashboard/src/App.tsx\0README.md\0"
        self.assertEqual(MOD.geraakt("abc123"), {"dashboard"})
        self.assertIn("--no-renames", diff.call_args.args[0])


if __name__ == "__main__":
    unittest.main()
