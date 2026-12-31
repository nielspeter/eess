"""What each step of the builder gives, in types (plan 0686, task 60): `tests/test_types.py` holds mypy `--strict` to
no error here, and each `assert_type` fails it where the step gives another type. One chain per subject, from its
entry to its terminal, with the shared steps on the first."""

from __future__ import annotations

from collections.abc import Callable
from typing import assert_type

from eess_py import (
    Call,
    Calls,
    CallsConditions,
    CallsFilters,
    CallsRule,
    CannotJudge,
    Classes,
    ClassesConditions,
    ClassesFilters,
    ClassesRule,
    Comments,
    CommentsConditions,
    CommentsFilters,
    CommentsRule,
    ExceptHandlers,
    ExceptHandlersConditions,
    ExceptHandlersFilters,
    ExceptHandlersRule,
    Finding,
    Function,
    Functions,
    FunctionsConditions,
    FunctionsFilters,
    FunctionsRule,
    Made,
    Modules,
    ModulesConditions,
    ModulesFilters,
    ModulesRule,
    Predicate,
    Project,
    Receipt,
    References,
    ReferencesConditions,
    ReferencesFilters,
    ReferencesRule,
    Rule,
    Variables,
    VariablesConditions,
    VariablesFilters,
    VariablesRule,
    and_,
    calls,
    classes,
    comments,
    define_condition,
    define_predicate,
    each,
    except_handlers,
    files,
    functions,
    modules,
    modules_named,
    not_,
    or_,
    pattern,
    project,
    references,
    rules_of,
    rules_test,
    stdlib,
    third_party,
    variables,
)


def is_mine(function: Function) -> bool:
    if function.returns is None:
        raise CannotJudge("it says nothing of what it returns")
    return function.returns == "int"


def says_check(call: Call) -> bool:
    return any(argument.kind == "keyword" and argument.name == "check" for argument in call.arguments)


p = project(".", script_dirs=["scripts"], ignore=("build/**",), runs="members")
assert_type(p, Project)

# What a target is made of; a list of names is given with `*`, as anywhere in Python.
assert_type(files("app/**", "lib/**"), Made)
assert_type(modules_named("psycopg"), Made)
assert_type(modules_named(*["psycopg", "openai"]), Made)
assert_type(stdlib(), Made)
assert_type(third_party(), Made)

# Modules, with every shared step.
assert_type(modules(p), Modules)
assert_type(modules(p).that(), ModulesFilters)
some = modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
assert_type(some, ModulesFilters)
assert_type(modules(p).reside_in("app/**"), Modules)
assert_type(some.should(), ModulesConditions)
assert_type(some.should().not_import(stdlib(), files("x/**")), ModulesRule)
assert_type(some.should().only_import(stdlib()), ModulesRule)
assert_type(some.should().be_free_of_cycles(ignoring="deferred-imports"), ModulesRule)
assert_type(some.should().expect_empty(), ModulesRule)
assert_type(some.should().expect_non_empty(), ModulesRule)
rule = some.should().not_import(third_party())
assert_type(rule.because("why"), ModulesRule)
assert_type(rule.rule(id="a/b", because="why", suggestion="do", docs="where", imperative="Do."), ModulesRule)
assert_type(rule.excluding("app.db"), ModulesRule)
assert_type(rule.expect_empty().expect_non_empty().expect_all_excluded(), ModulesRule)
assert_type(rule.expect_missing("psycopg"), ModulesRule)
assert_type(rule.because("why").and_should(), ModulesConditions)
assert_type(rule.and_should().be_free_of_cycles(), ModulesRule)

# The terminals, and what `RULES` holds.
assert_type(rule.check(), None)
assert_type(rule.check(format="github"), None)
assert_type(rule.warn(), None)
assert_type(rule.violations(), Receipt)
assert_type(rule.violations()[0], Finding)
assert_type(rule.violations().examined, int)
RULES: list[Rule] = [rule, functions(p).should().have_type_hints()]
assert_type(rules_of(RULES), list[Rule])
assert_type(rules_of([rule]), list[ModulesRule])
assert_type(rules_test(RULES), Callable[[Rule], None])
assert_type(rules_test(lambda: RULES), Callable[[Rule], None])

# Functions.
assert_type(functions(p), Functions)
assert_type(functions(p).that(), FunctionsFilters)
assert_type(functions(p).that().are_public().and_().are_methods().are_async(), FunctionsFilters)
assert_type(functions(p).that().have_decorator("a.b", "c.d"), FunctionsFilters)
mine = define_predicate("are mine", is_mine)
assert_type(mine, Predicate[Function])
assert_type(functions(p).that().satisfy(mine).and_(), FunctionsFilters)
assert_type(functions(p).that().satisfy(define_predicate("are short", lambda function: len(function.params) < 3)), FunctionsFilters)
assert_type(and_(mine, not_(mine)), Predicate[Function])
assert_type(functions(p).that().satisfy(or_(mine, not_(define_predicate("are short", lambda function: len(function.params) < 3)))), FunctionsFilters)
assert_type(functions(p).should(), FunctionsConditions)
assert_type(functions(p).should().satisfy(define_condition("be short", each(lambda function: len(function.params) < 3, "is long"))), FunctionsRule)
assert_type(functions(p).should().not_have_type_hints(), FunctionsRule)
assert_type(
    functions(p).should().have_type_hints(ignore_star_args=True, ignore_init_return=True, refuse_any=True), FunctionsRule
)
assert_type(functions(p).should().have_type_hints().expect_missing("a.b").and_should(), FunctionsConditions)

# Calls.
assert_type(calls(p), Calls)
assert_type(calls(p).that().reside_in("app/**"), CallsFilters)
assert_type(calls(p).that().call("subprocess.run", "subprocess.call"), CallsFilters)
says_so = define_predicate("say `check=`", says_check)
assert_type(says_so, Predicate[Call])
assert_type(calls(p).that().call("subprocess.run").satisfy(not_(says_so)).and_(), CallsFilters)
assert_type(calls(p).should(), CallsConditions)
assert_type(calls(p).should().satisfy(define_condition("be short", each(lambda call: len(call.arguments) < 9, "is long"))), CallsRule)
assert_type(calls(p).should().not_call("os.getenv", "os.putenv"), CallsRule)
assert_type(calls(p).should().not_call("os.getenv").and_should(), CallsConditions)

# References.
assert_type(references(p), References)
assert_type(references(p).that().reside_in("app/**"), ReferencesFilters)
assert_type(references(p).should(), ReferencesConditions)
assert_type(references(p).should().not_read("os.environ"), ReferencesRule)
assert_type(references(p).should().not_read("os.environ").and_should(), ReferencesConditions)

# Except handlers.
assert_type(except_handlers(p), ExceptHandlers)
assert_type(except_handlers(p).that().catch_broadly(), ExceptHandlersFilters)
assert_type(except_handlers(p).should(), ExceptHandlersConditions)
assert_type(except_handlers(p).should().not_be_silent(), ExceptHandlersRule)
assert_type(except_handlers(p).should().not_be_silent().and_should(), ExceptHandlersConditions)

# Variables.
assert_type(variables(p), Variables)
assert_type(variables(p).that().are_public().are_class_fields(), VariablesFilters)
assert_type(variables(p).should(), VariablesConditions)
assert_type(variables(p).should().have_type_hints(refuse_any=True), VariablesRule)
assert_type(variables(p).should().have_type_hints(enumerations=["django.db.models.TextChoices"]), VariablesRule)
assert_type(variables(p).should().not_have_type_hints().and_should(), VariablesConditions)

# Comments.
assert_type(comments(p), Comments)
assert_type(comments(p).that().are_type_ignores(), CommentsFilters)
assert_type(comments(p).should(), CommentsConditions)
assert_type(comments(p).should().have_a_reason(), CommentsRule)
assert_type(comments(p).should().have_a_reason().and_should(), CommentsConditions)

# Classes.
assert_type(classes(p), Classes)
assert_type(classes(p).that().have_name_matching(pattern("Repository$")).and_(), ClassesFilters)
assert_type(classes(p).that().extend("app.orm.Model", "app.db.Base"), ClassesFilters)
assert_type(classes(p).that().extend("absent.Model").should().not_exist().expect_missing("absent.Model"), ClassesRule)
assert_type(classes(p).should().extend("app.orm.Model", "app.db.Base").and_should().have_name_matching(pattern("Model$")), ClassesRule)
assert_type(classes(p).should(), ClassesConditions)
assert_type(classes(p).should().not_exist(), ClassesRule)
assert_type(classes(p).should().expect_non_empty(), ClassesRule)
assert_type(classes(p).should().not_exist().and_should(), ClassesConditions)
