"""What a function's or a class's own body defines, and reads there: it names that, and nothing around it."""


def deco(f):
    def wrapped(name: str) -> str:
        return f(name)

    return wrapped


def shout(name: str) -> str:
    def loud() -> str:
        return name

    return loud() if name == name.upper() else shout(name.upper())


class Outer:
    class Inner:
        limit = 1

        class Deep:
            limit = 2

        most = Deep.limit

        def method(self) -> int:
            def inside() -> int:
                return 1

            return inside()

    def helper(f):
        return f

    @helper
    def shown(self) -> type:
        return Outer.Inner

    kept = Inner
    size = Inner.limit
    deep = Inner.Deep.limit
    made = Inner()


class Another:
    kept = Outer.Inner
    size = Outer.Inner.limit


class Perhaps:
    if Another.size:

        class Another:
            pass

    held = Another


def main() -> None:
    globals()["deco"](str.upper)("A")
    shout("a"), Outer().shown(), Outer.made.method()
