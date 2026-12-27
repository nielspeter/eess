import os.path as p, sys
from . import sibling
from ..pkg.mod import *
import typing
if typing.TYPE_CHECKING:
    from a import B
elif sys.version_info >= (3, 13):
    import c
else:
    import d
try:
    import ujson as json  # type: ignore[import-not-found]
except (OSError, x.ModuleNotFoundError):
    import json
__all__: list[str] = ['f', 'C']
__all__.append(name)
__all__.remove('f')
__all__.extend(names)
print('é', p.join('a'))


@decorate(1)
class C[T](Base[T], metaclass=Meta, **options):
    def m[U](self, x: U, /, *args, y: int = 2, **kw) -> list[U]:
        async def inner(): pass
        return [inner()]


def f(): ...  # eess-exclude no-op: a reason


def g(a, b=1, *, c): ...


p.extend([1])
__all__ += ['g', g.__name__]
try:
    import z
except errors[0]:
    pass
