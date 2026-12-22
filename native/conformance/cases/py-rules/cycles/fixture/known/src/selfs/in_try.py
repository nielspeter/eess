try:
    X = 1
    from .in_try import X
except ZeroDivisionError:
    pass
