X = 1
try:
    raise ExceptionGroup('g', [ValueError(), KeyError()])
except* ValueError as X:
    pass
except* KeyError:
    from .other_handler import X
