import sys

if sys.version_info >= (3, 13):
    from typing import TypeVar as Variable
else:
    from typing_extensions import TypeVar as Variable

try:
    from enum import StrEnum as Text
except ImportError:
    from enum import Enum

    class Text(str, Enum):
        pass
