import unittest
from decimal import Decimal

from kasse.preise import brutto, rabatt, runden


class TestPreise(unittest.TestCase):
    def test_runden(self):
        self.assertEqual(runden(2.675), Decimal("2.68"))
        self.assertEqual(runden(1.004), Decimal("1.00"))

    def test_brutto(self):
        self.assertEqual(brutto(100), Decimal("119.00"))
        self.assertEqual(brutto(100, satz=7), Decimal("107.00"))

    def test_rabatt(self):
        self.assertEqual(rabatt(100, 10), Decimal("90.00"))
        self.assertEqual(rabatt(100, 30), Decimal("70.00"))

    def test_rabatt_grenze(self):
        with self.assertRaises(ValueError):
            rabatt(100, 31)
        with self.assertRaises(ValueError):
            rabatt(100, -1)
