"""Chains that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 60),
whole: a chain refused for another reason than its own proves nothing. `tests/test_types.py` holds the errors of this
file to these comments, none more and none less, and then runs each chain: where no type checker is used, it fails
there too."""

from __future__ import annotations

from typing import assert_type

from eess_py import (
    Call,
    CannotJudge,
    Function,
    ModulesRule,
    Parameter,
    and_,
    calls,
    classes,
    define_condition,
    define_predicate,
    each,
    except_handlers,
    files,
    functions,
    modules,
    modules_named,
    project,
    references,
    rules_of,
    rules_test,
    silent,
    stdlib,
    variables,
)

p = project(".")

# The wrong chains the product review of task 81 measured (2026-12-18), in its order.
modules(p).should().reside_in("app/**")  # E: "ModulesConditions" has no attribute "reside_in"  [attr-defined]
functions(p).that().reside_in("app/**").should().not_import(files("app/**"))  # E: "FunctionsConditions" has no attribute "not_import"  [attr-defined]
modules(p).that().reside_in("app/**").rule(id="x")  # E: "ModulesFilters" has no attribute "rule"  [attr-defined]
modules(p).that().reside_in("app/**").that()  # E: "ModulesFilters" has no attribute "that"  [attr-defined]
modules(p).that().reside_in("app/**").and_should()  # E: "ModulesFilters" has no attribute "and_should"  [attr-defined]
modules(p).that().should().not_import("psycopg")  # E: Argument 1 to "not_import" of "ModulesConditions" has incompatible type "str"; expected "Made"  [arg-type]
project(".", runs="member")  # E: Argument "runs" to "project" has incompatible type "Literal['member']"; expected "Literal['members', 'together']"  [arg-type]
modules(p).should().not_import(stdlib()).rule("my-id")  # E: No overload variant of "rule" of "Rule" matches argument type "str"  [call-overload]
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
calls(p).that().call()  # E: Too few arguments for "call" of "CallsFilters"  [call-arg]
calls(p).should().not_call()  # E: Too few arguments for "not_call" of "CallsConditions"  [call-arg]
references(p).should().not_read()  # E: Too few arguments for "not_read" of "ReferencesConditions"  [call-arg]
modules(p).should().not_import()  # E: Too few arguments for "not_import" of "ModulesConditions"  [call-arg]
modules(p).should().only_import()  # E: Too few arguments for "only_import" of "ModulesConditions"  [call-arg]
modules(p).should().not_import(stdlib()).expect_missing()  # E: Too few arguments for "expect_missing" of "ModulesRule"  [call-arg]
files()  # E: Too few arguments for "files"  [call-arg]
modules_named()  # E: Too few arguments for "modules_named"  [call-arg]
modules(p).should().not_import(stdlib()).rule()  # E: All overload variants of "rule" of "Rule" require at least one argument  [call-overload]
# The type asks for the reason, and a call without one runs, so that no rule of its file is lost to it (`test_exclusions.py`).
silent("app.a")  # E: Too few arguments for "silent"  [call-arg]

# One text where a list of them is meant: each of its letters would be one, and `*` leaves files out.
project(".", ignore="*.gen.py")  # E: Argument "ignore" to "project" has incompatible type "str"; expected "list[str] | tuple[str, ...]"  [arg-type]
project(".", script_dirs="scripts")  # E: Argument "script_dirs" to "project" has incompatible type "str"; expected "list[str] | tuple[str, ...]"  [arg-type]
variables(p).should().have_type_hints(enumerations="app.Kind")  # E: Argument "enumerations" to "have_type_hints" of "VariablesConditions" has incompatible type "str"; expected "list[str] | tuple[str, ...]"  [arg-type]

# An option that a rule file computes and gets `None` for.
project(root=None)  # E: Argument "root" to "project" has incompatible type "None"; expected "str"  [arg-type]
functions(p).should().have_type_hints(refuse_any=None)  # E: Argument "refuse_any" to "have_type_hints" of "FunctionsConditions" has incompatible type "None"; expected "bool"  [arg-type]

# A step given another kind of thing than it takes, as a Python user writes it.
modules(p).that().reside_in(["app/**"])  # E: Argument 1 to "reside_in" of "ModulesFilters" has incompatible type "list[str]"; expected "str"  [arg-type]
modules(p).should().not_import(stdlib)  # E: Argument 1 to "not_import" of "ModulesConditions" has incompatible type "Callable[[], Made]"; expected "Made"  [arg-type]
modules(project)  # E: Argument 1 to "modules" has incompatible type "def project(root: str = ..., *, script_dirs: list[str] | tuple[str, ...] = ..., ignore: list[str] | tuple[str, ...] = ..., runs: Literal['members', 'together'] = ...) -> Project"; expected "Project"  [arg-type]
modules(p).should().be_free_of_cycles(ignoring="deferred_imports")  # E: Argument "ignoring" to "be_free_of_cycles" of "ModulesConditions" has incompatible type "Literal['deferred_imports']"; expected "Literal['deferred-imports']"  [arg-type]
modules(p).should().not_import(stdlib()).check(format="xml")  # E: Argument "format" to "check" of "Terminals" has incompatible type "Literal['xml']"; expected "Literal['terminal', 'json', 'github', 'auto']"  [arg-type]
assert modules(p).should().not_import(stdlib()).check  # E: Function "check" could always be true in boolean context  [truthy-function]
rules_of([modules(p)])  # E: Value of type variable "Rule" of "rules_of" cannot be "Modules"  [type-var]
rules_test([modules(p)])  # E: Value of type variable "Rule" of "rules_test" cannot be "Modules"  [type-var]


# A class's name is asked by a pattern, and what it extends by at least one dotted name, before `should()` and after it.
classes(p).that().have_name_matching("Repository$")  # E: Argument 1 to "have_name_matching" of "ClassesFilters" has incompatible type "str"; expected "Pattern"  [arg-type]
classes(p).should().have_name_matching("Repository$")  # E: Argument 1 to "have_name_matching" of "ClassesConditions" has incompatible type "str"; expected "Pattern"  [arg-type]
classes(p).that().extend()  # E: Too few arguments for "extend" of "ClassesFilters"  [call-arg]
classes(p).should().extend()  # E: Too few arguments for "extend" of "ClassesConditions"  [call-arg]


# What an author writes by hand, asked of `functions` and of `calls` (spike 0875's wrong uses).
def is_short(function: Function) -> bool:
    return len(function.params) < 3


def is_flag(parameter: Parameter) -> bool:
    return parameter.annotation == "bool"


def says_why(function: Function) -> str | None:
    return None if function.returns else "has no return annotation"


def forgets(function: Function) -> bool:  # E: Missing return statement  [return]
    if is_short(function):
        return True


def forgets_why(function: Function) -> str | None:  # E: Missing return statement  [return]
    if is_short(function):
        return "is short"


def is_long(function: Function) -> bool:
    return not function.lines  # E: "Function" has no attribute "lines"; maybe "line"?  [attr-defined]


def says_check(call: Call) -> bool:
    return any(argument.kind == "kw" for argument in call.arguments)  # E: Non-overlapping equality check (left operand type: "Literal['positional', 'keyword', 'var-positional', 'var-keyword']", right operand type: "Literal['kw']")  [comparison-overlap]


calls(p).that().satisfy(define_predicate("say it", lambda call: call.callee == "run"))  # E: "Call" has no attribute "callee"  [attr-defined]
functions(p).that().satisfy(define_predicate("say it", says_check))  # E: Argument 2 to "define_predicate" has incompatible type "Callable[[Call], bool]"; expected "Callable[[Function], bool]"  [arg-type]
calls(p).should().satisfy(define_condition("be short", each(is_short, "is long")))  # E: Argument 1 to "each" has incompatible type "Callable[[Function], bool]"; expected "Callable[[Call], bool]"  [arg-type]
functions(p).that().satisfy(define_predicate("are short", lambda function: function.lines < 3))  # E: "Function" has no attribute "lines"; maybe "line"?  [attr-defined]
functions(p).that().satisfy(define_predicate("are flags", is_flag))  # E: Argument 2 to "define_predicate" has incompatible type "Callable[[Parameter], bool]"; expected "Callable[[Function], bool]"  [arg-type]
functions(p).that().satisfy(define_condition("be short", each(is_short, "is long")))  # E: Argument 1 to "satisfy" of "FunctionsFilters" has incompatible type "Condition[Function]"; expected "Predicate[Function]"  [arg-type]
functions(p).should().satisfy(define_predicate("are short", is_short))  # E: Argument 1 to "satisfy" of "FunctionsConditions" has incompatible type "Predicate[Function]"; expected "Condition[Function]"  [arg-type]
functions(p).that().satisfy(define_predicate("have no return", says_why))  # E: Argument 2 to "define_predicate" has incompatible type "Callable[[Function], str | None]"; expected "Callable[[Function], bool]"  [arg-type]
functions(p).should().satisfy(define_condition("be short", is_short))  # E: Argument 2 to "define_condition" has incompatible type "Callable[[Function], bool]"; expected "Each[Function] | Callable[[list[Function], ConditionContext], list[Finding]]"  [arg-type]
functions(p).should().satisfy(define_condition("be short", each(bool)))  # E: Missing positional argument "message" in call to "each"  [call-arg]
functions(p).that().satisfy(is_short)  # E: Argument 1 to "satisfy" of "FunctionsFilters" has incompatible type "Callable[[Function], bool]"; expected "Predicate[Function]"  [arg-type]
modules(p).that().satisfy(define_predicate("are short", is_short))  # E: "ModulesFilters" has no attribute "satisfy"  [attr-defined]
functions(p).that().satisfy(and_(define_predicate("are short", is_short), is_short))  # E: Argument 2 to "and_" has incompatible type "Callable[[Function], bool]"; expected "Predicate[Function]"  [arg-type]
CannotJudge()  # E: Missing positional argument "why" in call to "CannotJudge"  [call-arg]

# What the instrument itself rests on: a step's type is not `Any`, and a wrong one is told.
assert_type(modules(p), ModulesRule)  # E: Expression is of type "Modules", not "ModulesRule"  [assert-type]
