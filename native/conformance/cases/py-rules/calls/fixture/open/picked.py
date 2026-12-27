from picks import *
from picks import one


def make() -> None:
    global two
    two = one


make()


def main() -> None:
    two("A")
