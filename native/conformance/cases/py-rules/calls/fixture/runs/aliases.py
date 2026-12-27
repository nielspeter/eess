import os

get = os.getenv
again = get
module = os
first = second = os.environ
one, (two, three) = os.getenv, (sorted, os.environ)
annotated: object = os.getenv
fallback = None
fallback = os.getenv
late = None


def arrange() -> None:
    global late
    late = os.getenv


def main() -> None:
    get("A"), again("A"), module.getenv("A"), module.environ.get("A")
    first["A"], second.get("A")
    one("A"), two("ba"), three["A"]
    annotated("A"), fallback("A")
    arrange()
    late("A")
    inner = os.getenv
    inner("A")

    def nested() -> None:
        nonlocal inner
        inner("A")
        inner = sorted
        inner("ba")

    nested()
    if (found := os.getenv):
        found("A")
    [(kept := os.getenv) for _ in "a"]
    kept("A")


class Held:
    read = os.getenv
    value = read("A")
    names = os.environ
    home = names["A"]
