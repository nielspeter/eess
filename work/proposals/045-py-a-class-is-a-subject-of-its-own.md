# Proposal 045 — py: a class is a subject of its own

**State:** Draft — filed 2026-12-30; reviewed the same day, Ship with changes (see "Review — 2026-12-30"): [plan 1235](../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md) builds it. Taken out of [proposal 042](./042-py-five-things-a-rule-cannot-yet-say.md), whose ask C it was. Surveyed in eess-py's builders and engine, eess-ts's description and the records; no design spiked.
**Priority:** Medium — a missing capability and no false green. It is the largest thing eess-ts can say of a project that eess-py cannot.
**Origin:** inbound · the first Python adopter's trial of eess-py 1.0.0, 2026-12-28 (ask C of [proposal 042](./042-py-five-things-a-rule-cannot-yet-say.md)); taken up again by the comparison of eess-ts and eess-py, 2026-12-30.
**Affects:** `eess-py` (a new subject, `classes`, with its filters, conditions and record) and its engine. Nothing in the kernel.

## Problem

A project's decisions speak of classes: "a repository extends the base of the repositories and lives under `app/db`", "one kind of object is made in
one place" (the adopter's sentence, where a subclass of a library's class is another way to make one), "an exception of ours derives from
`AppError`". eess-py has no subject for a class, so none of them can be written, by a word or by a function of the author's.

## Evidence

**The survey, 2026-12-30.**

- eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13) has seven subjects: `calls`, `comments`, `except_handlers`, `functions`, `modules`, `references`, `variables`. What touches a
  class is `functions(…).are_methods()`, `in_class` on the author's `Function`, and `variables(…).are_class_fields()`. None says which class.
- In `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm, TypeScript 5.9, Node 24), `classes(p).that().extend('BaseRepository').should().haveNameMatching(/Repository$/)` runs; its builder has 30 words
  for a filter or a condition, `extend`, `implement`, `haveDecorator`, `areAbstract`, `haveMethodNamed`, `contain` and `notContain` among them (`native/api/eess-ts.json`).
- **The engine reads classes already.** Each `class` is a fact with its bases as written, each base's name where its reference is, its decorators, the
  names those resolve to, and whether it stands in another class (`native/crates/eess-py-native/src/facts.rs:104`). For `not_call` of a method the engine
  follows a class to its bases and says what the source does not tell
  ([bug 0898](../bugs/fixed/0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md), `native/crates/eess-py-native/src/classes.rs`).
- **It was asked for before the dialect was built.** Ask E of [proposal 016](./promoted/016-eess-py-a-python-dialect.md) names "`classes()` (bases at any depth, …)". On promotion E was reshaped to
  the nine rules of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), and none of the nine is about a class. So it was neither built nor refused.
- eess-mermaid reads a class diagram, and a diagram cannot be held against Python's classes without this subject: ask D of [proposal 016](./promoted/016-eess-py-a-python-dialect.md) says so ("a Mermaid binding needs `classes()`"), and was rejected when nobody had picked that binding.

**A base that is not known is where eess-ts is silent.** [ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) has `extend` follow the chain at any depth, and
[bug 0373](../bugs/0373-an-unresolved-base-ends-the-heritage-walk-silently.md) is the walk that ends at a base it cannot resolve and says nothing. A new
subject has [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) from the first day: what cannot be judged is said.

## Proposed API

A shape to argue with, not a design:

```python
classes(p).that().extend("app.db.base.Repository").should().reside_in("app/db/**")
classes(p).that().reside_in("app/errors/**").should().extend("app.errors.AppError")
classes(p).that().extend("sqlalchemy.orm.DeclarativeBase").and_().have_decorator("app.audit.audited").should().satisfy(names_its_table)
```

- `extend("a.b.C")` takes a dotted name, as `not_call` and `have_decorator` take theirs, and follows it through imports, aliases and the project's own
  modules. It is a relation at any depth, as [ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) has it, as a filter and as a condition.
- `reside_in`, `do_not_reside_in`, `have_decorator`, `not_exist`, `satisfy`, as on the other subjects.
- The record `Class` for the author's function: its name, its qualname, its bases and its decorators, each by the name it resolves to or "not
  known", the class or the function it stands in, its file, path and line.

## Alternatives considered

- **`satisfy()` on `modules`, and Python's `ast` by hand.** An author can find `class X(Base)` in a file's text. It loses what the engine knows: which
  `Base` the name is, and what stands above it.
- **A filter on functions, `are_methods_of("app.db.base.Repository")`.** It answers "a method of a repository calls no …" and not one of the sentences above.
- **Every word of eess-ts's `classes()`.** Members, fields and accepted types are most of its words and no rule of a Python project has asked for one.

## Acceptance criteria

- **A base at any depth is found:** `A(Base)`, `B(A)`, and `B` in another module through `from x import A as Parent`. Break class: the clause is
  compared as written.
- **A base that cannot be followed is a cause, never a pass and never a silent "no"**: a name from a package that is not installed, a call (`make_base()`), a
  star import of a module nobody finds. Break class: the walk ends and answers that the class is not one.
- **A base with a subscript is its base:** `Repository[Order]` is of `Repository`. The facts give it no name today (`base_names` is `None` for `Generic[T]`).
- **A name that names no class fails the rule**, as a name that names nothing does in `not_call` ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)).
- **The count:** a rule says how many classes it examined and of how many; none selected is a finding.
- Recorded by the oracle (`issubclass` over the imported modules) on each Python eess-py claims, with a sabotage row for each branch that decides.

## Open questions

- How far a base is followed into an installed package: by its name alone, or through the package's source, where it is Python.
- Which words come first. Three sentences are at hand (`extend`, `reside_in`, `have_decorator`); the rest wait for a rule that asks.
- Whether the words are eess-ts's (`extend`), for the family's sake ([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md): one word means one thing), where Python says "subclass".
- A class made by a call (`type("X", (Base,), {})`, `NamedTuple("X", …)`) and one bound twice under an `if`: a limit to state, or a cause.
- `Protocol`, `ABC` and a class registered with `ABCMeta.register`: a relation the source does not write as a base.

## Scope

One subject. Not: what a class's object is where it is used (a type), the members of a class, the binding of a diagram to Python's classes, or a call inside a
class's methods ([proposal 046](./046-py-a-call-inside-the-functions-a-rule-selects.md)).

## Review — 2026-12-30

**Ruling: Ship with changes**

By the session that leads the eess-py work, on three reviews (architecture, product, enforcement) that agree; the owner has not ruled on it and may overrule it. The design as changed is
[plan 1235](../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md), a Draft. The submission above stands as it was filed; where a review falsified it, that is said here.

**What was there already.** `classes()` is new to eess-py and is eess-py's own: three dialects walk a heritage, they share a meaning
([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md)) and no code, and nothing goes into the kernel. The survey missed that the engine climbs bases for `variables` too
(`native/crates/eess-py-native/src/variables.rs:95`); a third walk is not to be written.

**What the submission has wrong.**

- "None of them can be written": `references(p)…should().not_read("httpx.Client")` finds a subclass's clause today. It also finds a type hint, misses a grandchild whose parent stands in an allowed file, and cannot require a base.
- `issubclass` as the oracle. It says yes of the class itself, of a registered and of a structural class. The relation is the bases as written.
- Its second example reports `AppError` itself, which does not extend itself. Its third cannot be written: the record it proposes holds no members.
- "`reside_in`, as on the other subjects": as a condition no subject of eess-py has it.
- "A name that names no class fails the rule" would refuse `Base = declarative_base()`, the base of the models in 22 of 181 applications.
- It guards against a pass that is wrong and not against a rule nobody can use. "A package that is not installed is a cause", as written, leaves 58 % of the classes of 308 projects unjudged.
- [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) is Proposed and binds nothing. The criterion stands on [ADR-009](../../adr/009-agent-first-failure-surfaces.md) and on what `not_call` does.

**The open questions, as ruled.** How far into a package: not at all where the rule names a class of the project's own, through the source where it names one of a library or of the standard library. The words: `extend` both ways, the folder
filters, `have_name_matching`, `not_exist`; the record and `satisfy()` wait for a rule that asks. `extend` is the word, with "subclass" in its texts. A class made by a call is no subject, and as a base it is a name like any other; one
bound twice is known where both bindings agree. A `Protocol` or an `ABC` counts where it is written as a base.

**Where the reviews differed.** The architect would refuse a builtin's name (`extend("Exception")`) in the first version; it is in, as a task of its own, since 192 of 310 projects subclass `Exception` and the commonest rule asks for it.
The architect would leave `have_name_matching` out; it is in, since only a name selects the class that forgot its base. Product would have `reside_in` as a condition; it waits, since a filter and `not_exist()` say the same.
