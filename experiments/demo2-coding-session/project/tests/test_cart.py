import unittest
from decimal import Decimal

from checkout.cart import Cart


class TestCart(unittest.TestCase):
    def test_totals(self):
        c = Cart()
        c.add("Tea", 3.50, 2)
        c.add("Teapot", 20)
        self.assertEqual(c.net_total(), Decimal("27.00"))
        self.assertEqual(c.gross_total(), Decimal("32.13"))

    def test_empty(self):
        self.assertEqual(Cart().net_total(), Decimal("0.00"))

    def test_quantity(self):
        with self.assertRaises(ValueError):
            Cart().add("Tea", 3.50, 0)
