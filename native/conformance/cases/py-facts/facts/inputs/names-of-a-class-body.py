# Which of two of one name a class's body reads: its own once a statement directly in it has bound the name, and until then
# the one around it. And the bases that are given type arguments.
import typing
from enum import Enum
from typing import Generic, TypeVar

import app.bases
from app.kinds import Colour, Kind, Size, Tone

T = TypeVar("T")
flag = True


class Plain:
    pass


class Shadows:
    class Colour:
        pass

    class Of(Colour):  # the class's, not the import
        pass

    def Size(self):
        return 1

    held = Size  # the class's, by a function

    Tone, other = Plain, 1

    class Toned(Tone):  # the class's, by an assignment
        pass

    import app.tones  # binds `app`
    import json as Kind

    tones, loads = app.tones, Kind.loads  # the class's, by an import

    from enum import IntEnum as Plain

    class Imported(Plain):  # the class's, by an import
        pass

    T: int = 1
    twice = T + T


class Until:
    class Before(Colour):  # not bound yet: the import
        pass

    class Colour(Colour):  # its own base is read before it is bound: the import
        pass

    class After(Colour):  # the class's
        pass

    Plain: type

    class Annotated(Plain):  # an annotation alone binds nothing: the module's
        pass


class Perhaps:
    if flag:

        class Plain:
            pass

        Kind = Enum

    class Of(Plain):  # the class's, or the module's
        pass

    class Named(Kind):
        pass


class Unbound:
    class Colour:
        pass

    class Before(Colour):  # the class's
        pass

    del Colour

    class Of(Colour):  # the import
        pass

    class Colour:
        pass

    class Again(Colour):  # the class's, and read as either: the first `del` ends what is certain
        pass

    del Colour

    size = 1
    if flag:
        twice = size
        del (size, twice)
    held = size

    Kind = Plain
    try:
        raise KeyError(Kind)
    except KeyError as Kind:  # unbound where the handler ends
        pass

    class Caught(Kind):  # the import
        pass

    __Tone = Tone
    for Tone in (1, 2):
        held = __Tone
        del __Tone, Tone

    def inner(self):
        del self, Plain  # another scope's

    Plain = Enum

    class Kept(Plain):  # the class's
        pass


class Outer:
    class Colour:
        pass

    class Inner:
        class Of(Colour):  # a class within does not see the names of the one around it: the import
            pass

        def method(self) -> "Colour":
            return Colour()  # nor does a method


class Private:
    class __Base:
        pass

    class Of(__Base):
        pass


class Decorated:
    @property
    def size(self):
        return 1

    @size.setter
    def size(self, value):
        pass

    sizes = [size for _ in range(3)]


class Generics:
    class Base:
        pass

    class Of[S](Base):  # read in the scope of the type parameters
        held: Base


def function():
    class Local(Enum):
        pass

    def make():
        nonlocal Given

        class Given:
            pass

        return Local

    def early():
        class Of(Later):  # the function's, bound further down and before this one is called
            pass

        return Of

    class Later:
        pass

    class Given:
        pass

    class Of(Local, Given):
        pass

    class Held:
        class Local:
            pass

        class Of(Local):
            pass

        class Too(Given):
            pass

    return Of, Held, make, early


class Repository(Generic[T], app.bases.Base[int], typing.Protocol[T]):
    pass


class Orders(Repository[int], (Repository)["Order"], metaclass=type):
    pass


class Taken(app.bases.held["Order"][0], make()[0], [Plain][0]):
    pass
