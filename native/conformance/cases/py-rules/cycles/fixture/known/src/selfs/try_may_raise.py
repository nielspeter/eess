try:
    1 / 0
    X = 1
except ZeroDivisionError:
    pass
from .try_may_raise import X
