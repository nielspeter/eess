import contextlib

with contextlib.suppress(ImportError):
    from provider import missing as util
