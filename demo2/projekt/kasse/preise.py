"""Preisberechnung: Mehrwertsteuer, Rabatt, Rundung."""
from decimal import Decimal, ROUND_HALF_UP

MAX_RABATT = 30  # Prozent


def runden(betrag):
    """Kaufmännisch auf zwei Nachkommastellen runden."""
    return Decimal(str(betrag)).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)


def brutto(netto, satz=19):
    """Bruttopreis aus Nettopreis und Steuersatz in Prozent."""
    return runden(Decimal(str(netto)) * (100 + satz) / 100)


def rabatt(preis, prozent):
    """Preis nach Rabatt. Rabatte über MAX_RABATT sind nicht erlaubt."""
    if prozent < 0 or prozent > MAX_RABATT:
        raise ValueError(f"Rabatt {prozent} % nicht erlaubt (0 bis {MAX_RABATT})")
    return runden(Decimal(str(preis)) * (100 - Decimal(str(prozent))) / 100)
