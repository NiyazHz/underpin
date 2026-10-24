"""Gutscheincodes: vier Großbuchstaben, Bindestrich, vier Ziffern, z. B. SOMM-2026."""
import re

MUSTER = re.compile(r"^[A-Z]{4}-[0-9]{4}$")


def gueltig(code):
    return bool(MUSTER.match(code))
