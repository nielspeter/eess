"""eess-py: rules about Python code, written in Python and judged by eess's native engine
(plan 0686). A rule reads as it is meant, and is judged by its terminal:

    from eess_py import project, functions

    p = project(".")
    functions(p).that().reside_in("app/**").and_().are_public().should().have_type_hints().check()

The builder is generated from eess-py's description (`native/api/eess-py.json`, ADR-027 clause 2;
`eess_py._builder`), on eess's runtime for Python (`eess.internal`), to which `eess_py._runtime` gives a rule's request, with
the environment the interpreter gives (`eess_py._environment`, ADR-026 clause 1) and the roots the
project's files give, each run of pytest with its own (`eess_py._roots`, clause 2). A rule's terminals
(`.check()`, `.warn()`, `.violations()`) are the kernel's; `eess check <rules.py>`, the kernel's command, judges a file's
`RULES`. What eess raises is typed (`eess`), and re-exported here: `ArchRuleError`, an
`AssertionError`, where a rule fails, and `ArchConfigError`, a refusal by name, where it cannot be
judged."""

from eess.internal import fits

fits("eess-py")  # before anything of `eess` this version needs is asked for

from eess import ArchConfigError as ArchConfigError
from eess import ArchRuleError as ArchRuleError
from eess import ArchWarning as ArchWarning
from eess import Condition as Condition
from eess import EngineFault as EngineFault
from eess import Finding as Finding
from eess import Predicate as Predicate
from eess import Refused as Refused
from eess import SilentExclusion as SilentExclusion
from eess import rules_of as rules_of
from eess import rules_test as rules_test

from eess_py._builder import *  # noqa: F403
from eess_py._elements import Argument as Argument
from eess_py._elements import Call as Call
from eess_py._elements import Function as Function
from eess_py._elements import Parameter as Parameter
from eess_py._environment import EnvironmentNotRead as EnvironmentNotRead
from eess_py._roots import RootsNotRead as RootsNotRead
from eess_py._runtime import CannotJudge as CannotJudge
from eess_py._runtime import DeclarationContradicted as DeclarationContradicted
from eess_py._runtime import Receipt as Receipt

# Written out name by name, the builder's first and in its order: a type checker reads no list that is made as this is imported.
__all__ = [
    "Calls",
    "CallsConditions",
    "CallsFilters",
    "CallsRule",
    "Classes",
    "ClassesConditions",
    "ClassesFilters",
    "ClassesRule",
    "Comments",
    "CommentsConditions",
    "CommentsFilters",
    "CommentsRule",
    "ExceptHandlers",
    "ExceptHandlersConditions",
    "ExceptHandlersFilters",
    "ExceptHandlersRule",
    "Functions",
    "FunctionsConditions",
    "FunctionsFilters",
    "FunctionsRule",
    "Made",
    "Modules",
    "ModulesConditions",
    "ModulesFilters",
    "ModulesRule",
    "Pattern",
    "Project",
    "References",
    "ReferencesConditions",
    "ReferencesFilters",
    "ReferencesRule",
    "Rule",
    "Variables",
    "VariablesConditions",
    "VariablesFilters",
    "VariablesRule",
    "and_",
    "calls",
    "classes",
    "comments",
    "define_condition",
    "define_predicate",
    "each",
    "except_handlers",
    "files",
    "functions",
    "modules",
    "modules_named",
    "not_",
    "or_",
    "pattern",
    "project",
    "references",
    "silent",
    "stdlib",
    "third_party",
    "variables",
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "Argument",
    "Call",
    "CannotJudge",
    "Condition",
    "DeclarationContradicted",
    "EngineFault",
    "EnvironmentNotRead",
    "Finding",
    "Function",
    "Parameter",
    "Predicate",
    "Receipt",
    "Refused",
    "RootsNotRead",
    "SilentExclusion",
    "rules_of",
    "rules_test",
]

# Where an author finds them, and so what pytest's filters and a traceback call them: not the file each is written in.
for _public in (DeclarationContradicted, EnvironmentNotRead, RootsNotRead, Receipt):
    _public.__module__ = __name__
