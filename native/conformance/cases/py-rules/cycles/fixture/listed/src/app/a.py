from importlib import import_module

parts = list(import_module("app.b") for _ in "a")
