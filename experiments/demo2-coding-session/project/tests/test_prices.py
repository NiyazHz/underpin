import unittest
from decimal import Decimal

from checkout.prices import discount, gross, round_money


class TestPrices(unittest.TestCase):
    def test_round(self):
        self.assertEqual(round_money(2.675), Decimal("2.68"))
        self.assertEqual(round_money(1.004), Decimal("1.00"))

    def test_gross(self):
        self.assertEqual(gross(100), Decimal("119.00"))
        self.assertEqual(gross(100, rate=7), Decimal("107.00"))

    def test_discount(self):
        self.assertEqual(discount(100, 10), Decimal("90.00"))
        self.assertEqual(discount(100, 30), Decimal("70.00"))

    def test_discount_limit(self):
        with self.assertRaises(ValueError):
            discount(100, 31)
        with self.assertRaises(ValueError):
            discount(100, -1)
