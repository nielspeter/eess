import types


def make():
    return types.SimpleNamespace(sub=types.SimpleNamespace())


from . import _set
