import contextlib
with contextlib.suppress(ZeroDivisionError):
    X = 1
    from .in_with import X
