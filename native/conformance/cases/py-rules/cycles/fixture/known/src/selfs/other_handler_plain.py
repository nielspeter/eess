X = 1
try:
    1 / 0
except ValueError as X:
    pass
except ZeroDivisionError:
    from .other_handler_plain import X
