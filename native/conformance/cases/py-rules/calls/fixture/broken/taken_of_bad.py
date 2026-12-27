import importlib

importlib.import_module("bad").getenv("X")
