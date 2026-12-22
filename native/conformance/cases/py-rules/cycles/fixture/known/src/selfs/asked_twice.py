if not __name__:
    X = 1
try:
    from .asked_twice import X
except ImportError:
    pass
X = 2
from .asked_twice import X
