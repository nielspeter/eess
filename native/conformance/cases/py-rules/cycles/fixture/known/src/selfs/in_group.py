try:
    raise ExceptionGroup('g', [ValueError()])
except* ValueError as X:
    pass
X = 1
from .in_group import X
