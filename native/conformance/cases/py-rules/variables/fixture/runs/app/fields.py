from typing import Any, ClassVar, Final, NamedTuple
import dataclasses


class Settings:
    """What a settings module holds."""

    name: str
    port: int = 80
    debug = False
    model_config = {"extra": "forbid"}
    kind: ClassVar = 1
    limit: Final = 3
    whatever: Any = None
    quoted: "Any" = None
    _private = 1
    __mangled = 1

    class Meta:
        ordering = ["name"]

    def method(self):
        local = 1
        self.attribute = 2


@dataclasses.dataclass
class Point:
    __slots__ = ("x", "y")
    __match_args__ = ("x",)
    x: int
    y: int
    forgotten = 0


class Pair(NamedTuple):
    left: int
    right: int = 0


class Loops:
    for item in (1, 2):
        last = item
    with open(__file__) as opened:
        line = opened.readline()
    if (found := 1):
        pass
    total: int
    total = 0
    total += 1
    _ = 1


def make():
    class Inside:
        typed: int = 1
        bare = 1

    return Inside
