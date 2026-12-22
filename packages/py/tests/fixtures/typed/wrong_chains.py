"""Chains that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 60),
whole: a chain refused for another reason than its own proves nothing. `tests/test_types.py` holds the errors of this
file to these comments, none more and none less, and then runs each chain: where no type checker is used, it fails
there too."""

from __future__ import annotations

from typing import assert_type

from eess_py import (
    ModulesRule,
    calls,
    except_handlers,
    files,
    functions,
    modules,
    modules_named,
    project,
    references,
    stdlib,
)

p = project(".")

# The wrong chains the product review of task 81 measured (2026-12-18), in its order.
modules(p).should().reside_in("app/**")  # E: "ModulesConditions" has no attribute "reside_in"  [attr-defined]
functions(p).that().reside_in("app/**").should().not_import(files("app/**"))  # E: "FunctionsConditions" has no attribute "not_import"  [attr-defined]
modules(p).that().reside_in("app/**").rule(id="x")  # E: "ModulesFilters" has no attribute "rule"  [attr-defined]
modules(p).that().reside_in("app/**").that()  # E: "ModulesFilters" has no attribute "that"  [attr-defined]
modules(p).that().reside_in("app/**").and_should()  # E: "ModulesFilters" has no attribute "and_should"  [attr-defined]
modules(p).that().should().not_import("psycopg")  # E: Argument 1 to "not_import" of "ModulesConditions" has incompatible type "str"; expected "Made"  [arg-type]
project(".", runs="member")  # E: Argument "runs" to "project" has incompatible type "Literal['member']"; expected "Literal['members', 'together'] | None"  [arg-type]
modules(p).should().not_import(stdlib()).rule("my-id")  # E: Too many positional arguments for "rule" of "Rule"  [call-arg]
modules(p).that().reside_in("app/**", "lib/**")  # E: Too many arguments for "reside_in" of "ModulesFilters"  [call-arg]
except_handlers(p).that().catch_broadly().should().not_be_silent().expect_missing("x")  # E: "ExceptHandlersRule" has no attribute "expect_missing"  [attr-defined]
modules(p).should().not_import(stdlib()).reside_in("app/**")  # E: "ModulesRule" has no attribute "reside_in"  [attr-defined]
# Its twelfth, `.check()`, no class had then: a rule has it now (`right_chains.py`), and a chain with no condition, the
# thirteenth, which every checker let through then, is refused at each terminal and where its plan is asked for.
modules(p).that().reside_in("app/**").check()  # E: "ModulesFilters" has no attribute "check"  [attr-defined]
modules(p).that().reside_in("app/**").should().check()  # E: "ModulesConditions" has no attribute "check"  [attr-defined]
modules(p).should().warn()  # E: "ModulesConditions" has no attribute "warn"  [attr-defined]
modules(p).should().violations()  # E: "ModulesConditions" has no attribute "violations"  [attr-defined]
modules(p).should().request()  # E: "ModulesConditions" has no attribute "request"  [attr-defined]

# With none of what it takes at least one of, which the engine refuses too.
functions(p).that().have_decorator()  # E: Too few arguments for "have_decorator" of "FunctionsFilters"  [call-arg]
calls(p).should().not_call()  # E: Too few arguments for "not_call" of "CallsConditions"  [call-arg]
references(p).should().not_read()  # E: Too few arguments for "not_read" of "ReferencesConditions"  [call-arg]
modules(p).should().not_import()  # E: Too few arguments for "not_import" of "ModulesConditions"  [call-arg]
modules(p).should().only_import()  # E: Too few arguments for "only_import" of "ModulesConditions"  [call-arg]
modules(p).should().not_import(stdlib()).expect_missing()  # E: Too few arguments for "expect_missing" of "ModulesRule"  [call-arg]
files()  # E: Too few arguments for "files"  [call-arg]
modules_named()  # E: Too few arguments for "modules_named"  [call-arg]

# One text where a list of them is meant: each of its letters would be one, and `*` leaves files out.
project(".", ignore="*.gen.py")  # E: Argument "ignore" to "project" has incompatible type "str"; expected "list[str] | tuple[str, ...] | None"  [arg-type]
project(".", script_dirs="scripts")  # E: Argument "script_dirs" to "project" has incompatible type "str"; expected "list[str] | tuple[str, ...] | None"  [arg-type]

# What the instrument itself rests on: a step's type is not `Any`, and a wrong one is told.
assert_type(modules(p), ModulesRule)  # E: Expression is of type "Modules", not "ModulesRule"  [assert-type]
