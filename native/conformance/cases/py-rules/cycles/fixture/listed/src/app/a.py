from importlib import import_module

parts = [import_module("app.b") for _ in "a"]
