from star_a import *


def use() -> None:
    pick = print
    pick("A")


def other() -> None:
    from os import environ as pick
    pick("A")
