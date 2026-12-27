"""What is taken of a call of a dotted name, in the call's own expression (bug 1012)."""
import importlib
from importlib import import_module as renamed

__import__("os").system("true")
importlib.import_module("os").getenv("X")
renamed("os").environ
__import__("os").path.join("a", "b")
taken = importlib.import_module("os").getenv
taken("X")
print(__import__("os").sep)
len("x").real
"text".upper().lower()
importlib.import_module("os")().x
[1][0].real
(lambda: 1)().real


@__import__("functools").cache
def cached():
    return __import__("os").getcwd()


class Based(__import__("collections").OrderedDict):
    kept = __import__("os").name


try:
    pass
except __import__("json").JSONDecodeError:
    pass
del_me = importlib.import_module("os")
importlib.import_module("os").x = 1


def same(function):
    return function


@same
@__import__("functools").cache
class Cached:
    pass


names = ["path"]
__import__("os", fromlist=names).getenv("X")
__import__("os.path", fromlist=names).join("a")
__import__("os", fromlist=["*"])
