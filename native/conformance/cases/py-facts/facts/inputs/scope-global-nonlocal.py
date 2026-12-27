COUNT = 0


def bump():
    global COUNT, NEW
    COUNT += 1
    NEW = COUNT


def outer():
    value = 0

    def middle():
        def inner():
            nonlocal value
            value += 1
        return inner

    class Holder:
        global COUNT
        COUNT = 2

    return middle, Holder


def global_hides_enclosing():
    x = 1

    def mid():
        global x

        def inner():
            return x

        return inner

    return mid


def nonlocal_import():
    x = None

    def inner():
        nonlocal x
        import os as x

    inner()
    return x.getenv("HOME")


def nonlocal_import_bound_later():
    def inner():
        nonlocal y
        import json as y

    y = None
    inner()
    return y.dumps({})
