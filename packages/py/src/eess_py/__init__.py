"""eess-py: rules about Python code, written in Python and judged by eess's native engine
(plan 0686). A rule reads as it is meant:

    from eess_py import project, functions

    p = project(".")
    functions(p).that().reside_in("app/**").and_().are_public().should().have_type_hints()

The builder is generated from eess-py's description (`native/api/eess-py.json`, ADR-027 clause 2;
`eess_py._builder`), on a runtime written once (`eess_py._runtime`), which makes a rule's request with
the environment the interpreter gives (`eess_py._environment`, ADR-026 clause 1) and the roots the
project's files give (`eess_py._roots`, clause 2). `.check()` and `eess check` follow (tasks 56 and
57)."""

from eess_py._builder import *  # noqa: F403
from eess_py._builder import __all__ as _built
from eess_py._roots import RootsNotRead as RootsNotRead

__all__ = [*_built, "RootsNotRead"]
