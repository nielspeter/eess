try:
    1 / 0
    X = 1
except ZeroDivisionError:
    from .handler_after_body import X
