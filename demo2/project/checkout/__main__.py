"""Command line: python -m checkout <price> <discount>. Exit 2 for a discount that is not allowed."""
import sys

from .prices import discount


def main(argv):
    price, percent = float(argv[0]), float(argv[1])
    try:
        print(discount(price, percent))
    except ValueError as e:
        print(e, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
