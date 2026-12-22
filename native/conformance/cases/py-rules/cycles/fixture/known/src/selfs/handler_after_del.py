X = 1
try:
    del X
    1 / 0
except ZeroDivisionError:
    from .handler_after_del import X
