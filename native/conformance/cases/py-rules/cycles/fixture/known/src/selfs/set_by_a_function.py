def f():
    global X
    X = 1
f()
if not __name__:
    X = 2
from .set_by_a_function import X
