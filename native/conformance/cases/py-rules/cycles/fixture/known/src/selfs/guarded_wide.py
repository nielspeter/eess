if not __name__:
    X = 1
try:
    from .guarded_wide import X
except Exception:
    X = 2
