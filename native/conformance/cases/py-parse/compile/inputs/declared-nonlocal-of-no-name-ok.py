a = 1
def f():
    def g():
        nonlocal a
    a = 2
