import contextlib
with contextlib.suppress(ZeroDivisionError):
    1 / 0
    X = 1
from .suppressed import X
