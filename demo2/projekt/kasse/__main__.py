"""Kommandozeile: python -m kasse <preis> <rabatt>. Exit 2 bei unerlaubtem Rabatt."""
import sys

from .preise import rabatt


def main(argv):
    preis, prozent = float(argv[0]), float(argv[1])
    try:
        print(rabatt(preis, prozent))
    except ValueError as e:
        print(e, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
