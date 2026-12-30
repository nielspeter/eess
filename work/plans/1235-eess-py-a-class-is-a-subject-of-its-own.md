# Plan 1235: eess-py: a class is a subject of its own

## Status

- **State:** Draft — the design is the review's of [proposal 045](../proposals/045-py-a-class-is-a-subject-of-its-own.md), 2026-12-30; nothing built, not frozen.
- **Implements:** [proposal 045](../proposals/045-py-a-class-is-a-subject-of-its-own.md)
- **Priority:** Medium — a missing capability and no false green. An adopter's decision records speak of classes, and no rule can.
- **Effort:** Medium — nine tasks of about an hour each, of which two (tasks 3 and 4) may take two.
- **Created:** 2026-12-30
- **Needs:** the amendment of [ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) of 2026-12-30 (rule 8), written with this plan; the build of
  [plan 1069](./1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md) merged first, which changes the same files.

## Problem

"A repository extends the base of the repositories and lives under `app/db`." "Every exception of ours derives from `AppError`." "One kind of
object is made in one place, and a subclass is another way to make one." eess-py has no subject for a class. `references(p)…not_read("httpx.Client")` finds
`class Ours(httpx.Client)` today, but a type hint too, no grandchild whose parent stands in an allowed file, and it cannot require a base.

## What a rule can say when this is done

```python
classes(p).that().extend("app.db.base.Repository").and_().do_not_reside_in("app/db/**").should().not_exist()
classes(p).that().extend("Exception").and_().reside_in("app/**").should().extend("app.errors.AppError")  # and AppError itself excluded
classes(p).that().have_name_matching(pattern(r"Repository$")).should().extend("app.db.base.Repository")  # and the base excluded
```

**Words.** Filters: `extend`, `reside_in`, `do_not_reside_in`, `have_name_matching`. Conditions: `extend`, `have_name_matching`, `not_exist`. Declarations: `expect_empty`, `expect_non_empty`,
`expect_missing`. Every other word waits for a rule that asks: `reside_in` as a condition (no subject of eess-py has it, and the first line above says it), `have_decorator`
(ask B of [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md)), `satisfy()` with a record, `select()`.

## Decisions

Each is from the three reviews, which agree on it unless it is said otherwise. The numbers are the reviewers' own counts by a reader over Python's `ast`; they are sizes, not
verdicts.

1. **The relation is the bases as the `class` statements write them**, each by the name it resolves to, at any depth. A class does not extend itself, a metaclass is no base,
   `ABCMeta.register` and a structural `Protocol` are not seen. `issubclass` is another relation: it says yes of all four, and of the class itself.
2. **What a base that is not read means depends on whose class the rule names.**

   | the rule names           | the base is                                                                   | the answer                      |
   | ------------------------ | ----------------------------------------------------------------------------- | ------------------------------- |
   | a class of the project's | of somebody else's package, of the standard library or a builtin, read or not | no, and nothing outside is read |
   | a library's class        | of the standard library or a builtin                                          | no                              |
   | a library's class        | of an installed package                                                       | its source is followed          |
   | a library's class        | of a package that is not installed, compiled, or whose source does not say    | not known                       |
   | any class                | of a module of the project's own that is not found                            | not known                       |

   Taken as the proposal had it, 58 % of the classes of 308 projects with nothing installed would be "not known"; so it is 2.3 %, and none in the median project. The limit of the first line,
   to state on the page: an installed plugin that extends the application.

3. **A builtin's bases are the interpreter's to say**, since no source has them (`class E(ValueError)` is an `Exception`). The host sends them beside the builtins' names, as
   [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1 has the names. Until task 6 is in, a builtin named in `extend` is refused by name and never answered "no".
4. **`extend` may name whatever a module binds to a value**, `Base = declarative_base()` and `db.Model` too (22 of 181 applications), and is held to that binding. A module, a function
   (`typing.NamedTuple` and `typing.TypedDict` excepted, which are written as bases) and a name that nothing binds fail the rule, as in `not_call`.
5. **A name bound more than once** answers yes where every binding does and no where none does; else it is not known. One certain yes among a class's bases is enough, whatever the others are.
   `class Order(Order)` has the earlier `Order` as its base.
6. **One finding for one break.** A cause stands where the chain breaks and does not name the class asked about, so that forty models under one `Base = make()` are one finding, which says how many wait on it. It
   can be neither waived nor baselined ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5), as a condition too: "not known" is never "does not extend".
7. **A run says what it selected**, `0 of 125 classes extend "httpx.Client"`, above all under `not_exist()`, where none is green.
8. **A nested class and one in a function are elements** as methods are of `functions(p)`; their bases are looked up in their own scope.
9. **One word for the filter and the condition**, `extend`. The plan's reader gives the kind by the phase; it is built once, and
   [proposal 046](../proposals/046-py-a-call-inside-the-functions-a-rule-selects.md) and ask B of [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md) can use it. The architect named the alternative, two words as in `eess_mermaid`.
10. **No third way to follow a name.** `is_enumeration` (`native/crates/eess-py-native/src/variables.rs:95`) climbs bases for one question and `classes.rs` for another. One module, `heritage.rs`, on `names/` and
    `settle.rs`, three-valued; `is_enumeration` is its first caller.
11. **`have_name_matching` is in the first version**, against the architect's shorter list: only a name selects the class that forgot its base. It takes `pattern(…)`, as `eess_mermaid`'s.

**What proves it.** The recorder's evaluator reads and runs nothing; it is held against Python by the written bases (`types.get_original_bases`, walked upwards), in this repository's own fixtures. An import that fails shows Python
nothing, and that is where the easiest mistake would hide. So each "not known" for a missing module is recorded in **two worlds**: the module supplied once so that the class extends what is named, and once so that it does
not. "Not known" is right where the two differ, and "no" where both say no.

## Tasks

Each carries its recorded cases, Rust tests and a sabotage row for each branch that decides, and each is safe to merge alone: until task 5 a base outside the project that matters is a cause.

- [ ] **1. The base under a subscript is a fact.** `Repository[Order]` has the name `Repository` in `base_names` (`native/crates/eess-py-native/src/facts.rs`, `native/conformance/record/py/facts.py`), recorded on four Pythons.
- [ ] **2. `names/` says what else a name may be:** a base that stands in a class's body or in a function, and what is taken of a value (`held.Error`). Closes [bug 1233](../bugs/1233-py-a-base-in-a-classs-body-is-read-as-the-modules-class.md) and
      [bug 1234](../bugs/1234-py-an-exception-taken-of-a-value-is-passed-over.md), red first through `variables` and `except_handlers`.
- [ ] **3. `heritage.rs` over the project's own classes**, with `is_enumeration` as its first caller, and the evaluator's half. The recorded `variables` cases stay as they are.
- [ ] **4. `classes(p)`** with the folder filters, `have_name_matching`, `not_exist`, the declarations and the count of decision 7. Beside 2 and 3.
- [ ] **5. `extend` as a filter:** the check of its name, the causes at their place, the first line of the table in decision 2.
- [ ] **6. Outside the project:** the source of an installed package, the builtins' bases from the host, the rest of that table.
- [ ] **7. `extend` as a condition** (decision 9).
- [ ] **8. The evaluator held against Python**, the two worlds, and two rules of this repository's own in `arch_rules.py`, each with a planted class that fails it: an exception of `eess`'s extends `_Sent`
      (`packages/core/python/src/eess/_refusals.py:24` has the reason: without it a pool of processes never answers), and a dialect's hook is in its `_runtime.py`.
- [ ] **9. The page, the README and the changesets.** A choice table (to forbid making one, any mention, a subclass; to require a base), the base itself excluded in the first example, what is not seen, and the clash of
      `eess_mermaid.classes` with `eess_py.classes`. The recipe with `not_read` can go in before all else.

## Test inventory

| break class                                                                             | what holds it                                                                                         |
| --------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| a grandchild, an alias, a base in another module, a subscript, a nested base are missed | tasks 1 to 5: recorded rules, a row each                                                              |
| the class itself, a metaclass, a same-named class elsewhere, one binding of two count   | tasks 3 and 5: recorded rules, a row each                                                             |
| a library's missing base is "no" though the rule names another library's class          | task 8: the two worlds, a row                                                                         |
| a missing module of the project's own is taken for somebody else's                      | task 5: a recorded rule, a row                                                                        |
| an ordinary project is noisy                                                            | task 6: Django, Pydantic and SQLAlchemy installed, `extend` of a class of the project's own, no cause |
| a name that is a module, a function or nothing is accepted                              | task 5: a recorded rule and its `Fix:`, applied                                                       |
| none is selected and nothing says so                                                    | task 4: the run's line                                                                                |

## Out of scope

- What a class's methods call ([proposal 046](../proposals/046-py-a-call-inside-the-functions-a-rule-selects.md)), its members, a decorator's arguments, what an object's class is where it is used.
- "A call of X or of any subclass of X": it cannot be said, and the page says so.
- A class made by a call (`type("X", (Base,), {})`, `NamedTuple("X", …)`) as a subject: `classes(p)` is each `class` statement.
- "Directly extends": [ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) rule 7 gives it a word of its own when a rule asks.
- A Mermaid diagram held to Python's classes: it needs `select()` and a record first.
