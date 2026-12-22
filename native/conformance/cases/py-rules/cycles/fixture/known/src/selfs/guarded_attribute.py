import builtins
if not __name__:
    X = 1
try:
    from .guarded_attribute import X
except builtins.ImportError:
    X = 2
