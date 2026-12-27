# The `*` import may rebind `staticmethod`: the first parameter is asked for its hint.
from functools import *


class Open:
    @staticmethod
    def method(text) -> None: ...
