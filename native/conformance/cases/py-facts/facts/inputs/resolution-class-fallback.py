# A class's names fall back to the scope around until the class binds them: an import, a `nonlocal`
# binding or a builtin there is read (spike 0693).
import os


class C:
    os = None

    def m(self, x: os.PathLike): ...

    def g[T: os.PathLike](self): ...


def outer():
    import os

    class D:
        nonlocal os
        y = os.sep
        os = None

    return D


def sees_class_binding():
    x = 1

    class E:
        nonlocal x
        x = 2

        def m[T](self) -> x: ...

    return E


class Opens:
    data = open("/dev/null").read()
    open = None
