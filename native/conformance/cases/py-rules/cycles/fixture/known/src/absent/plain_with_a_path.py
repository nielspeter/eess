import contextlib
__path__ = ['nowhere']
with contextlib.suppress(ImportError):
    import absent.plain_with_a_path.util as util
