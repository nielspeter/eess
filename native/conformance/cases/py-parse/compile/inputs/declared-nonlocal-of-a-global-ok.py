def f(a):
    def h():
        global a
    def g():
        nonlocal a
