# Proposal 037 — py: a module does not reach another through the modules it imports

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed: no dialect has a transitive import condition. The direct half measured on eess-py 1.0.0; no design spiked.
**Priority:** Medium — a missing capability: a sentence of an adopter's own documents could be written by half only, and the half that is written passes over the half that is not. No false green by eess-py's own words: `not_import` says "import", and is documented as what a module imports itself.
**Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28, by an agent acting as its first outside user; the direct half verified here on an invented project.
**Affects:** `eess-py` (`modules(...)`, a new condition beside `not_import`); the engine's import graph (`native/crates/eess-py-native/src/cycles.rs`). Nothing in the kernel.

## Problem

An architecture sentence is often about what a module can set in motion, not about its own import lines: "lending
opens no database". The adopter's document said a sentence of that kind of one module. `not_import` judges the
module's own imports, so the rule that could be written says the direct half: the module does not itself import what
the sentence forbids. Through two of its own project's modules it did reach a module that imports it. The rule is
green, and its `because` quotes a sentence the code does not keep.

The author knew, and wrote the narrowing into the rule file. A reader of the green does not.

## Evidence

Measured 2026-12-28 on eess-py 1.0.0 (from PyPI, Python 3.13), an invented project:

```
app/__init__.py
app/loans.py      from app import shelf
app/shelf.py      import sqlite3
```

```python
modules(p).that().reside_in("app/loans.py").should().not_import(modules_named("sqlite3"))
.rule(id="loans/no-database", because="lending opens no database")
```

`✓ eess — 1 rule across 1 file · 0 failing`, and `loans/no-database looked at 1 of the 4 Python files read`.
`app/loans.py` reaches `sqlite3` in one step through `app/shelf.py`.

The survey (the descriptions `native/api/*.json`, read whole for names of the kind): eess-py has `notImport`,
`onlyImport` and `beFreeOfCycles`; eess-ts has `dependOn`, `notDependOn`, `onlyDependOn` and `mustNotDependOn`, each of a
file's own imports; eess-mermaid's `dependOn` and `notDependOn` are of a diagram's own arrows. No condition in the
family follows an import through another module. The word "transitive" stands in no document of eess-py's.

What exists to build on: the engine already makes the graph of the project's modules and their imports for
`be_free_of_cycles()`, with its ways to count an import (`ignoring="deferred-imports"`, and what
`if TYPE_CHECKING:` holds is left out), and already says which imports it cannot place.

From the trial, in its own figures: one rule of 13 was written narrower than its sentence for this reason.

**Added 2026-12-28: an adopter of eess-ts has asked.** The open question below says "no adopter of eess-ts has asked". A
Next.js App Router project now has, for "what a client file imports is browser code too", and wrote the walk by hand
with `definePredicate` ([proposal 044](./044-ts-a-module-by-its-directive-and-what-it-imports.md),
which holds the lines). So the ask is met in two dialects.

**Added 2026-12-30: one design for both dialects.** The comparison of eess-ts and eess-py looked for the condition in both and found it in neither: this record's `not_reach` and ask B of
[proposal 044](./044-ts-a-module-by-its-directive-and-what-it-imports.md) are one walk, asked for once in each language. They are to be ruled together, with one word and one answer to each open
question below (a deferred or a type-only import, an import that cannot be placed, how the way is told), and built by a plan for each engine. The first open question, "eess-py's alone, or the family's?", is
answered by the two asks: the family's.

## Proposed API

A shape to argue with, not a design:

```python
modules(p).that().reside_in("app/loans.py").should().not_reach(modules_named("sqlite3"))
```

- It takes the targets `not_import` takes (`modules_named`, `files`, `stdlib()`, `third_party()`).
- It follows imports through the project's own modules only: what an installed package imports is not read.
- A finding names the way: `app/loans.py` → `app/shelf.py` → `sqlite3`, at the line of the first import of the way, as a
  cycle's finding names its way.
- It takes `ignoring=`, as `be_free_of_cycles` does, with the same meanings.

## Alternatives considered

- **Widen the selection:** `modules(p).that().reside_in("app/**").should().not_import(...)` forbids the import in every
  module, which is another rule: the adopter's other modules may open the database.
- **The author's own function** over modules (`satisfy()`), walking imports by hand: `satisfy()` is offered on
  `functions` only, and a hand-written walk does not know what the engine knows of an import it cannot place.
- **A depth:** `not_import(..., through=2)`. A number nobody can justify.

## Acceptance criteria

- **A way of two steps is found.** The project above goes red, and the finding names both steps. Break class: the
  condition reads the selected module's own imports only (today's `not_import`), and passes.
- **An import on the way that cannot be placed is a cause, never a pass**
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)): where a module on any way from the
  selected one has an import that is "not known", the rule says so and does not pass. Break class: the walk stops at
  what it cannot place and reports nothing.
- **A way through a cycle ends.** Break class: a walk that does not mark what it has seen.
- **Non-vacuity:** `examined` counts the modules selected, not those walked; a rule that selects none says so as
  `not_import` does. A target that names nothing fails the rule as it does for `not_import`.
- **A bound** on the walk, if it has one, is [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)'s: running out is a finding.

## Open questions

- Is this eess-py's alone, or the family's? eess-ts's `notDependOn` has the same direct reading, and no adopter of
  eess-ts has asked. If it is the family's, the word is decided once ([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) decided the like for heritage: one word, one meaning across the family).
- The word: `not_reach`, or `not_import(..., through="imports")`, or a filter on the target.
- Does a deferred import count by default? `be_free_of_cycles` counts it unless told otherwise; "what a module can set
  in motion" suggests the same.
- What a way through a package's `__init__.py` is: importing `app.shelf` runs `app/__init__.py` first, so what that
  file imports is reached by every module of the package.
- The cost on a large project, measured before it is promised ([plan 1062](../plans/1062-eess-py-after-its-first-release.md), group A, measures what the graph costs today).

## Scope

One condition on `modules`. Not: calls reached through other functions (a call graph), a transitive `only_import`, or
anything of what an installed package imports.
