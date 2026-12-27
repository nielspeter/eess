"""A name that is given what a call that imports a module by name returns is the module (bug 1009)."""
import importlib
from importlib import import_module
from importlib import import_module as renamed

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
    # Which function the call is of is asked through `as` and an assignment, as the rules of imports ask it.
    by_another_name = renamed("os")
    by_another_name.getenv("EESS")
    load = importlib.import_module
    handed = load("os")
    handed.getenv("EESS")
    # What another call gives the name too is beside the module, as for a name that an import binds.
    name = "os"
    partly = importlib.import_module("os")
    partly = importlib.import_module(name)
    partly.getenv("EESS")
    mixed = len(name)
    mixed = importlib.import_module("os")
    mixed.getenv("EESS")
    # What a function returns or a list holds is not followed.
    returned = made()
    returned.getenv("EESS")
    box = [importlib.import_module("os")]
    stored = box[0]
    stored.getenv("EESS")
