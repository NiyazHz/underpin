"""Voucher codes: four capital letters, hyphen, four digits, e.g. SUMR-2026."""
import re

PATTERN = re.compile(r"^[A-Z]{4}-[0-9]{4}$")


def is_valid(code):
    return bool(PATTERN.match(code))
