"""Runs every module here: what each calls and reads is compared with what eess-py says it names."""
import aliases, classes, decorated, inside, limits, names, package.uses, plain, scoped, starred, swapped, uses_compat


def main() -> None:
    for module in (plain, names, aliases, uses_compat, package.uses, starred, scoped, classes, swapped, inside, decorated, limits):
        module.main()
