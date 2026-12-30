# Plan 1069: eess-py: a call's arguments are facts an author can read

## Status

- **State:** Done — built 2026-12-30 in two pull requests, one for each phase. Before that: Ready — the design is the ruling's on
  [proposal 035](../../proposals/035-py-whether-a-records-node-is-promised.md) (its ask a) with the product
  review's change 2 as its shape; surveyed on 2026-12-28 and read against the tree again on 2026-12-30, when
  the one open question, how the facts hold an argument's text, was measured and settled (Phase 1), and
  the plan was frozen.
- **Implements:** [proposal 035](../../proposals/035-py-whether-a-records-node-is-promised.md)
- **Priority:** Medium — an author cannot write a rule about what a call is given, and is told so by
  name; no verdict of a rule that is judged today moves.
- **Effort:** Medium — two pull requests of about a day each: the fact with its oracle, then the record
  and the question. The first changes the engine's facts and re-records them on four Pythons.
- **Created:** 2026-12-28
- **Context:** task 104a of [plan 1062](../1062-eess-py-after-its-first-release.md), split from its task 104
  by the owner's ruling of 2026-12-28. `node` (task 104b) is Held and is no part of this.

## Problem

A rule of eess-py's can say which function a call is of (`.that().call("subprocess.run")`), and
nothing of what the call is given. [Spike 0875](../../spikes/0875-what-a-hand-written-python-predicate-receives.md)'s
second rule, "`subprocess.run` says `check=`", cannot be written: no fact holds a call's arguments, and
`satisfy()` reads on `functions` alone (`native/crates/eess-py-native/steps.json`). A trial of the released package on a second Python adopter, with 13 rules from the project's own
documents, stopped at the same place: two sentences of those documents were about an argument of a call,
of the kind "the store is read as the role `"clerk"`" for a call written `store.fetch("clerk", …)`, and
neither could be written (the dated evidence for task 104 in
[plan 1062](../1062-eess-py-after-its-first-release.md), group C; the proposal's Evidence 8). That is the
demand this plan has: the spike's rule and those two sentences. Nothing else the trial and the adoption
recorded is about a call's arguments.

**More of the same demand, 2026-12-28.** The trial of the released package on the first Python adopter (29 rules from its
decision records) met it twice more: a sentence about what a call is given, and one about what a decorator is called with,
which is an argument of a decorator that is called. Neither could be written. The first is this plan's;
the second is this plan's fact read from a function's side, which needs the function to hold its decorators
([proposal 042](../../proposals/042-py-five-things-a-rule-cannot-yet-say.md),
its ask B).

## What exists (surveyed 2026-12-28, read again 2026-12-30)

- **The sibling's words.** eess-ts has four conditions on `calls()` about arguments
  (`native/api/eess-ts.json`, `CallRuleBuilder`): `haveArgumentContaining(matcher)` and
  `notHaveArgumentContaining(matcher)` take an `ExpressionMatcher` and search every argument's subtree;
  `haveArgumentWithProperty(...names)` and `notHaveArgumentWithProperty(...names)` read an argument that
  is an object literal. `identifyByArgument` is no condition: it is the index of the argument a finding
  names a call by. All four read TypeScript's shapes: a matcher over a tree, and an object literal.
- **eess-py's own record.** `Function.params` is a tuple of `Parameter`: `name`, `kind` (the names of
  `inspect.Parameter.kind`, in small letters and with hyphens), `annotation` as written, `has_default`
  (`native/api/eess-py.json`, `elements`; `packages/py/src/eess_py/_elements.py`, generated). The engine
  states the same fields once (`ELEMENTS`, `native/crates/eess-py-native/src/elements.rs`), and
  `check:api` holds the two equal.
- **The fact of a call today** (`facts::Call`, `native/crates/eess-py-native/src/facts.rs`): `line`,
  `col`, `callee` as written, its `parts`, one `text` where its only argument is a text given by its
  place, whether it is a `decorator` that is a name alone, and how its name resolved. The oracle writes
  the same (`native/conformance/record/py/facts.py`, where a call and a decorator that is a name alone
  are appended to `calls`), over 64 inputs on four Pythons (`native/conformance/cases/py-facts`).
- **How an author's function is asked** (`native/crates/eess-py-native/src/author.rs`): the call `test`,
  2,048 elements at a time, each asked once for a rule, the engine's filters first. It is written for
  functions: `About` holds a `Def`, `Answers` keeps what was said by the `Def`'s place in memory, and
  `Element::about` answers for `What::Function` alone (`native/crates/eess-py-native/src/judge.rs`). The host reads
  each element it is sent as a `Function` (`Project.element`, `packages/py/src/eess_py/_runtime.py`).
- **A file's text beside its facts** (read 2026-12-30): a project's file keeps the bytes that its facts were read
  from, for a finding's code frame (`PyFile`, `native/crates/eess-py-native/src/project.rs`), so a place in the
  text can be cut from it for as long as the read is held, and the two are never of different reads
  ([plan 0795](./0795-eess-py-reads-each-file-once-through-the-kernels-door.md)).

## Decisions

- **One field, shaped as `params` is.** `Call.arguments` is a tuple of `Argument`, in the order written:

  ```python
  @dataclass(frozen=True, slots=True, kw_only=True)
  class Argument:
      name: str | None  # the keyword it is given by; None by place, and for `*` and `**`
      kind: Literal["positional", "keyword", "var-positional", "var-keyword"]
      value: str  # the expression, as written
  ```

  `kind`'s last two words are `Parameter.kind`'s, for the same thing on the other side of a call. So
  `f(a, *rest, key=1, **more)` is `positional` `a`, `var-positional` `rest`, `keyword` `key` with the
  value `1`, `var-keyword` `more`.

- **A keyword's name is the name Python reads**, as a parameter's is: `ﬁn=1` gives the name `fin` (CPython's
  `keyword.arg`, recorded). A value is never respelt.
- **As written, never evaluated** ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
  clause 7). `value` is the text of the expression: `True`, `ROLE`, `get_role()`, `"a" "b"`. A value that
  is a name says the name and not what it holds; a rule that needs what it holds raises
  `CannotJudge`, as the README says of an annotation. A `**more` is one argument whose names are not
  written: the spike's rule says so itself (`raise CannotJudge("its keywords come from **")`).
- **A decorator that is a name alone has no arguments.** It is a call to the engine (`@functools.cache`),
  and writes none. A decorator that is called (`@app.route("/")`) has those it writes.
- **`Call` holds where it is and what it is given, and not what it is of.** `arguments`, `file`, `path`,
  `line`. No `callee`: the spike's review took it off the record (its B3), for comparing it with a text
  is how an author misses the same function under another name. The engine's filter says which call.
- **A cause is at the element the engine asked about.** A host's "cannot judge" names its element by a
  text (`{file, line, element, message}`), and a function's is its `qualname`. A call has no such field
  on its record. The engine knows which call it asked about, so it writes the cause's place and name
  itself, as a finding of that call has them (`named`, `judge.rs`), and reads the host's `message` alone.
- **The same in every host.** The fields are the engine's, sent over the seam and described once; nothing
  here is one host's ([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  clause 6 stays as it is).
- **No builder condition on arguments in this plan.** The sibling's four read a matcher over a tree and
  an object literal, which are TypeScript's; a Python twin would be a new word (`have_keyword`, say), not
  the sibling's. With `satisfy()` on `calls` an author writes the question in four lines. A word of the
  builder's comes when rules repeat one, by a proposal of its own.

## Phase 1 — the fact, and its oracle

The engine records each call's arguments where it records the call, and the oracle records the same. The facts
hold where an argument's value is written and not its text, which is cut from the file's text where it is asked for:

```rust
// native/crates/eess-py-native/src/facts.rs, on `Call`
/// What it is given, by where that is written: none for a decorator that is a name alone.
#[serde(skip)]
pub given: Box<[ArgumentAt]>,

// native/crates/eess-py-native/src/arguments.rs, a module of its own
impl Call {
    /// What it is given, in the order written, cut from `source`, the text these facts are of; `None` of another text.
    pub fn arguments<'f>(&'f self, source: &'f str) -> Option<Vec<Argument<'f>>>;
}
impl Facts {
    /// These facts as the oracle records them: each call with its arguments.
    pub fn recorded(&self, source: &str) -> serde_json::Result<Value>;
}
```

**Why, as measured on 2026-12-30** (one `functions` rule on a fresh handle, CPython 3.12's environment, the quick
profile; the process's peak, `VmHWM`, the same to 1 MB over two runs of the first and the last on the larger project):

| the peak of the read                              | before   | the arguments as texts | the arguments by their places |
| ------------------------------------------------- | -------- | ---------------------- | ----------------------------- |
| the largest project of the corpus (533,967 calls) | 1,809 MB | 1,924 MB (+6.4%)       | 1,842 MB (+1.8%)              |
| Django (190,533 calls)                            | 777 MB   | 812 MB (+4.6%)         | 788 MB (+1.5%)                |

Texts cost more than "a few per cent" of the larger read, so the facts hold places. This plan said so before it was
measured: "If the texts cost more than a few per cent, the fact holds each argument's place and the text is cut
where it is sent."

```python
# native/conformance/record/py/facts.py, where a call is appended to `calls`
"arguments": [
    *({"name": None, "kind": "var-positional" if isinstance(a, ast.Starred) else "positional",
       "value": segment(a.value if isinstance(a, ast.Starred) else a)} for a in node.args),
    *({"name": k.arg, "kind": "keyword" if k.arg else "var-keyword", "value": segment(k.value)} for k in node.keywords),
],
```

The order is the source's, which `args` then `keywords` is not where a `*` follows a keyword
(`f(key=1, *rest)`): the oracle orders by position, and a case holds it.

- The 64 inputs of `py-facts` are recorded again by the oracle on four Pythons, and gain inputs for:
  each kind; a `*` after a keyword; a value over several lines; a call in a value; a generator given
  alone, whose node CPython places at the call's own brackets (its text is then the call's brackets and what
  is in them, on all four Pythons); a decorator that is a name alone, and one that is called; a lambda; a
  text beside a text.

**Files:** `native/crates/eess-py-native/src/arguments.rs` (new), `facts.rs`; `native/conformance/record/py/facts.py`,
`native/conformance/SCHEMA.md`; `native/conformance/cases/py-facts/facts/` (recorded again, and new inputs);
`native/crates/eess-py-native/tests/facts_cases.rs` and `examples/wide.rs`, which compare the engine's facts with the
oracle's; `native/crates/eess-py-native/tests/sabotage.py` (a row for each branch that decides).

## Phase 2 — the record, and the question

```rust
// native/crates/eess-py-native/src/elements.rs, in ELEMENTS
ElementDef {
    name: "Call",
    subject: Some("calls"),
    fields: &[
        FieldDef("arguments", Gives::Records("Argument")),
        FieldDef("file", Gives::Text),
        FieldDef("path", Gives::Text),
        FieldDef("line", Gives::Number),
    ],
},
```

- `Argument` beside it; the same two in `native/api/eess-py.json` (`elements`), and `satisfy` on
  `CallsFilters` and `CallsConditions` there; `_elements.py` and `_builder.py` generated again
  (`npm run generate:api`), `steps.json` written again by the engine.
- `author.rs`: `About` is of a function or a call, the answers are kept by which of the subject's elements it is
  (`Element::nth`, which every run of a rule numbers alike), so that a subject needs no kind of key of its own, and
  a cause is written by the engine at the element asked about (Decisions). A file's text is read out of its
  bytes once for the elements of one call that are of it, never once for each.
  `Element::about` answers for `What::Call`. `plan.rs`: `satisfy` reads on `calls`.
- `packages/py/src/eess_py/_runtime.py`: the record an element is read as is the rule's subject's
  (`Dialect.reader`, which is handed the plan), where it is `Function` for every rule today.
- The page and the README: the two sentences that adopters could not write, in neutral words, each run by
  `native/ci/docs_python.py`: "`subprocess.run` says `check=`", the spike's rule, whole, and "the store is read as
  the role `clerk`", of a call written `store.fetch("clerk", …)`.

```python
def says_check(call: Call) -> bool:
    if any(argument.kind == "var-keyword" for argument in call.arguments):
        raise CannotJudge("its keywords come from `**`")
    return any(argument.name == "check" for argument in call.arguments)


calls(p).that().call("subprocess.run").should().satisfy(
    define_condition("say `check=`", each(says_check, "does not say `check=`")))
```

**Files:** `native/crates/eess-py-native/src/elements.rs`, `author.rs`, `judge.rs`, `plan.rs`,
`steps.json`; `native/api/eess-py.json`; `packages/py/src/eess_py/_elements.py`, `_builder.py`
(generated), `_runtime.py`, `__init__.py`; `packages/py/tests/test_by_hand.py` or a file beside it;
`docs/python.md`, `packages/py/README.md`; changesets for `@nielspeter/eess-binding` and `eess-py`,
each a minor. (Phase 1 shows an adopter nothing: its changeset is a `none`.)

## Test inventory

| phase | test                                                                                                                                                                                                                                                                                                                     |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1     | `py-facts`, recorded by the oracle on 3.12 to 3.15: each call's arguments, the engine's equal to CPython's on every input, the new ones among them; the wide comparison of facts over the corpora, with no difference; a sabotage row for each kind, for the order, and for the decorator that is a name alone, each red |
| 1     | the peak of the largest project's read, before and after, written into this plan                                                                                                                                                                                                                                         |
| 2     | red first, through `check()` and `eess check`: the spike's rule over its small project finds 5 of 5 bad calls and the `**` cause, where today `satisfy()` on `calls` is refused by name; a predicate on `calls` keeps what it answers `True` for; a function asked once of a call, the engine's `call()` filter first    |
| 2     | a decorator that is a name alone is handed with no arguments; a cause names its call as a finding of it does, whatever the host said of its place; an answer that is none refuses the rule, as of a function                                                                                                             |
| 2     | `check:api`: `Call` and `Argument` in the description and in what the engine says it sends, equal both ways; mypy `--strict` on a right chain and a wrong one (a predicate over calls given to `functions()`); the page's example, by `native/ci/docs_python.py`                                                         |

## Out of scope

- **`node`**, the texts of a batch and the agreement of positions: task 104b of
  [plan 1062](../1062-eess-py-after-its-first-release.md), Held by the ruling.
- **Conditions of the builder's on arguments** (Decisions): a proposal of its own, when rules repeat one.
- **What a value means**: a name followed, a constant folded, a default read from the function called.
  The source as written is what is judged.
- **A rule about what a module does not reach through others**, which the trial also asked for: neither
  a fact of a call nor a node gives it. It is [proposal 037](../../proposals/037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md).
- **The records of the other five subjects** (task 106), which follow this plan's second phase, and
  **conditions over a whole selection** (task 109).
- **A class's bases and keywords**, which are no call's arguments and are a fact of the class already.

## Progress

- [x] Phase 1 — the fact, and its oracle (2026-12-30). Red first: with the oracle's answers recorded and the engine as it was,
      `tests/facts_cases.rs` failed on every input that holds a call. Sixty-five inputs on four Pythons now, 2,046 calls in
      them. The wide comparison over six projects, 10,405 files on 3.12, 3.13, 3.14 and 3.15, 496,724 to 497,695 arguments on each: every
      argument the same. One file of Django's differs by another fact, `as_import`, which is older than this plan and is
      [bug 1210](../../bugs/1210-eess-py-does-not-see-an-import-of-a-name-with-a-combining-mark.md). Ten sabotage rows, each red: the
      kinds, a keyword's name, the order, the generator's two, the star's, the lone decorator's, and a text that the facts are
      not of, which has no answer and never an empty value (`Call::arguments`).
- [x] Phase 2 — the record, and the question (2026-12-30). Red first: on the released eess-py 1.1.2 the spike's rule stops
      with "'CallsConditions' object has no attribute 'satisfy'", and the engine's test was refused by "satisfy() reads on
      functions(), not on calls()". Now the rule finds the 5 bad calls of 5 and the one behind a `**`, through `check()` and
      `eess check` (`packages/py/tests/test_calls_by_hand.py`, `native/crates/eess-py-native/tests/author.rs`). The two sentences
      stand in `docs/python.md` and in eess-py's README, each run.
      **As designed**, with three things settled on the way: a cause is placed by the engine for functions too, by the one
      helper (`at_it`, `judge.rs`); the host picks the record by the rule's subject (`Project.reader`); and the element's own name in
      a host's refusal is "a call" with its file and line, for the record has none to give. The page's rule asks for `check=`
      before it says that a `**` hides it, so `run(cmd, **options, check=True)` holds.
      Twelve sabotage rows of the asking, each red, six of them new. The plan's schema (`native/conformance/eess-plan-1.schema.json`)
      holds a call's record beside a function's, and the seam's test asks of both.
