X = 1
try:
    1 / 0
except ZeroDivisionError:
    from .in_handler import X
