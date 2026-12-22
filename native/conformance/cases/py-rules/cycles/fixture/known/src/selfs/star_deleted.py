from .gives import *
del X
try:
    from .star_deleted import X
except ImportError:
    pass
