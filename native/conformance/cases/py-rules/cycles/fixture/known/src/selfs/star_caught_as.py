from .gives import *
try:
    1 / 0
except ZeroDivisionError as X:
    pass
try:
    from .star_caught_as import X
except ImportError:
    pass
