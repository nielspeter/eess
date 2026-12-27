"""A call that writes a module's name out, and not all that Python reads the module from: what it returns is not known."""
import importlib

HELD = importlib.import_module(".low", __package__)
NAMES = ["path"]


def main() -> None:
    importlib.import_module(".low", __package__).getenv("A")
    HELD.getenv("A")
    __import__("os.path", fromlist=["*"]).getenv("A")
    __import__("os.path", fromlist=NAMES).getenv("A")
    __import__("os.path", fromlist=NAMES).environ
    # Which module it is is not known, and that it is one is: read alone it is no doubt.
    str(HELD)
