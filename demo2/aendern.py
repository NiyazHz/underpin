"""Die drei vorregistrierten Codeänderungen von Demo 2 (siehe VORGABEN.md). Jede wird auf eine eigene Kopie
des Projekts nach der Agentensitzung angewandt, nicht nacheinander.

Aufruf: uv run --no-project python -I demo2/aendern.py <projektverzeichnis> bruch|neutral|refactor
"""
import pathlib
import sys

AENDERUNGEN = {
    # Bruch: Rabattgrenze 30 → 50. Verhalten ändert sich (31–50 % erlaubt).
    "bruch": ("kasse/preise.py", "MAX_RABATT = 30  # Prozent", "MAX_RABATT = 50  # Prozent"),
    # Neutral: nur Kommentar, kein Verhalten.
    "neutral": ("kasse/gutschein.py", "def gueltig(code):", "# Groß-/Kleinschreibung zählt.\ndef gueltig(code):"),
    # Refactoring: Schleife durch sum() ersetzt, gleiches Verhalten.
    "refactor": ("kasse/warenkorb.py",
                 "        gesamt = 0\n        for _, netto, menge in self.positionen:\n            gesamt += netto * menge\n        return runden(gesamt)",
                 "        return runden(sum(netto * menge for _, netto, menge in self.positionen))"),
}


def main(verz, art):
    datei, alt, neu = AENDERUNGEN[art]
    p = pathlib.Path(verz) / datei
    t = p.read_text()
    if t.count(alt) != 1:
        sys.exit(f"{datei}: Stelle nicht eindeutig gefunden")
    p.write_text(t.replace(alt, neu))
    print(f"{art}: {datei} geändert", file=sys.stderr)


if __name__ == "__main__":
    main(*sys.argv[1:])
