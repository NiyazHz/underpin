import unittest
from decimal import Decimal

from kasse.warenkorb import Warenkorb


class TestWarenkorb(unittest.TestCase):
    def test_summen(self):
        w = Warenkorb()
        w.hinzufuegen("Tee", 3.50, 2)
        w.hinzufuegen("Kanne", 20)
        self.assertEqual(w.summe_netto(), Decimal("27.00"))
        self.assertEqual(w.summe_brutto(), Decimal("32.13"))

    def test_leer(self):
        self.assertEqual(Warenkorb().summe_netto(), Decimal("0.00"))

    def test_menge(self):
        with self.assertRaises(ValueError):
            Warenkorb().hinzufuegen("Tee", 3.50, 0)
