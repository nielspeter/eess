try:
    1 / 0
    X = 1
except ZeroDivisionError:
    pass
finally:
    from .in_finally import X
