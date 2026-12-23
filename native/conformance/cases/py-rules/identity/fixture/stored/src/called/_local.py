import types


def create():
    called = types.SimpleNamespace()
    called.util = 1
    return called


create()
