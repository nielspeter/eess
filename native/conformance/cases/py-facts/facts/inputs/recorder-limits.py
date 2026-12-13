# What CPython leaves no answer for (spike 0693): a definition in code the compiler removed, an
# annotation's names it folds away, and a lambda in an annotation no table holds.
def returns_first():
    return 1

    def unreachable():
        return 2


def folded(arg: 2 or (None) | int) -> int if True else str:
    return arg


class X:
    type X = int


if True:
    class Kept:
        a: int
else:
    class Dropped:
        b: int
        c: str = "c"

if False:
    late: int
    raise (TypeError)("never")
