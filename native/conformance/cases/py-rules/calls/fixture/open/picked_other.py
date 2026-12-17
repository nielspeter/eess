from picks_other import *
from picks_other import one


def make() -> None:
    global two
    two = one


make()


def main() -> None:
    two("A")
