import sys

if sys.version_info >= (3, 13):
    from typing import TypeVar
else:
    from typing_extensions import TypeVar

try:
    from enum import StrEnum
except ImportError:
    from enum import Enum

    class StrEnum(str, Enum):
        pass

if sys.version_info >= (3, 12):
    from enum import IntEnum as Either
else:
    from backports.enums import IntEnum as Either

from choices import TextChoices
from handed import Text, Variable
from starred import Variable as Starred
from assigned import Declares
from gone import Missing

T = TypeVar("T", default=int)


class Word(StrEnum):
    ONE = "one"


class Number(Either):
    ONE = 1


class Choice(TextChoices):
    ONE = "one"


class Unknown(Missing):
    ONE = 1


class Round(Round):
    ONE = 1


class Handed(Text):
    ONE = "one"


V = Variable("V")
S = Starred("S")
A = Declares("A")
