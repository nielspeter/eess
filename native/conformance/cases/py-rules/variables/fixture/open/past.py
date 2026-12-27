try:
    from typing import TypeVar
except ImportError:
    from ..compat import TypeVar

T = TypeVar("T")
