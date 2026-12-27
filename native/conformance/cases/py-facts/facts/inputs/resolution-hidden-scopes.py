# Names read in the compiler's own scopes inside a function, and imports bound from a class body
# under `global` (spike 0693).
import os


def alias_value():
    from os import environ

    type Env = environ
    return Env


def bound_from_function():
    from os import PathLike

    def f[T: PathLike](): ...

    return f


def factory():
    from os import PathLike

    def g(a: PathLike) -> PathLike: ...

    return g


def method_bound():
    from os import PathLike

    class K:
        def g[U: PathLike](self): ...

    return K


def shadowed[os]():
    return os.getenv("X")


def shadowed_annotation[os](x: os) -> os:
    return x


class Numeric:
    global np
    import numpy as np


np.array([1])


class Environ:
    global env
    from os import environ as env


env.get("C")


def unevaluated_locals():
    import typing as t
    from os import environ

    x: t.Any = 1
    y: environ.get = 2
    return x, y
