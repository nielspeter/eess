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
