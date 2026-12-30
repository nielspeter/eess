"""Runs every module here: what each calls and reads is compared with what eess-py says it names."""
import aliases, bodies, chained, classes, decorated, handed, held, inside, limits, names, package.uses, plain, scoped, starred, swapped, taken, taken_past_a_star, taken_starred, takes_held, unbound, uses_compat, uses_handed


def main() -> None:
    for module in (plain, names, aliases, bodies, uses_compat, package.uses, starred, scoped, classes, swapped, inside, decorated, limits, handed, uses_handed, chained, held, takes_held, taken, taken_starred, taken_past_a_star, unbound):
        module.main()
