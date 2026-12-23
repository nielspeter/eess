import contextlib
__path__.append('nowhere')
with contextlib.suppress(ImportError):
    import absent.as_an_alias.util as util
