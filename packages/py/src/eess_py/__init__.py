"""eess-py: rules about Python code, written in Python and judged by eess's native engine
(plan 0686). A rule reads as it is meant, and is judged by its terminal:

    from eess_py import project, functions

    p = project(".")
    functions(p).that().reside_in("app/**").and_().are_public().should().have_type_hints().check()

The builder is generated from eess-py's description (`native/api/eess-py.json`, ADR-027 clause 2;
`eess_py._builder`), on a runtime written once (`eess_py._runtime`), which makes a rule's request with
the environment the interpreter gives (`eess_py._environment`, ADR-026 clause 1) and the roots the
project's files give, each run of pytest with its own (`eess_py._roots`, clause 2). A rule's terminals
(`.check()`, `.warn()`, `.violations()`) are the kernel's; `eess check <rules.py>` judges a file's
`RULES` (`eess_py._cli`). What eess-py raises is typed (`eess_py._refusals`): `ArchRuleError`, an
`AssertionError`, where a rule fails, and `ArchConfigError`, a refusal by name, where it cannot be
judged."""

from eess_py._builder import *  # noqa: F403
from eess_py._builder import __all__ as _built
from eess_py._environment import EnvironmentNotRead as EnvironmentNotRead
from eess_py._refusals import ArchConfigError as ArchConfigError
from eess_py._refusals import ArchRuleError as ArchRuleError
from eess_py._refusals import EngineFault as EngineFault
from eess_py._refusals import Finding as Finding
from eess_py._refusals import Receipt as Receipt
from eess_py._refusals import Refused as Refused
from eess_py._roots import RootsNotRead as RootsNotRead
from eess_py._runtime import ArchWarning as ArchWarning
from eess_py._runtime import DeclarationContradicted as DeclarationContradicted
from eess_py._runtime import Terminals as Terminals
from eess_py._runtime import rules_of as rules_of
from eess_py._runtime import rules_test as rules_test

__all__ = [
    *_built,
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "DeclarationContradicted",
    "EngineFault",
    "EnvironmentNotRead",
    "Finding",
    "Receipt",
    "Refused",
    "RootsNotRead",
    "Terminals",
    "rules_of",
    "rules_test",
]
