import contextlib
if not __name__:
    X = 1
with contextlib.nullcontext() as X:
    from .with_as import X
