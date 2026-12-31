# Proposal 042 — py: what a rule cannot yet say of a handler, a decorator, a class, a text, and what a call reaches

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed on the released package: its seven subjects, their conditions and the fields of `Function`. The two asks with a reproduction were run on eess-py 1.0.0; no design spiked. It is a list of five separate asks from one adoption, to be split or dispatched one by one. Ask C, a class, is [proposal 045](./045-py-a-class-is-a-subject-of-its-own.md) since 2026-12-30; A, B and D are here. Ask E is answered since 2026-12-31: a limit, which [the guide](../../docs/python.md#what-a-module-loads) states.
**Priority:** Medium — missing capabilities, and no false green: each is a sentence of an adopter's decision records that eess-py could not write, and each was left out of the rule file, by name, and not written by half.
**Origin:** inbound · the trial of eess-py 1.0.0 on the first Python adopter, 2026-12-28: 29 rules written from its decision records, and eight sentences that could not be written; the two cases with a reproduction verified here on invented projects.
**Affects:** `eess-py` (`except_handlers`, `functions` and its `Function` record; new subjects). Nothing in the kernel.

## Problem

A project that writes its architecture down as decisions has sentences of more kinds than "who imports whom". The
trial wrote 29 of them and stopped at these, each for want of a word:

- **A. What a handler does.** "A failure is raised outside the `except` that caught it", so that the caught exception
  is not kept as the context of the one raised. `except_handlers` has one condition about a handler's body,
  `not_be_silent()`, and it asks the opposite question.
- **B. A decorator as a condition.** "A function registered as a task is audited too." `have_decorator` is a filter; nothing asks it of the functions selected, and nothing says "has A and not
  B".
- **C. A class.** "One kind of object is made in one place", where a subclass of a library's class is another way
  to make one. eess-py has no subject for classes: nothing selects them, their bases or their decorators.
- **D. A text in the code.** A sentence about a string literal (a header's name, a path, a key) has no subject.
- **E. What a call reaches.** A sentence about what a function sets in motion through the functions it calls, or
  through a method of an object. eess-py judges the call as written and says so of a method: it "does not follow
  which class an object is of".

## Evidence

Measured 2026-12-28 on eess-py 1.0.0 (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), invented projects.

**The survey.** The package has seven subjects: `calls`, `comments`, `except_handlers`, `functions`, `modules`,
`references`, `variables`. `except_handlers(p).should()` offers `not_be_silent`, `not_exist`, `expect_empty`,
`expect_non_empty`, and no `satisfy`. `functions(p).should()` offers `have_type_hints`, `not_have_type_hints`,
`not_exist`, `expect_empty`, `expect_non_empty`, `satisfy`. A `Function` handed to the author's own function has
`name`, `qualname`, `is_async`, `in_class`, `params`, `returns`, `file`, `path`, `line`.

**A.** Three functions, each with `except Exception`:

```python
def flagged(source):            # the adopter's required form
    failed = False
    try:
        value = source.read()
    except Exception:
        failed = True
    if failed:
        raise FetchFailed("the source gave nothing")
    return value


def raised_inside(source):      # the form it forbids: the caught exception becomes the context
    try:
        return source.read()
    except Exception:
        raise FetchFailed("the source gave nothing")


def swallowed(source):
    try:
        return source.read()
    except Exception:
        return None
```

`except_handlers(p).that().reside_in("depot/**").and_().catch_broadly().should().not_be_silent()` finds `flagged` and
`swallowed` and passes `raised_inside`: "`except Exception` is silent: it raises nothing, calls nothing and does not
use the exception it catches". **That is what the condition says it does** (its docstring: "The handler raises, calls
something (a log's method, say) or uses the exception it caught"; the guide: "A broad `except` that raises nothing,
calls nothing and does not use the exception it caught"). It is no defect. For this project the one rule about
handlers reds the form its records require and passes the form they forbid, so the rule was not handed over. On its
real code it found three handlers, each of the required form (its figures).

**B.** Two functions decorated `@task(…)`, one of them also `@audited`. The selection
`functions(p).that().reside_in("depot/**").and_().have_decorator("depot.jobs.task")` holds both. A condition of the
author's own is asked of both and can tell them apart by nothing: the record has no decorators. There is no
`do_not_have_decorator`, and `not_()` is not in 1.0.0.

**C, D, E** have no reproduction: there is no door to try. They are the adopter's sentences, as its report gives
them, and the survey above shows that no subject takes them.

**What already covers a part:**

- A handler handed to a function of the author's own is task 106 of
  [plan 1062](../plans/1062-eess-py-after-its-first-release.md) ("`satisfy()` and the records of the other five
  subjects, one at a time, when a rule asks for one: `except_handlers` first"). This adoption is a rule that asks.
- The arguments of a decorator that is called (what `@task(…)` is given) are in
  [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), which gives a call's arguments
  to the author's function and says of a class's bases that they "are a fact of the class already". It builds no
  condition and no subject.
- "Has A and not B" over an author's predicates is
  [plan 1068](../plans/completed/1068-eess-py-combines-an-authors-predicates.md), built after the release.
- eess-ts has `classes()` with heritage ([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md)),
  which is the family's word for C.

**Added 2026-12-30: A and B again, on eess-py 1.1.2** (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI), by the comparison of eess-ts and eess-py:

- **A stands.** `except_handlers(…).should()` still offers `not_be_silent`, `not_exist` and the two declarations, and no `satisfy`. In eess-ts it is said today, by
  `definePredicate` over a function's `catch` blocks.
- **B stands, and no route is left to it.** `have_decorator` is a filter alone. `and_`, `or_` and `not_` are in the release
  ([plan 1068](../plans/completed/1068-eess-py-combines-an-authors-predicates.md)), and they combine an author's own predicates: `not_` takes no filter of the builder's, and an
  author's function cannot ask for a decorator, for the record `Function` has none. So "a task that is not audited" cannot be written, by a word or by hand. One field, `decorators` on
  `Function`, each with the name it resolves to, would open both.
- **Where `satisfy()` is.** On `functions`, as a filter and as a condition. On `calls` too since 2026-12-30 ([plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)).
  `modules`, `references`, `except_handlers`, `variables` and `comments` have none (task 106 of [plan 1062](../plans/1062-eess-py-after-its-first-release.md)). eess-ts has it on every subject, and
  it is how a TypeScript project writes what no word says; so each subject without it is a wall and not a longer way. After `except_handlers` the comparison met a wish on `modules` (a rule about a file's name).
- A call inside a chosen function is none of the five: [proposal 046](./046-py-a-call-inside-the-functions-a-rule-selects.md).

## Proposed API

Shapes to argue with; none is designed, and each ask is its own.

- **A.** `except_handlers(p).….should().not_raise()`, and its opposite, read from the handler's own body; or no new
  word, once task 106 hands the handler to the author's function with what its body raises and calls.
- **B.** `functions(p).….should().have_decorator("depot.jobs.audited")`, and `do_not_have_decorator` as a filter;
  and `decorators` on `Function`, each with the name it resolves to.
- **C.** `classes(p)`, with the family's heritage words: [proposal 045](./045-py-a-class-is-a-subject-of-its-own.md).
- **D.** A subject for string literals, with where each stands.
- **E.** Not proposed as a word: what a call reaches through other calls is a call graph, and through an object's
  methods a type. Listed so that the limit has a record.
  **Answered 2026-12-31: a limit, and not to be built.** The spike of [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md#the-spike) made such a graph for the adopter's own sentences: 30 functions say that they call no model. 25 passed and 5 were red, and each of the 5 was wrong: the way ends where a function is handed `None`, which no graph of calls reads. [The guide](../../docs/python.md#what-a-module-loads) says it once, and names what holds such a sentence: a test that runs the function with the network shut.

## Alternatives considered

- **Widen `not_be_silent()`** to read a flag the handler sets and the code after the `try` raises on. It would pass
  the adopter's form and still not say its rule, which is that the handler raises nothing.
- **Leave A and B to the author's function alone** (task 106, and `decorators` on the record). Enough for one project;
  a rule every project with handlers writes then has no word, and each writes its own.
- **A general `satisfy()` with the syntax node** for all five. That is the question of
  [proposal 035](./035-py-whether-a-records-node-is-promised.md), Held.

## Acceptance criteria

- **A:** over the three functions above, a rule "a broad handler raises nothing" finds `raised_inside` alone. Break
  class: a `raise` in a function defined inside the handler, or in a nested `try`'s own handler, is read as the
  handler's. A handler whose body cannot be read is a cause, never a pass
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
- **B:** over the two functions above, "a task is audited" finds the one that is not. Break class: a
  decorator named by another name than it resolves to (an alias, an object's method) is read by its text. A decorator
  that does not resolve is a cause.
- **C and D:** each new subject says how many it examined and of how many, and a name that names nothing fails the
  rule, as every subject of eess-py's does.
- Each is recorded by the oracle on the Pythons eess-py claims, with a sabotage row for each branch that decides.

## Open questions

- Which of the five is a builder's word and which is left to the author's function. The house has said of arguments:
  no builder condition until rules repeat one ([plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)).
- Whether C is eess-py's alone or follows eess-ts's `classes()` word for word. (Asked in [proposal 045](./045-py-a-class-is-a-subject-of-its-own.md) since 2026-12-30.)
- ~~Whether E is ever in scope, or a limit to state once in the guide.~~ A limit, stated in [the guide](../../docs/python.md#what-a-module-loads) since 2026-12-31.

## Scope

Five asks from one adoption, listed to be dispatched one by one. Not: a call's arguments
([plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)); what a module reaches through
its imports ([proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md)).
