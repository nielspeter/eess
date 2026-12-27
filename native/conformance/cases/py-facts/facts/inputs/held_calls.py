"""Names given what a call returns whose callee's last name is one that imports a module by name (bug 1009)."""
import importlib
from importlib import import_module

alone = importlib.import_module("os")
by_name = import_module("os")
dunder = __import__("os.path")
twice = importlib.import_module("os")
twice = importlib.import_module("json")
with_another_call = importlib.import_module("os")
with_another_call = len("x")
with_a_name = importlib.import_module("os")
with_a_name = alone
with_a_tuple = importlib.import_module("os")
with_a_tuple = (alone, by_name)
with_a_literal = importlib.import_module("os")
with_a_literal = 1
not_one = importlib.reload(alone)
called_twice = importlib.import_module("os")()
of_an_object = alone.loader.import_module("os")
(by_walrus := importlib.import_module("os"))
unpacked, also = importlib.import_module("os"), import_module("json")
annotated: object = import_module("os")
added = 1
added += importlib.import_module("os")


def function(parameter=import_module("os")):
    global by_global
    by_global = import_module("os")
    local = importlib.import_module("os")
    parameter = import_module("os")
    return local.getenv, parameter.getenv


class Body:
    of_the_class = import_module("os")
    of_the_class.getenv


for looped in [import_module("os")]:
    looped = import_module("os")

alone.getenv, by_name.getenv, dunder.getenv, twice.getenv, with_another_call.getenv, with_a_name.getenv, with_a_tuple.getenv
with_a_literal.getenv, not_one.getenv, called_twice.getenv, of_an_object.getenv, by_walrus.getenv, unpacked.getenv, also.getenv
annotated.getenv, added.getenv, by_global.getenv, looped.getenv

# More shapes (the review of pull request 470).
from importlib import import_module as renamed

try:
    in_a_try = import_module("os")
except ImportError:
    in_a_try = None
if alone:
    under_an_if = import_module("os")
if alone:
    in_both = import_module("os")
else:
    in_both = import_module("json")
first = second = import_module("os")
either = import_module("os") if alone else None
or_none = None or import_module("os")
with open(__file__) as as_a_with:
    as_a_with = import_module("os")


class Holder:
    def __init__(self):
        self.stored = import_module("os")


deleted = import_module("os")
del deleted
deleted = print
in_a_comprehension = import_module("os")
[in_a_comprehension for in_a_comprehension in ()]
by_another_name = renamed("os")
of_any_call = len("x")
of_a_method = alone.path.join("a", "b")

in_a_try.getenv, under_an_if.getenv, in_both.getenv, first.getenv, second.getenv, either.getenv, or_none.getenv, as_a_with.getenv
deleted.getenv, in_a_comprehension.getenv, by_another_name.getenv, of_any_call.getenv, of_a_method.getenv
