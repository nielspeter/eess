"""A name that is given what a call that imports a module by name returns is the module (bug 1009)."""
import importlib
from importlib import import_module

AT_THE_TOP = importlib.import_module("os")
AT_THE_TOP.getenv("EESS")


def made():
    return importlib.import_module("os")


def main() -> None:
    by_module = importlib.import_module("os")
    by_module.getenv("EESS")
    by_name = import_module("os")
    by_name.environ
    top = __import__("os.path")
    top.getenv("EESS")
    leaf = __import__("os.path", fromlist=["join"])
    leaf.join("a")
    again = by_module
    again.getenv("EESS")
    # One call of two that does not write the name out leaves the name what a call gives.
    name = "os"
    partly = importlib.import_module("os")
    partly = importlib.import_module(name)
    partly.getenv("EESS")
    # What is passed around, returned or stored is not followed.
    load = importlib.import_module
    handed = load("os")
    handed.getenv("EESS")
    returned = made()
    returned.getenv("EESS")
    box = [importlib.import_module("os")]
    stored = box[0]
    stored.getenv("EESS")
