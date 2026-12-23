def f(a, b):
    def g():
        nonlocal b
        def h():
            nonlocal a
