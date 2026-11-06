"""Shopping cart with items (net price, quantity)."""
from .prices import gross, round_money


class Cart:
    def __init__(self):
        self.items = []

    def add(self, name, net, quantity=1):
        if quantity < 1:
            raise ValueError("quantity must be at least 1")
        self.items.append((name, net, quantity))

    def net_total(self):
        total = 0
        for _, net, quantity in self.items:
            total += net * quantity
        return round_money(total)

    def gross_total(self):
        return gross(self.net_total())
