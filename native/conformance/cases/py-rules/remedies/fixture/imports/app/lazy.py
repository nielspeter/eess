from importlib import import_module


def load(name: str) -> object:
    return import_module(name)


TABLE = load("json")
