import contextlib
__path__.append('nowhere')
with contextlib.suppress(ImportError):
    from . import util
util = 1
