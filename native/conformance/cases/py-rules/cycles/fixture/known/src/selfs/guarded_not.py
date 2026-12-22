if not __name__:
    X = 1
try:
    from .guarded_not import X
except ModuleNotFoundError:
    X = 2
