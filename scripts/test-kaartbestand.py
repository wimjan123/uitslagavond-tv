# /// script
# requires-python = "==3.13.*"
# dependencies = ["shapely==2.1.2", "numpy==2.3.5"]
# ///
import json
from pathlib import Path
import re
import unittest

import shapely
from shapely.geometry import MultiPolygon, Point, Polygon


KAARTBESTAND = Path(__file__).resolve().parents[1] / "assets" / "kaart-2027.json"


def detail(gebied):
    polygonen = [polygoon["ringen"] for polygoon in gebied["polygonen"]]
    return MultiPolygon([Polygon(buitenring, gaten) for buitenring, *gaten in polygonen])


def svg_ringen(gebied):
    pad = gebied["svg_pad"]
    delen = re.findall(r"M([^MZ]+)Z", pad)
    if not delen or "".join(f"M{deel}Z" for deel in delen) != pad:
        raise ValueError(f"Ongeldig SVG-pad voor {gebied['code']}")
    ringen = []
    for deel in delen:
        punten = [tuple(map(float, punt.split(","))) for punt in deel.split()]
        ringen.append([(x, -y) for x, y in punten])
    return ringen


def svg_geometrie(ringen):
    # Het pad schrijft per polygoon eerst de buitenring en dan alle gaten.
    polygonen = []
    for ring in ringen:
        if shapely.is_ccw(Polygon(ring).exterior):
            polygonen.append([ring])
        else:
            polygonen[-1].append(ring)
    return MultiPolygon([Polygon(buitenring, gaten) for buitenring, *gaten in polygonen])


class KaartbestandTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.kaart = json.loads(KAARTBESTAND.read_bytes())
        cls.gemeenten = cls.kaart["gemeenten"]
        cls.provincies = cls.kaart["provincies"]

    def test_officiele_indeling_2027(self):
        self.assertEqual(self.kaart["versie"], 1)
        self.assertEqual(self.kaart["jaar"], 2027)
        self.assertEqual(self.kaart["crs"], "EPSG:28992")
        self.assertEqual(self.kaart["bron"]["licentie"], "CC BY 4.0")

        gemeentecodes = [gemeente["code"] for gemeente in self.gemeenten]
        provinciecodes = [provincie["code"] for provincie in self.provincies]
        self.assertEqual(len(gemeentecodes), 341)
        self.assertEqual(gemeentecodes, sorted(set(gemeentecodes)))
        self.assertTrue(all(re.fullmatch(r"GM[0-9]{4}", code) for code in gemeentecodes))
        self.assertEqual(provinciecodes, [f"PV{nummer}" for nummer in range(20, 32)])
        self.assertEqual({gemeente["provincie"] for gemeente in self.gemeenten}, set(provinciecodes))
        self.assertNotIn("GM1696", gemeentecodes)
        self.assertNotIn("Wijdemeren", {gemeente["naam"] for gemeente in self.gemeenten})

        hilversum = next(gemeente for gemeente in self.gemeenten if gemeente["code"] == "GM0402")
        self.assertEqual((hilversum["naam"], hilversum["provincie"]), ("Hilversum", "PV27"))
        # Centrum Hilversum en centrum Loosdrecht (voorheen Wijdemeren).
        for punt in [(140000, 471000), (134500, 469500)]:
            self.assertTrue(detail(hilversum).contains(Point(punt)), punt)

    def test_rd_bbox_labelpunten_en_aansluitende_provincies(self):
        geometrie = {gebied["code"]: detail(gebied) for gebied in self.gemeenten + self.provincies}
        for gebied in self.gemeenten + self.provincies:
            with self.subTest(code=gebied["code"]):
                vorm = geometrie[gebied["code"]]
                self.assertTrue(vorm.is_valid and not vorm.is_empty)
                self.assertEqual(gebied["bbox"], list(vorm.bounds))
                self.assertTrue(vorm.contains(Point(gebied["labelpunt"])))

        gemeenten = [geometrie[gemeente["code"]] for gemeente in self.gemeenten]
        self.assertTrue(shapely.coverage_is_valid(gemeenten))
        for provincie in self.provincies:
            code = provincie["code"]
            provinciegemeenten = [geometrie[g["code"]] for g in self.gemeenten if g["provincie"] == code]
            self.assertTrue(shapely.coverage_union_all(provinciegemeenten).equals(geometrie[code]), code)

        grens = shapely.total_bounds(gemeenten).tolist()
        self.assertEqual(self.kaart["bbox"], grens)
        for waarde, (onder, boven) in zip(grens, [(-10000, 20000), (300000, 320000),
                                                  (270000, 290000), (610000, 630000)]):
            self.assertTrue(onder <= waarde <= boven, grens)

    def test_driehoeken_bedekken_iedere_gemeente_met_behoud_van_gaten(self):
        aantal = 0
        for gemeente in self.gemeenten:
            with self.subTest(code=gemeente["code"]):
                for polygoon in gemeente["polygonen"]:
                    buitenring, *gaten = polygoon["ringen"]
                    punten = [punt for ring in polygoon["ringen"] for punt in ring]
                    indices = polygoon["driehoeken"]
                    self.assertTrue(indices and len(indices) % 3 == 0)
                    self.assertTrue(all(type(i) is int and 0 <= i < len(punten) for i in indices))
                    self.assertTrue(shapely.is_ccw(Polygon(buitenring).exterior))
                    self.assertTrue(all(not shapely.is_ccw(Polygon(gat).exterior) for gat in gaten))

                    driehoeken = [Polygon([punten[i] for i in groep]) for groep in zip(
                        indices[0::3], indices[1::3], indices[2::3]
                    )]
                    self.assertTrue(all(d.area > 0 and shapely.is_ccw(d.exterior) for d in driehoeken))
                    self.assertTrue(shapely.coverage_is_valid(driehoeken))
                    # In Baarle raken ringen elkaar op een punt. union_all maakt daar geldige ringen.
                    self.assertTrue(shapely.union_all(driehoeken).equals(Polygon(buitenring, gaten)))
                    aantal += len(driehoeken)
        self.assertTrue(90000 <= aantal <= 110000, aantal)

    def test_wadden_baarle_en_open_water(self):
        per_code = {gemeente["code"]: detail(gemeente) for gemeente in self.gemeenten}
        for code, punt in {
            "GM0448": (116000, 565000),  # Texel
            "GM0096": (126140, 585695),  # Vlieland
            "GM0093": (147000, 600000),  # Terschelling
            "GM0060": (178000, 607000),  # Ameland
            "GM0088": (208779, 611686),  # Schiermonnikoog
        }.items():
            self.assertTrue(per_code[code].contains(Point(punt)), code)

        baarle = per_code["GM0744"]
        self.assertEqual(len(baarle.geoms), 9)
        self.assertEqual(sum(len(deel.interiors) for deel in baarle.geoms), 22)
        for punt in [(150000, 545000), (140000, 575000)]:  # IJsselmeer en Waddenzee
            self.assertFalse(any(gemeente.covers(Point(punt)) for gemeente in per_code.values()), punt)

    def test_lichte_svg_heeft_dezelfde_provinciegrenzen_als_de_svg_gemeenten(self):
        ringen = {gebied["code"]: svg_ringen(gebied) for gebied in self.gemeenten + self.provincies}
        licht = {code: svg_geometrie(delen) for code, delen in ringen.items()}
        for code, vorm in licht.items():
            self.assertTrue(vorm.is_valid and not vorm.is_empty, code)
        gemeenten = [licht[g["code"]] for g in self.gemeenten]
        self.assertTrue(shapely.coverage_is_valid(gemeenten))
        for provincie in self.provincies:
            code = provincie["code"]
            delen = [licht[g["code"]] for g in self.gemeenten if g["provincie"] == code]
            self.assertTrue(shapely.coverage_union_all(delen).equals(licht[code]), code)

        vertices = sum(len(ring) for g in self.gemeenten for ring in ringen[g["code"]])
        self.assertTrue(16000 <= vertices <= 21000, vertices)
        links, onder, rechts, boven = shapely.total_bounds(gemeenten)
        self.assertEqual(self.kaart["svg_view_box"], [links, -boven, rechts - links, boven - onder])


if __name__ == "__main__":
    unittest.main()
