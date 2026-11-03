"""The three preregistered code changes of demo 2 (see PREREGISTRATION.md). Each is applied to its own copy
of the project after the agent session, not one after another. The example project is German (package `kasse`).

Usage: uv run --no-project python -I demo2/apply_change.py <project directory> break|neutral|refactor
"""
import pathlib
import sys

CHANGES = {
    # Break: discount limit 30 → 50. The behavior changes (31–50 % allowed).
    "break": ("kasse/preise.py", "MAX_RABATT = 30  # Prozent", "MAX_RABATT = 50  # Prozent"),
    # Neutral: comment only, no behavior.
    "neutral": ("kasse/gutschein.py", "def gueltig(code):", "# Groß-/Kleinschreibung zählt.\ndef gueltig(code):"),
    # Refactoring: loop replaced by sum(), same behavior.
    "refactor": ("kasse/warenkorb.py",
                 "        gesamt = 0\n        for _, netto, menge in self.positionen:\n            gesamt += netto * menge\n        return runden(gesamt)",
                 "        return runden(sum(netto * menge for _, netto, menge in self.positionen))"),
}


def main(directory, kind):
    file, old, new = CHANGES[kind]
    p = pathlib.Path(directory) / file
    t = p.read_text()
    if t.count(old) != 1:
        sys.exit(f"{file}: location not found uniquely")
    p.write_text(t.replace(old, new))
    print(f"{kind}: {file} changed", file=sys.stderr)


if __name__ == "__main__":
    main(*sys.argv[1:])
