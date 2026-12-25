import unittest

from openbim_xplanung import Document

# Written for these tests; not a real plan.
PLAN = b"""<XPlanAuszug xmlns="http://www.xplanung.de/xplangml/6/1" xmlns:gml="http://www.opengis.net/gml/3.2">
<gml:boundedBy><gml:Envelope srsName="EPSG:25832"/></gml:boundedBy>
<gml:featureMember><BP_Plan gml:id="p"><name>Am Hang</name><rechtsstand>4000</rechtsstand></BP_Plan></gml:featureMember>
<gml:featureMember><BP_BaugebietsTeilFlaeche gml:id="a"><rechtscharakter>1000</rechtscharakter>
<position><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>0 0 40 0 40 30 0 30 0 0</gml:posList>
</gml:LinearRing></gml:exterior></gml:Polygon></position><GRZ>0.4</GRZ></BP_BaugebietsTeilFlaeche></gml:featureMember>
</XPlanAuszug>"""


class Reading(unittest.TestCase):
    def setUp(self):
        self.document = Document.read(PLAN)

    def test_what_holds_at_a_position(self):
        here = self.document.at(10, 10)
        self.assertEqual(here["issues"], [])
        (area,) = here["features"]
        self.assertEqual((area["id"], area["location"], area["binding"]), ("a", "inside", True))
        self.assertEqual(
            area["limits"],
            [
                {
                    "property": "GRZ",
                    "quantity": "coverage_ratio",
                    "bound": "maximum",
                    "value": 0.4,
                    "unit": None,
                }
            ],
        )
        self.assertEqual(self.document.at(50, 10)["features"], [])

    def test_plans_features_and_geometry(self):
        d = self.document
        self.assertEqual((d.version, d.srs, len(d)), ("6.1", "EPSG:25832", 2))
        self.assertEqual(d.plans()[0]["status"], {"code": "4000", "meaning": "in_force"})
        self.assertEqual([f["class"] for f in d.features()], ["BP_Plan", "BP_BaugebietsTeilFlaeche"])
        ring = [[0, 0], [40, 0], [40, 30], [0, 30], [0, 0]]
        self.assertEqual(d.geometry("a"), {"type": "MultiPolygon", "coordinates": [[ring]]})
        self.assertIsNone(d.geometry("p"))

    def test_writing_what_was_read(self):
        text = self.document.write()
        self.assertEqual(Document.read(text.encode()).write(), text)

    def test_errors(self):
        for bad in (b"", b"<html/>", PLAN[:-5]):
            with self.assertRaises(ValueError):
                Document.read(bad)
        with self.assertRaises(ValueError):
            Document.read(PLAN, max_bytes=10)
        with self.assertRaises(KeyError):
            self.document.stipulations("nowhere")
        nan = float("nan")
        for bad in ((nan, 10), (10, float("inf")), (10, 10, nan), (10, 10, -1)):
            with self.assertRaises(ValueError):
                self.document.at(*bad)
        for bad in (nan, 0, -1):
            with self.assertRaises(ValueError):
                self.document.geometry("a", bad)


if __name__ == "__main__":
    unittest.main()
