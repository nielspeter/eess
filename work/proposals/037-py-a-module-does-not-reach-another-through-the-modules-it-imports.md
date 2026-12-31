# Proposal 037 — py: a module does not reach another through the modules it imports

**State:** Draft — filed 2026-12-28, not reviewed, no ruling. Surveyed: no dialect has a transitive import condition. The need, the readings and the finding were spiked 2026-12-31 on real projects, by scripts outside the engine; nothing was built. The design below is the spike's.
**Priority:** Low — a missing capability and no false green by eess's own words: `not_import` says "import", and is documented as what a module imports itself. Medium until the spike: no sentence of a real project waits for it, and the guides ([Python](../../docs/python.md#what-a-module-loads), [TypeScript](../../docs/modules.md#what-a-module-loads)) say what holds such a sentence today. When to take it up is said [below](#when-to-take-it-up).
**Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28, by an agent acting as its first outside user; the direct half verified here on an invented project.
**Affects:** `eess-py` and `@nielspeter/eess-ts`: a condition on `modules(…)`, `not_load` / `notLoad`, beside `not_import` / `notImportFrom`; the engines' import graphs (`native/crates/eess-py-native/src/cycles.rs`, `native/crates/eess-ts-native/src/eval_rest.rs`). Nothing in the kernel.

## Problem

An architecture sentence is often about what a module can set in motion, not about its own import lines: "lending
opens no database". The adopter's document said a sentence of that kind of one module. `not_import` judges the
module's own imports, so the rule that could be written says the direct half: the module does not itself import what
the sentence forbids. Through two of its own project's modules it did reach a module that imports it. The rule is
green, and its `because` quotes a sentence the code does not keep.

The author knew, and wrote the narrowing into the rule file. A reader of the green does not.

**Corrected 2026-12-31: the code keeps that sentence.** The paragraph above says that it does not, and that was read from the imports alone. The sentence is about what the module's functions do: an action on a stored result asks no model. The module does lead, by three modules, to one that imports the client. The functions of the two that stand on that way take the asking function as an argument, the result actions hand on `None` there, and the way ends at "if there is none, refuse". This was read in the code and not run. So the first example is not one of a module that must not reach another: a condition on imports is red over it, and wrong.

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

From the trial, in its own figures: one rule of 13 was written narrower than its sentence for this reason. (By 2026-12-31 there are two, both about what functions do.)

**Added 2026-12-28: an adopter of eess-ts has asked.** The open question below says "no adopter of eess-ts has asked". A
Next.js App Router project now has, for "what a client file imports is browser code too", and wrote the walk by hand
with `definePredicate` ([proposal 044](./044-ts-a-module-by-its-directive-and-what-it-imports.md),
which holds the lines). So the ask is met in two dialects.

**Added 2026-12-30: one design for both dialects.** The comparison of eess-ts and eess-py looked for the condition in both and found it in neither: this record's `not_reach` and ask B of
[proposal 044](./044-ts-a-module-by-its-directive-and-what-it-imports.md) are one walk, asked for once in each language. They are to be ruled together, with one word and one answer to each open
question below (a deferred or a type-only import, an import that cannot be placed, how the way is told), and built by a plan for each engine. The first open question, "eess-py's alone, or the family's?", is
answered by the two asks: the family's.

### The spike

2026-12-31, on copies of the two Python adopters, of four TypeScript projects (this repository is one) and of public applications. The graphs were made by scripts, and with direct imports they find what eess finds (one of the 102 rules has a baseline: 62 findings there, 61 modules here).

**The adopter's sentences are about functions.** 30 functions in two of its modules say that they call no model.

| form                                                                                                                        | the 30 functions                               | the two narrowed rules       |
| --------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------- | ---------------------------- |
| a condition on what the module imports, by any way                                                                          | red over both modules, so over all 30, wrongly | both red, wrongly            |
| a condition on what the function calls, by any way (ask E of [proposal 042](./042-py-five-things-a-rule-cannot-yet-say.md)) | 25 pass, 5 red, wrongly                        | one passes, one red, wrongly |
| what the code does, as read at each red way                                                                                 | all 30 keep their word                         | both keep it                 |

**The rules that projects have today, if they followed imports.** 102 rules that forbid an import: 32 of the Python adopters, 70 of the TypeScript projects. Sorted by what each rule's reason says:

| the sentence is about                                            | rules | find more                 | rightly |
| ---------------------------------------------------------------- | ----- | ------------------------- | ------- |
| a door: "only this module uses the driver"                       | 30    | 10                        | none    |
| a layer: "the lower does not import the upper"                   | 45    | none                      |         |
| what is loaded or shipped: "the browser holds no server package" | 27    | 2, the two narrowed rules | none    |

Whoever uses a door reaches what is behind it, so **`not_import` must never follow imports**, by default or by a setting. A layer rule finds nothing more, for it selects every module that stands between, and such a rule is as strong as one that follows. Only a rule about one or a few modules can miss a way.

**A grown application is a net.** In twenty public applications (9,128 modules), 1,864 of the 4,481 pairs of packages with no direct import have a way by what is loaded (42 %), and 3,422 with the imports made inside functions (76 %).

**What people do write is "importing A loads no B".** At least 28 such checks in five of 185 public projects, each a test that imports the module in a new interpreter. As their tests say it (they were read, not run):

| reading                                                                                                | agrees with the tests  |
| ------------------------------------------------------------------------------------------------------ | ---------------------- |
| what a module loads: no import made inside a function, none for type checking, each package on the way | 28 of 28               |
| the same with the imports made inside functions, which this record first suggested as the default      | 18, and 10 wrongly red |
| `not_import` today                                                                                     | 23, and 5 wrongly red  |

Eight of the 28 load 34 modules or more, and the other twenty few, so their agreement says less.

**The other adopter's rule has another holder.** The server file of the Next.js site begins with `import "server-only"`, and by Next.js's documents the build fails where a Client Component imports such a file ([proposal 044](./044-ts-a-module-by-its-directive-and-what-it-imports.md)).

## Proposed API

```python
modules(p).that().reside_in("app/cli.py").should().not_load(modules_named("sqlite3"))
```

- **The word is `not_load`, `notLoad` in TypeScript.** It says without an option which imports count: those that run when the module is loaded. That is the set each engine has for cycles: eess-ts's `beFreeOfCycles()`, and eess-py's `be_free_of_cycles(ignoring="deferred-imports")`. Filed as `not_reach`, which promises what a module "can set in motion"; the spike shows that a module's imports do not answer that.
- It takes the targets `not_import` and `notImportFrom` take. No option, no depth, no `only_load`, no filter.
- It follows imports through the project's own modules only: what an installed package loads is not read, and the guide says so.
- **One finding for each import of the selected module that leads there**, at that import's line, with its shortest way, in the words the cycles have. So a waiver has a line to stand on, and mending one way uncovers no other. A finding's identity is the module, the import and the target, and not the way: a shorter way must not make a baseline stale.

  ```
  `from app import shelf` loads `sqlite3`, which the rule forbids: `app/loans.py:1` → `app/shelf.py:1`
  ```

**What cannot be followed**, each as the family has it:

| on the way                                            | what is said                                                                                                                                                 |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| an import inside a function, an `import()` made later | passed over: it is not loaded with the module                                                                                                                |
| `if TYPE_CHECKING:`, `import type`                    | passed over: it never runs                                                                                                                                   |
| an import that cannot be placed, in Python            | a cause, where a selected module leads to it, as for cycles                                                                                                  |
| an import that does not resolve, in TypeScript        | to be settled first: eess-ts says nothing of it for cycles ([bug 0975](../bugs/0975-an-import-without-a-file-extension-that-tsc-refuses-is-not-followed.md)) |
| an import by a computed name                          | passed over, and the guide says so, as for `not_import`                                                                                                      |

Causes in Python are rare: in 14 projects, 22 of 3,873 modules have one, and 3 % lead to one. In a fifteenth, whose packages were not installed, 61 % do.

## Alternatives considered

- **Widen the selection:** `modules(p).that().reside_in("app/**").should().not_import(...)` forbids the import in every
  module, which is another rule: the adopter's other modules may open the database.
- **The author's own function** over modules (`satisfy()`), walking imports by hand: `satisfy()` is offered on
  `functions` only, and a hand-written walk does not know what the engine knows of an import it cannot place.
- **A depth:** `not_import(..., through=2)`. A number nobody can justify.
- **`not_import(..., through="imports")`.** One word with two relations ([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) decided the like for heritage), and `not_import` counts an import made inside a function, where this must not.
- **A test in a new interpreter**, which the guide shows: it sees what an installed package loads and an import by a computed name, which no static condition does. It needs a module that can be imported, and does not name the way.
- **The build:** `server-only` in a Next.js project.
- **Widening, once more:** a rule over every module that stands between is as strong as one that follows, and the guides say so.
- **The other tools have it:** import-linter follows indirect imports in its `forbidden` contract unless told otherwise, dependency-cruiser has `reachable`, and ArchUnit has `transitivelyDependOnClassesThat`. That is the case for building it without an adopter's rule.

## Acceptance criteria

- **A way of two steps is found.** The project above goes red, and the finding names both steps. Break class: the
  condition reads the selected module's own imports only (today's `not_import`), and passes.
- **An import on the way that cannot be placed is a cause, never a pass**
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)): where a module on any way from the
  selected one has an import that is "not known", the rule says so and does not pass. Break class: the walk stops at
  what it cannot place and reports nothing.
- **An import made inside a function is passed over**, on the way and in the selected module. Break class: it is counted, as `not_import` counts it, and 10 of the 28 checks above go red.
- **A way through a cycle ends.** Break class: a walk that does not mark what it has seen.
- **Non-vacuity:** `examined` counts the modules selected, not those walked; a rule that selects none says so as
  `not_import` does. A target that names nothing fails the rule as it does for `not_import`.
- **A bound** on the walk, if it has one, is [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)'s: running out is a finding.

## Open questions

- **An import that does not resolve, in eess-ts**: a cause, or named and passed over ([bug 0975](../bugs/0975-an-import-without-a-file-extension-that-tsc-refuses-is-not-followed.md)). It decides whether the condition can be trusted there.
- **The other packages of a workspace**, in eess-ts: a package's `index.ts` that hands everything on loads all of it, and a bundler may take most of it away again. Followed there, one real rule finds 189 modules by one such line.
- The cost on a large project, measured before it is promised ([plan 1062](../plans/1062-eess-py-after-its-first-release.md), group A, measures what the graph costs today).

Answered 2026-12-31 by the spike: it is the family's, for both adopters asked the like; the word is `not_load`; an import made inside a function does not count, where this record suggested that it should; a way through a package's `__init__.py` is a way, for Python runs that file first, and the 28 checks agree with that reading.

## Size

By reading the code, 4 to 5 tasks of about a day. eess-py 2: the condition on the graph that the cycles make, which finds the shortest way already; then the causes, the recorded cases and the page. eess-ts 2 to 3: a walk over files, for its cycles are between slices, the workspace's other packages, and the page.

## When to take it up

At the first adopter's rule about what one or a few modules load that neither a test nor the build can hold, or at the owner's word. Then before [proposal 046](./046-py-a-call-inside-the-functions-a-rule-selects.md).

## Scope

One condition on `modules`. Not: calls reached through other functions (a call graph), a transitive `only_import`, or
anything of what an installed package imports.
