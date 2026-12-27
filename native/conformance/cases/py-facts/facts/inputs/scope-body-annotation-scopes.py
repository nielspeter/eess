# A function body's annotation is never evaluated; from 3.14 its own names are in no table, and a
# lambda or a comprehension in it is a scope of the function's annotation scope (spike 0693).
import os


def f():
    r: (lambda: os.sep) = 2
    s: [m for m in os.environ] = 3
    t: {k for k in os.environ} = 4
    u: {k: v for k, v in os.environ.items()} = 5
    w: (g for g in os.environ) = 6
    return r, s, t, u, w


class K:
    def g(self):
        q: (lambda: os.getcwd()) = 1
        return q
