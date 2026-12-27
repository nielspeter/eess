if not __name__:
    X = 1
try:
    1 / 0
except ZeroDivisionError as X:
    from .handler_as_cond import X
