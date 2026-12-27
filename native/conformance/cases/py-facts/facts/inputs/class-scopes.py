import sys


class A:
    if sys.version_info >= (3, 13):
        def new(self):
            pass
    else:
        def old(self):
            pass

    try:
        class Inner:
            pass
    except ImportError:
        pass

    for _ in range(1):
        def looped(self):
            pass


def f():
    class Local:
        def m(self):
            pass
