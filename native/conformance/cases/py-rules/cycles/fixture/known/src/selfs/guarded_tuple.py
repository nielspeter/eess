if not __name__:
    X = 1
try:
    from .guarded_tuple import X
except (ValueError, ImportError):
    X = 2
