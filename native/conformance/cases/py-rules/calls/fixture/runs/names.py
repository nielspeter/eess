import builtins
import builtins as base

from limits import handed


def sorted_here(values):
    return sorted(values)


def main() -> None:
    builtins.sorted("ba")
    base.sorted("ba")
    sorted_here("ba")
    handed(sorted)
    list(map(sorted, ["ba"]))
