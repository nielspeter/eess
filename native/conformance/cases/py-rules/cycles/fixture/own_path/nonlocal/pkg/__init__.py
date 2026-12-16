def f():
    __path__ = []
    def g():
        nonlocal __path__
        __path__ = []
