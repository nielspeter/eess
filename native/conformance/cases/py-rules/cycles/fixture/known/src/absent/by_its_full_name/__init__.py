import contextlib
__path__.append('nowhere')
with contextlib.suppress(ImportError):
    from absent.by_its_full_name import util
