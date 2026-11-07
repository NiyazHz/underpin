import unittest

from kasse.gutschein import gueltig


class TestGutschein(unittest.TestCase):
    def test_gueltig(self):
        self.assertTrue(gueltig("SOMM-2026"))

    def test_ungueltig(self):
        for code in ["somm-2026", "SOM-2026", "SOMM2026", "SOMM-20266", ""]:
            self.assertFalse(gueltig(code), code)
