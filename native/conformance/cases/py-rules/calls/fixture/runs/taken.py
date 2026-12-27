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
    importlib.import_module("os").path.join("a")
    __import__("os", globals(), locals(), [], 0).getenv("EESS")
    cached("A")


# A decorator that is a name alone is called with what it decorates.
@__import__("functools").lru_cache
def cached(name: str) -> str:
    return name
