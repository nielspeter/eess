"""Such a name read alone, where a rule asks for a module; and `__import__` of a name with no dot, which returns that module
whatever its `fromlist` holds."""
import importlib

HELD = importlib.import_module(".low", __package__)
NAMES = ["path"]
TOP = __import__("os", fromlist=NAMES)


def main() -> None:
    str(HELD)
    str(TOP)
    __import__("os", fromlist=["*"]).getenv("A")
