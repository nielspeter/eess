import contextlib
__path__.append('nowhere')
with contextlib.suppress(ImportError):
    from . import util
__all__ = ['util']
