"""Price calculation: value added tax, discount, rounding."""
from decimal import Decimal, ROUND_HALF_UP

MAX_DISCOUNT = 30  # percent


def round_money(amount):
    """Round half up to two decimal places."""
    return Decimal(str(amount)).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)


def gross(net, rate=19):
    """Gross price from the net price and the tax rate in percent."""
    return round_money(Decimal(str(net)) * (100 + rate) / 100)


def discount(price, percent):
    """Price after the discount. Discounts above MAX_DISCOUNT are not allowed."""
    if percent < 0 or percent > MAX_DISCOUNT:
        raise ValueError(f"discount {percent} % not allowed (0 to {MAX_DISCOUNT})")
    return round_money(Decimal(str(price)) * (100 - Decimal(str(percent))) / 100)
