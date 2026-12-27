"""What is taken of a call that imports a module by name, in the call's own expression (bug 1012)."""
import importlib
from importlib import import_module as renamed


def made():
    return importlib.import_module("os")


def main() -> None:
    __import__("os").getenv("EESS")
    importlib.import_module("os").getenv("EESS")
    renamed("os").environ
    taken = importlib.import_module("os").getenv
    taken("EESS")
    __import__("os.path").getenv("EESS")
    __import__("os.path", fromlist=["join"]).join("a")
    # What a function returns is not followed.
    made().getenv("EESS")
