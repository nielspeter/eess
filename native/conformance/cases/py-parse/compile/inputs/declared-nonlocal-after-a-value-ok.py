def f(a):
    def g():
        nonlocal a
        for a in b: pass
