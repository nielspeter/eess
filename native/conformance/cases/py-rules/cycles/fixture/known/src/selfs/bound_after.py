if not __name__:
    X = 1
try:
    from .bound_after import X
except ImportError:
    X = 2
