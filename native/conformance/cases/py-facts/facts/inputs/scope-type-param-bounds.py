# A type parameter's bound is read lazily in a scope of its own, which sees the type parameters
# (spike 0693).
class Box[T, S: list[T]]:
    pass


def g[A, B: dict[A, int]]():
    pass
