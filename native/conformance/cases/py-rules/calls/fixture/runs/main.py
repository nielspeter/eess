"""Runs every module here: what each calls and reads is compared with what eess-py says it names."""
import aliases, chained, classes, decorated, handed, inside, limits, names, package.uses, plain, scoped, starred, swapped, uses_compat, uses_handed


def main() -> None:
    for module in (plain, names, aliases, uses_compat, package.uses, starred, scoped, classes, swapped, inside, decorated, limits, handed, uses_handed, chained):
        module.main()
