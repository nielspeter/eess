import contextlib

with contextlib.suppress(ImportError):
    from os import nothere as util
