import importlib
from importlib import import_module as load

importlib.import_module("app.db")
load("app.db")
__import__("app.db")
modules = list(map(load, ["app.db", "app.db2"]))


def import_module(name): ...


import_module("app.db")
