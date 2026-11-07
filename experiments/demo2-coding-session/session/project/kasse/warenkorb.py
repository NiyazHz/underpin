"""Warenkorb mit Positionen (Nettopreis, Menge)."""
from .preise import brutto, runden


class Warenkorb:
    def __init__(self):
        self.positionen = []

    def hinzufuegen(self, name, netto, menge=1):
        if menge < 1:
            raise ValueError("Menge muss mindestens 1 sein")
        self.positionen.append((name, netto, menge))

    def summe_netto(self):
        gesamt = 0
        for _, netto, menge in self.positionen:
            gesamt += netto * menge
        return runden(gesamt)

    def summe_brutto(self):
        return brutto(self.summe_netto())
