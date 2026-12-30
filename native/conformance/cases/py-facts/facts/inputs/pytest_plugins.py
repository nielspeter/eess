"""Each way a module says which plugins pytest is to import (bug 0775)."""
import os

pytest_plugins = ["a.one", "a.two"]
pytest_plugins = ("a.three",)
pytest_plugins: list[str] = ["a." "four"]
pytest_plugins = "a.five,a.six"
pytest_plugins = "a.seven"
pytest_plugins += ["a.eight"]
pytest_plugins.append("a.nine")
pytest_plugins.extend(["a.ten"])
if os.name == "nt":
    pytest_plugins = ["a.eleven"]
# Not read: a list with a name in it, a set, a list put together, another method, and none at all.
pytest_plugins = ["a.twelve", os.name]
pytest_plugins = {"a.thirteen"}
pytest_plugins = [name for name in ("a.fourteen",)]
pytest_plugins.insert(0, "a.fifteen")
pytest_plugins = None
# A text is a list of names to pytest alone.
__all__ = "later,Test"


class Test:
    pytest_plugins = ["a.sixteen"]


def later():
    pytest_plugins = ["a.seventeen"]
    return pytest_plugins
