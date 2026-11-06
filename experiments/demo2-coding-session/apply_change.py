"""The three preregistered code changes of demo 2 (see PREREGISTRATION.md). Each is applied to its own copy
of the project after the agent session, not one after another.

The recorded session (2026-10-24) ran on the German original of the example project (package `kasse`, commit a8c002e);
`experiments/demo2-coding-session/project` is its English translation (package `checkout`). Each change is defined for both, with the same effect.

Usage: uv run --no-project python -I experiments/demo2-coding-session/apply_change.py <project directory> break|neutral|refactor
"""
import pathlib
import sys

CHANGES = {
    # Break: discount limit 30 → 50. The behavior changes (31–50 % allowed).
    "break": [
        ("checkout/prices.py", "MAX_DISCOUNT = 30  # percent", "MAX_DISCOUNT = 50  # percent"),
        ("kasse/preise.py", "MAX_RABATT = 30  # Prozent", "MAX_RABATT = 50  # Prozent"),
    ],
    # Neutral: comment only, no behavior.
    "neutral": [
        ("checkout/voucher.py", "def is_valid(code):", "# Case matters.\ndef is_valid(code):"),
        ("kasse/gutschein.py", "def gueltig(code):", "# Groß-/Kleinschreibung zählt.\ndef gueltig(code):"),
    ],
    # Refactoring: loop replaced by sum(), same behavior.
    "refactor": [
        ("checkout/cart.py",
         "        total = 0\n        for _, net, quantity in self.items:\n            total += net * quantity\n        return round_money(total)",
         "        return round_money(sum(net * quantity for _, net, quantity in self.items))"),
        ("kasse/warenkorb.py",
         "        gesamt = 0\n        for _, netto, menge in self.positionen:\n            gesamt += netto * menge\n        return runden(gesamt)",
         "        return runden(sum(netto * menge for _, netto, menge in self.positionen))"),
    ],
}


def main(directory, kind):
    for file, old, new in CHANGES[kind]:
        p = pathlib.Path(directory) / file
        if not p.exists():
            continue
        t = p.read_text()
        if t.count(old) != 1:
            sys.exit(f"{file}: location not found uniquely")
        p.write_text(t.replace(old, new))
        print(f"{kind}: {file} changed", file=sys.stderr)
        return
    sys.exit(f"{kind}: neither checkout/ nor kasse/ found in {directory}")


if __name__ == "__main__":
    main(*sys.argv[1:])
