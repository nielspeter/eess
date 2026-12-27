# [Spike 0875](./0875-what-a-hand-written-python-predicate-receives.md): what a hand-written Python predicate receives

Run 2026-12-22, time-boxed to two hours, on `eess-py-predicates`, cut from `eess-py` at 2cad1371. It ran over: about six
hours of wall clock, with the builds and the waits of a machine that others were using. It is task 52 of
[plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md). The question: a rule of eess-py may hold a
function that its author wrote in Python ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
clause 6). What does that function receive: Python's own `ast` nodes, plain records of the engine's facts, or a mix?
Tasks 58 and 59 build the answer. Nothing that ships was built; the prototype is the last commit of the branch
`eess-py-predicates`, "prototype of hand-written predicates, not to be merged".

**Recommended: the mix. A function receives a frozen record of its element, holding what the file says as it is
written, and the record's `.node` is Python's own `ast` node, parsed from the text the engine read when the function
first asks for it. What a name means is never on the view: the rule asks the engine for that, with a filter
(`that().call("subprocess.run")`).** Each alone was measured and fails: `ast` alone missed four of five bad calls in the
small project and two of eighteen in Django, and costs 11 and 19 times the CPU on the two rules; records alone cannot write the second rule at all.

**Reviewed the same day.** The mix stands. Five points of the design changed, three of them for false greens the review
measured on the prototype: see [what the review found](#what-the-review-found-and-what-was-decided), which is what is built
where it differs from what comes before it.

## What the family already does

1. **A function is called back, never translated**, and the answers stand where it stands in the chain
   ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6). The kernel's
   `recorded_rule.rs` sends `{"call": "test", "fn", "elements"}` for a predicate and `{"call": "evaluate"}` for a
   condition, and the host answers `values`, `violations`, or `threw`. A function with no host to call is refused.
2. **The names and shapes the author writes** are `definePredicate(description, test)` and `defineCondition(description,
evaluate)` (`packages/core/src/define.ts`), given to `satisfy()`.
3. **eess-ts's view is in its adopters' own shape** (ts-morph's), and a file is sent to the host when it is wanted
   (`{"wants": […]}`, `native/crates/eess-ts-native/src/host_view.rs`).
4. **A refusal of the view that the function catches is still counted**, and the function's answer is not taken
   (`packages/ts/src/native-collect.ts`; the one door left open is
   [bug 0757](../bugs/0757-a-refusal-caught-inside-identify-is-no-finding.md)).
5. **eess-md throws `UNKNOWN`** when a predicate reads a field that an unread element has no value for
   (`packages/md/src/builders/unread.ts`), and the element is undecided
   ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
6. **The kernel compiles `and`, `or` and `not`** for every host
   ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 17), and Python has
   the back end already: `eess_binding.Predicates`.
7. **What Python could call back before this spike: nothing.** `eess_binding.Engine` has `judge` and no `judge_with`
   (task 84 plans it), and eess-py's `_runtime.py` records no function.

## Method

Two rules, each written as a Python author would want to write it, in up to three forms (records, nodes, the mix):

- **FLAGS**, over functions: a public function takes no `bool` by place.
- **CHECKED**, over calls: `subprocess.run` says `check=`.

The prototype judges both through the public door (`rule.check()`, `eess check`). They were run on a small project made
for the spike, whose `subprocess.run` is reached five ways (`subprocess.run`, `import subprocess as sp`, `from
subprocess import run`, `… import run as start`, and a name another module of the project re-exports), and on Django: 2,923
files, 19.3 MB, 32,592 functions and 190,533 calls as the engine reads them. attrs, pydantic and fastapi were used for
the agreement of positions.

The machine (linux-x64, 12 cores) was shared, and its load moved between 11 and 50. **CPU time is the measure, the load
stands beside each number, and what decides is the ratio of two designs measured in turn**: the same work takes up to 1.4
times the CPU at the top of that range, while the ratios move by about a tenth. CPython 3.14.8 unless another is named; the
library is the quick profile, not fat LTO; mypy 2.5.0.

## Measured

### What the author writes, and what mypy says

The recommended form of CHECKED:

```python
def says_check(call: Call) -> bool:
    if not isinstance(call.node, ast.Call):
        return False
    keywords = [keyword.arg for keyword in call.node.keywords]
    if "check" not in keywords and None in keywords:
        raise CannotJudge("its keywords come from `**`")
    return "check" in keywords


CHECKED = (
    calls(p).that().call("subprocess.run")
    .should().satisfy(define_condition("say `check=`", each(says_check, "does not say `check=`")))
    .rule(id="process/says-check")
)
```

- **Nodes alone:** the same, but the author also writes the filter, `func.attr == "run" and func.value.id ==
"subprocess"`, and with it the import following that the engine already does.
- **Records alone:** FLAGS is as short as it can be (`param.annotation == "bool"`, `param.kind`). CHECKED cannot be
  written: no fact holds a call's keywords.

`mypy --strict` passes all three rule files and `eess_py`. Of a file of nine wrong uses it refuses every one: a function
that can end without a return (`-> bool`, and `-> str | None`), an attribute the record lacks, `.keywords` read where the
node may be a decorator's name, a predicate over calls given to `functions()`, a predicate given as a condition and the
other way round, a function that answers `str | None`, and a typo inside a lambda. The element type of a correct lambda
is inferred.

### What the two rules find

| rule    | form    | small project                        | Django: findings | CPU at load 27 to 35 | ratio      |
| ------- | ------- | ------------------------------------ | ---------------- | -------------------- | ---------- |
| FLAGS   | records | the 1 there is                       | 1 of 29,403      | 1.03 s, 1.00 s       |            |
| FLAGS   | nodes   | the 1 there is                       | the same 1       | 11.28 s, 11.20 s     | 11.0, 11.2 |
| CHECKED | mix     | 5 of 5 bad calls, and the `**` cause | 18 of 21         | 0.85 s, 0.86 s       |            |
| CHECKED | nodes   | **1 of 5**, and the `**` cause       | **16** of 19     | 16.27 s, 15.95 s     | 19.1, 18.5 |

Two rounds in turn, each the better of two. At a load of 13 to 15 the same four took 0.83, 8.93, 0.79 and 13.76 s: 10.8 and
17.4 times (there the nodes were asked once and the mix twice).

What nodes alone missed is a false green, not a slow rule. In Django one of the two is a plain `from subprocess import
run`.

### What it costs

**The crossings**, one predicate that answers `True` over the functions or the calls of Django, the project already read, in
turn in three rounds:

| what is asked                                 | calls  | CPU at load 21 to 28 | at 15 to 17 | at 11 to 12 | peak memory |
| --------------------------------------------- | ------ | -------------------- | ----------- | ----------- | ----------- |
| an engine rule alone                          | 0      | 0.15 s               | 0.15 s      | 0.12 s      | 511 MB      |
| 32,592 functions, one at a time               | 32,592 | 2.84 s               | 2.37 s      | 2.06 s      | 511 MB      |
| 32,592 functions, 64 a call                   | 510    | 1.11 s               | 1.08 s      | 0.85 s      | 511 MB      |
| 32,592 functions, 2,048 a call                | 16     | 1.05 s               | 1.05 s      | 0.87 s      | 522 MB      |
| the same, reading each `.node`                | 32     | 10.53 s              | 10.22 s     | 8.56 s      | 545 MB      |
| 190,533 calls, 2,048 a call, `not_call` after | 94     | 2.55 s               | 2.51 s      | 2.05 s      | 1,092 MB    |

One element at a time costs 2.3 to 2.7 times the batch, about 35 to 55 µs of CPU for each crossing. From 64 elements up the
time is the same. Taken once, at a load between 16 and 45: all 32,592 functions in one call peak at 805 MB; all 190,533
calls handed to a condition peak at 586 MB in parts and at 1,086 MB in one call; and reading each call's `.node` made that
condition eight times as dear. Of a crossing, the author's functions are 2 to 12 ms for them all; making the frozen records
is 2.3 µs (a call) to 8.2 µs (a function with its parameters) each.

**Python's `ast` over Django's text**, with no engine: parsing the 19.3 MB took 5.03, 4.92 and 4.15 s of CPU on 3.14.8, at
loads of 20, 15 and 11. That is about half of what the nodes cost above. Once each, at a load between 16 and 45: 4.89 s on 3.12.15
and 4.81 s on 3.15.0; and to walk the 2.4 million nodes as well, which finding one asks, about twice that on 3.12.15 and
3.14.8 (3.15.0 gave less for both than for the parse alone, so that number is not used). Keeping every tree takes the peak
from 42 MB to between 677 and 709 MB, so the prototype holds one file's at a time.

### What the view can say that is not so

- **Positions.** Each element of the engine was compared with the node Python has there: the name, the parameters,
  `async`, the return annotation, the first line.

  | project  | functions | calls   | without a node | differ |
  | -------- | --------- | ------- | -------------- | ------ |
  | attrs    | 1,107     | 4,771   | 0              | 0      |
  | fastapi  | 6,412     | 24,782  | 0              | 0      |
  | pydantic | 9,065     | 50,635  | 0              | 0      |
  | Django   | 32,592    | 190,533 | 0              | 0      |

  That is after the engine sent a call's **end**. The first try derived it from the callee's text, and eight calls of
  Django with a callee in parentheses (`(c_double * 6)()`) had no node. Each was an unsuppressable cause, not a pass,
  but the lesson stands: a position is a fact the engine sends and the oracle records, never one the host works out.

- **A decorator that is a name alone** (`@functools.cache`) is a call to the engine, and Python calls it, but `ast` has no
  `Call` for it: 2,146 in Django. `.node` is typed `ast.Call | ast.Name | ast.Attribute`, so mypy makes the author say
  what of it.
- **A line.** A decorated function's finding is on its first decorator's line, and `node.lineno` is the `def`'s: 5,709 of
  Django's functions. A finding made from the element takes the element's line unless the author names a node.
- **A name or a type.** The record says `annotation: "bool"` as written; a quoted `"bool"` or an alias is not it, to
  either view. The record's documentation says so, and nothing on it claims what a name is.
- **Python's versions.** `ast` has 132 node classes in 3.12 and 133 in 3.14 and 3.15; `ast.Str` is gone in 3.14,
  `TemplateStr` new, and `ImportFrom.is_lazy` new in 3.15. A rule that reads nodes meets its own interpreter's `ast`,
  as every Python tool does.

### What happens when the function fails

Each through `check()` on the small project:

| the function                                                     | what the prototype did                                                                                                             | what is built (tasks 58, 84, 109)                   |
| ---------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| raises `KeyError`, or fails an `assert`                          | raised as it was, with a note naming the element                                                                                   | one `ArchConfigError` from it                       |
| calls `sys.exit(0)`, or pytest's `skip()`                        | refused by name (`ArchConfigError`); **unguarded, `eess check` exited 0**                                                          | the same `ArchConfigError`                          |
| raises `unittest.SkipTest`, an `Exception` (review)              | raised as it was, and pytest said **skipped: a false green**                                                                       | the same `ArchConfigError`                          |
| answers `None`, a text, `1` or a coroutine                       | refused: "neither True nor False"                                                                                                  | as it was                                           |
| raises `CannotJudge(why)`                                        | a cause on that element that nothing suppresses; the rule is red                                                                   | as it was                                           |
| raises it in a helper with `except Exception` around it (review) | swallowed: no finding and no cause, **a false green**                                                                              | `CannotJudge` is a `BaseException`                  |
| catches the `CannotJudge` of a missing node and goes on          | a predicate, and `each`: the answer is not taken; a cause. A condition's own loop (review): the element dropped, **a false green** | a cause; such a condition is refused until task 109 |
| is a condition whose iterator meets a `StopIteration` (review)   | ended at the first element, no finding and no cause: **a false green**                                                             | refused until task 109                              |
| is a condition that gives no findings (`None`)                   | refused; an empty list is a pass                                                                                                   | refused until task 109                              |
| is a condition that raises `CannotJudge` itself                  | refused: it stopped before it judged every element                                                                                 | refused until task 109                              |
| names an element it was not handed, or no line                   | refused (line 0, and a line past the file's end)                                                                                   | refused until task 109                              |
| remembers what it saw, and reads `.node` (review)                | asked twice of one element, and answered `False` the second time: **the element dropped in silence**                               | asked once: the texts go with the batch             |
| is slow                                                          | nothing bounds it; Ctrl-C ends it in 0.5 s and the project is usable after                                                         | as it was                                           |
| judges the same project itself                                   | refused by name; another project works                                                                                             | judged, on a second handle                          |
| starts a thread that judges the same project, and waits for it   | **hung for good.** Never a pass, and a runner's timeout ended it                                                                   | judged, on a second handle                          |

The `sys.exit(0)` row is a measured false green of the obvious implementation: the command line catches only `Exception`
while it judges. The rows marked (review) were measured by the review, on the prototype's Python host with elements made by
hand, and not through `check()`.

Two of the command line's words are wrong today where a function raises: `eess check` says the rule file "could not
be evaluated, so its rules enforced nothing", though its other rules were judged; and the author's own words are respelt
([bug 0877](../bugs/fixed/0877-eess-py-respells-the-authors-words-and-the-projects-code.md)).

### Combinations

`eess_binding.Predicates` was given leaves that run the author's function once an element and answer `undecided()` from
`CannotJudge` and `test()` from the answer. `and`, `or` and `not` came out as strong Kleene, each function was asked once an
element, and `and_` of two over 200,000 elements took 0.69 s of CPU. **Task 59 needs no change to the kernel.**

## The design, as the spike brought it

1. **One shape of function to learn: `E -> bool`.** `define_predicate(description, test)` keeps the elements it answers
   `True` for. `each(test, message)` makes a condition of the same shape. `define_condition(description, evaluate)`
   is for a condition over the whole selection (two functions of one name, say): `evaluate(elements, context)` gives
   `element.violation(message, at=node)` and `element.cannot_judge(why, at=node)`. The names are the family's.
2. **The record** is a frozen, slotted dataclass per subject: what its file says, as written, and where. It says
   nothing that turns on resolution. Where a record must carry a resolved fact (an import's target, on `Module`),
   reading one that is not known raises `CannotJudge`, as eess-md's `UNKNOWN` does.
3. **`.node`** is Python's own node, of the text the engine read. The engine sends a call's texts when the host answers
   `{"wants": "texts"}`, so the file is never read a second time
   ([plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)). One file's tree is held at
   a time and none between calls. An element with no such node is a cause.
4. **What a name means is a filter's to say.** `calls` gains `call("subprocess.run")`, three-valued, on the resolver that
   `not_call` uses already. The filter runs first, so the function is handed 21 calls and not 190,533.
5. **Transport:** 2,048 elements a call. A condition's selection is sent in parts and judged at the last. How often a
   function is called is not promised: it is asked again of the element at which the text was first wanted.
6. **`CannotJudge` is raised**, not answered: it needs no third value in the author's types, works from inside a helper,
   and the adapter gives the kernel the `undecided` it wants.

### What it keeps the engine from changing later

The records' field names and types, which can grow. The positions, which are Python's. Nothing of the engine's tree,
its resolver or its other facts: they are not on the view. `ast` is Python's promise, not eess's.

### What is new, and why the family's way could not do it

1. **Two layers, a record and a node.** eess-ts has one, because its engine walks the tree that its view shows. eess-py's
   facts hold no function bodies, and Python's standard library has the node, in the shape its authors know, for the
   price of a parse of the files a rule asks about.
2. **`CannotJudge` as an exception of the author's.** The family has the member (`undecided`) and a throw of the
   library's own (`UNKNOWN`). In Python one exception does both.
3. ~~The relay to the caller's thread.~~ **Not new** (the review): `native/crates/eess-seam/src/relay.rs` answers a host's
   calls on the calling thread for every request that is judged in the pool, eess-py's among them. The prototype put a
   second relay inside it, for the thread eess-py judges on for its stack, and each call crossed twice.
4. **Refusing what is no `Exception`.** Node has no counterpart to `SystemExit`.

A sentence for [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) (clause 6, "The view") was worded here. The review's text takes
its place; [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) holds it, beside task 58, for the owner to accept.

## What the review found, and what was decided

The architect's review of 2026-12-22 read the design and the prototype, and drove the prototype's Python host by hand on
3.14 and 3.15. Every decision here is taken, and each is overrulable.

**Blocking, and changed:**

1. **A skip gets through** (B1). `unittest.SkipTest` is an `Exception`, was raised again as it was, and pytest said
   `SKIPPED`. A list of dangerous exceptions always misses one. So whatever a function raises, except `CannotJudge` and
   `KeyboardInterrupt`, becomes one `ArchConfigError` (`author-function-raised`), raised from the original and naming the
   function, the element and what was raised ([ADR-009](../../adr/009-agent-first-failure-surfaces.md)). The binding's `judge_with` still hands back
   the caller's own exception: the wrapping is the runtime's.
2. **A condition over the whole selection holds two more false greens** (B2): a `StopIteration` that ends its iterator, and
   a missing node caught inside its loop. The first version has only the shape this spike set out to teach, `E -> bool`:
   `define_condition(description, each(test, message))`, asked with the call a predicate is asked with. A plain `evaluate`
   is refused by name until task 109, which closes both.
3. **The record handed the author the mistake it was made to prevent** (B3). `call.callee == "subprocess.run"` is what an
   author writes first, and it is the comparison that found 1 of 5. So no `callee`, `decorators` or `element` on a record;
   the engine's filters answer those. No `module` either: it comes from the roots of one run, and a file two runs judge can
   have two. `annotation` and `returns` stay, as written.
4. **A function asked twice can drop an element in silence** (B4): a predicate that keeps a `seen` set answers `False` the
   second time. So a function is asked once for an element and a rule, and the texts of a batch's files go with the batch.
   This spike rejected that for its size without timing it: 16.3 MB of source was read out of JSON in 0.10 s of CPU.
5. **The sentence for the ADR was incomplete** (B5). A TypeScript or a Rust host has no Python `ast`; the interpreter's parse
   has to be said to judge nothing ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 1); and a resolved import on `Module` broke
   the sentence. No record holds a resolved fact.

**Changed in the plan's rows** (R1 to R9):

- **One relay, one hop** (R1), and **a handle for each depth of host calls** (R2), as eess's Node host keeps
  (`packages/core/src/native-seam.ts`): the engine cannot tell a thread the function started from an unrelated one, so
  refusing would turn an innocent rule red at random. The price is a second read of the project. Both are task 84's.
- **The format of the descriptions names an element and does not define one** (R3): `elements`, task 108.
- **What knows no dialect is a host module of its own** (R4), which eess-md's Python rules use too.
- **The filter is named `call`** (R5), and drops a callee that is no dotted name, which its docstring says.
- **The family's format for a cause, for the calls and for numbering functions** (R6), in task 58.
- **Python's parser fails or warns where the engine did not** (R7): a t-string on 3.12 and 3.13, an invalid escape under
  `filterwarnings = error`, an expression of 20,000 terms on 3.12 and 3.13. Warnings are silenced, and a failure is one
  cause for the file ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5).
- **`CannotJudge` derives from `BaseException`** (R8), as pytest's outcomes do.
- **The order and the size** (R9): task 58 was not one task. Functions alone come first; `Call` says nothing without its
  node, so it waits for task 104.

**Left open:** names inside a function's body. A rule that walks `ast.walk(function.node)` still follows names by hand, and
there is no way to ask the engine. Task 110, and the first lines of `.node`'s documentation.

**Agreed as they were:** the record with a node behind it, `CannotJudge` as an exception, the strict `True` or `False`, an
undecided element asked too (a `no` decides it, [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 4), and that task 59 needs no
change to the kernel.

## The build

In [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), in this order: task 43 (whose words close
[bug 0877](../bugs/fixed/0877-eess-py-respells-the-authors-words-and-the-projects-code.md)), 105 (the `call` filter), 84
(`judge_with`), 108 (`elements`), 58 (functions), 104 (`.node` and calls), 109 (conditions over the whole selection), 59
(combinations) and 106 (the other subjects). The rows say what each proves. The prototype is about 1,150 lines with its
test, and did not regenerate `steps.json`; it is a reference, not a start.

## Rejected

- **`ast` alone.** The author follows the names, and gets it wrong in a way that is green. It costs a parse of every file
  even where the record answers.
- **Records alone.** Every question about a call's arguments or a function's body waits for a release of the engine.
- **An `ast`-shaped view made from the engine.** The facts hold no bodies, so the tree would cross the seam: 2.4
  million nodes at 2.3 µs or more is what `ast.parse` costs. `isinstance(node, ast.Call)` would be false, or eess would own
  133 node classes over four Pythons.
- **The host reading the file again**, checked by a hash: a second read of the disk, where
  [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) has one.
- ~~**Every text sent with the first call:** 19.3 MB for rules that read none.~~ Taken after the review, a batch's texts with
  the batch: asking for them later asks a function twice.
- **Trees kept between rules:** 670 MB on Django.
- **`-> str | None`, the message or nothing.** A forgotten `return` is `None`, a pass. mypy catches it and Python does not.
- **Resolved names on the record** (`call.target`): a name not known would need an answer, and an author who compares
  it with a text turns "not known" into "no".

## Not measured

- A quiet machine (the lowest load of any number here is 11), and the published profile (fat LTO).
- `.node` for modules, references, handlers, variables and comments (task 106 says which have one; a comment has none).
- A workspace: the prototype asks a function once per run of pytest, where task 58 is to ask once over the union.
- `pytest-xdist`, `asyncio` runners, and free-threaded Python.

## Found on the way

- [Bug 0876](../bugs/fixed/0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md): an import rule over all of
  Django costs 16 s of CPU for each rule, 37 s for the first. The recommended
  design costs about 1 s on each rule here.
- [Bug 0877](../bugs/fixed/0877-eess-py-respells-the-authors-words-and-the-projects-code.md): the engine respells the author's
  words, and the project's code, in what it reports.

## Artefacts

The prototype is the last commit of `eess-py-predicates`. The measurement scripts (`ast_cost.py`, `bench.py`, `split.py`, `agree.py`,
`behave.py`, `deadlock.py`, `kleene.py`, `typed_wrong.py`, the rule files and the small project) are in the scratchpad's
`spike-predicates` folder of the session that ran this spike.
