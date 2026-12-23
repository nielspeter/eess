def f():
    g(a for a in b for c in (yield from a))
