import typing
from typing import TYPE_CHECKING

if x:
    import a
elif TYPE_CHECKING:
    import b
elif typing.TYPE_CHECKING:
    import c
else:
    import d

if TYPE_CHECKING:
    if other:
        import e
    def f():
        import g
