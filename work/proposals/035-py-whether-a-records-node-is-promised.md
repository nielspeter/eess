# Proposal 035 — py: whether a record's `node` is promised

**State:** Draft — filed 2026-12-28, not reviewed. A decision paper and no design of its own: [spike 0875](../spikes/0875-what-a-hand-written-python-predicate-receives.md) and its review are the design. Read for it: the spike, the rows of tasks 104, 106, 109 and 110, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5. Measured for it, on 2026-12-28: Python's `ast` on CPython 3.12 to 3.15, and the recorded differences between the engine's parser and CPython. Nothing built.
**Priority:** Medium — it extends what an author can write. Four tasks of [plan 1062](../plans/1062-eess-py-after-its-first-release.md) wait for it: 104 by its row ("that decision"), and 109's second false green, 106 and 110 behind 104.
**Origin:** self-found — the owner's decision, reserved on 2026-12-23 in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md): "`node` is not decided … It would make Python's `ast` a public promise of eess-py."
**Affects:** eess-py's records (`Function` today; `Call` and four more by tasks 104 and 106), `satisfy()` on `calls`, and the sentence of [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 that says the record is "the same in every host".

## Problem

**What an author has today.** A function of one element, `E -> bool`, given to `define_predicate(description, test)` or to `define_condition(description, each(test, message))` (predicates combined by `and_`, `or_` and `not_` are task 59 of [plan 1062](../plans/1062-eess-py-after-its-first-release.md), and change nothing here). `satisfy()` takes it on `functions` alone. The function is handed a frozen record of what the file writes: `name`, `qualname`, `params` (each a `name`, a `kind`, its `annotation` as written, `has_default`), `returns`, `is_async`, `in_class`, `path`, `file`, `line`. It raises `CannotJudge("why")` for an element it cannot judge, which is a finding nothing waives; whatever else it raises, and an answer that is no `bool`, refuses the rule by name. The record says nothing of what a name means: the engine's filters do (`have_decorator`, `call`).

**What an author cannot write.** Anything about a function's body, and anything about a call but which function it is of. The spike's second rule, "`subprocess.run` says `check=`", cannot be written: no fact holds a call's keywords, and `calls` takes no function. Each such question waits for a fact, and a fact for a release of the engine.

**The design that waits.** The spike recommended, and its review agreed, "the record with a node behind it": `record.node` is Python's own `ast` node, parsed by the interpreter that runs the rule from the text the engine read, when the function first asks. Task 104's row builds it for `Function` and `Call`. The owner reserved one question before it is built: whether `node` is promised. This paper says what a promise would bind eess-py to, what the alternatives cost, and recommends one.

## Evidence

**1. The node is another parser's reading of the text.** The engine parses with its own parser (Ruff's, vendored, in the grammar of the interpreter that runs the rule: `PyVersion::grammar`, `native/crates/eess-py-native/src/lib.rs`). `node` would come from CPython's `ast.parse`. They are held together by the recorded parse cases (`native/conformance/cases/py-parse`, 6,780 sources, each answered on four Pythons by `ast.parse` and then `compile()` of what it parsed). Where they differ is recorded (`known-differences.json` in seven of its nine sets, 267 entries, one for each source and Python), and is of four kinds:

| the two parsers                                                                          | recorded entries | what an author would see of `node`                                                                                                                            |
| ---------------------------------------------------------------------------------------- | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| neither reads the text (they refuse or decline it, in other words or at another line)    | 136              | nothing: the file has no elements                                                                                                                             |
| CPython reads it; the engine declines it (nesting past 100 levels, 46) or refuses it (4) | 50               | nothing new: the file is a cause of every rule today ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)), with or without `node` |
| the engine reads it; CPython refuses it                                                  | 76               | see below: for most of them `ast.parse` reads it too                                                                                                          |
| the engine reads it; CPython gives up on it as too complex (5,963 `elif` clauses)        | 5                | no node for any element of the file ([bug 0690](../bugs/0690-eess-py-judges-an-elif-chain-cpython-refuses-as-too-complex.md))                                 |

The last two kinds are what a promise is about: the engine has elements, and Python may have no tree. Of the third, measured on each of CPython 3.12.15, 3.13.16, 3.14.8 and 3.15.0: of the 19 such sources each has, **`ast.parse` reads 17 and fails on 2**. The 17 are sources that CPython's parser reads and its compiler refuses ([bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)); `ast.parse` does not compile. The 2 are an f-string whose format spec nests three deep, and `!=` under `from __future__ import barry_as_FLUFL` ([bug 0862](../bugs/0862-eess-py-reads-no-file-under-barry-as-flufl.md)). In those a function that reads `.node` has no node for any element of the file. Of the fourth kind, `ast.parse` ends with `MemoryError` ("too complex to parse", measured on 3.14), not `SyntaxError`: what the host catches to make a cause of is wider than a syntax error.

**2. Python's parser warns where the engine does not, and a project's settings make a warning an error.** Measured on the same four: a file that holds `"\d"` parses on each with warnings silenced, and is a `SyntaxError` on each with warnings as errors (pytest's `-W error`, `filterwarnings = error`). The engine reads the file (measured on 3.14). So the parse for `node` silences warnings, as task 104's row says, or a project's own pytest settings decide whether a rule can be judged.

The review of the spike named two more texts, and both are settled otherwise today, with no element to have a node. A t-string on 3.12: the engine reads in the grammar of the interpreter that runs the rule, and refuses it where that interpreter does (the recorded `escapes` cases). An expression of 20,000 terms: `ast.parse` fails on 3.12 and 3.13 (`RecursionError`) and reads it on 3.14 and 3.15, and the engine declines the file as nested too deeply (measured on 3.14), which is a cause already.

**3. Python's `ast` changes between versions.** Measured, the classes of `ast` and their fields:

| from → to   | classes   | what changed                                                                                                 |
| ----------- | --------- | ------------------------------------------------------------------------------------------------------------ |
| 3.12 → 3.13 | 132 → 132 | `TypeVar`, `ParamSpec` and `TypeVarTuple` gain `default_value`                                               |
| 3.13 → 3.14 | 132 → 133 | `TemplateStr` and `Interpolation` are new; `ast.Str`, `Num`, `Bytes`, `NameConstant` and `Ellipsis` are gone |
| 3.14 → 3.15 | 133 → 133 | `Import` and `ImportFrom` gain `is_lazy`                                                                     |

`FunctionDef`, `arguments` and `Call`, the nodes of the two records task 104 names, have the same fields on all four. A rule that names a class its interpreter lacks (`ast.Str` on 3.14, `ast.TemplateStr` on 3.12) raises `AttributeError`, which refuses the rule by name (`author-function-raised`): loud. A rule that does not know a new node (`isinstance(value, ast.JoinedStr)`, written before t-strings) passes over it in silence, as any `ast` tool does.

**4. Where a node is, and where there is none** ([spike 0875](../spikes/0875-what-a-hand-written-python-predicate-receives.md), "What the view can say that is not so"). After the engine sent a call's end as a fact, 0 of 49,176 functions and 270,721 calls of four projects had no node or another. Before, with the end worked out by the host, 8 calls of Django had none; each was a cause, not a pass. A decorator that is a name alone is a call to the engine and no `ast.Call` (2,146 in Django): its node is an `ast.Name` or `ast.Attribute`, which the type says. A decorated function's element is at its first decorator's line and its node at the `def`'s (5,709 in Django).

**5. What it costs to run** (the spike, Django: 2,923 files, 19.3 MB). A rule that reads each function's `.node` took 11 times the CPU of the same rule on records (11.3 s against 1.0 s); `ast.parse` of the texts alone is 4.2 to 5.0 s. One file's tree is held at a time; all of them kept is 677 to 709 MB.

**6. What a node invites.** The spike's rule about `subprocess.run`, written on nodes alone, missed 4 of 5 bad calls in its small project and 2 of 18 in Django: its author follows the imports by hand and misses `from subprocess import run`. The review took `callee` and `decorators` off the record for this reason (its B3). `call.node.func` is the same text one attribute further in. The spike's answer is the order of work: the engine's filter says which call it is (`.that().call("subprocess.run")`), and the function reads only the arguments. Names inside a body have no such filter: task 110, a spike with no design.

**7. What the family already promises of another project's tree.** eess-md hands a caller the `mdast` tree and depends on `@types/mdast`. eess-ts's public types are ts-morph's, "^27 || ^28", and CI runs its tests on 27 and on 28 (`CLAUDE.md`, Dependencies). Each names the versions it is checked on and promises the tree in those. eess-ts's view is its own object in ts-morph's shape, which eess must keep faithful; a `node` here would be CPython's own object, which eess-py has nothing to keep faithful of but where it is.

**Not measured:** whether a rule an adopter has asked for needs a body or a call's arguments (this paper did not look for one, and a proposal is not evidence of demand); positions in a file with a byte order mark, form feeds or line endings other than `\n`; any interpreter but CPython.

## Proposed API

**Recommended: the narrow promise.** `node` is offered, and what eess-py promises of it is where it comes from, never what it is:

1. **Which text.** The node is of the text the engine read for this verdict, sent with the batch, never read again from the disk.
2. **Which parser.** CPython's `ast.parse`, by the interpreter that runs the rule, with warnings silenced. eess-py promises `node` on the Pythons its CI runs (3.12 to 3.15 today), as eess-ts names its ts-morph versions.
3. **Which node.** The one that starts and ends where the engine's element does, by positions the engine sends and the oracle records. Its type is in the record's annotation: `ast.FunctionDef | ast.AsyncFunctionDef` for a function, `ast.Call | ast.Name | ast.Attribute` for a call.
4. **None is never a pass.** An element with no such node is a cause that nothing waives ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)): reading `.node` raises the runtime's "cannot judge" for it, also where the function catches it. A text that `ast.parse` fails on is one cause for the file, which says to leave the file out or to run the rules on a newer Python.
5. **The parse judges nothing** ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 1): which elements there are, which a filter keeps, and where a finding is, are the engine's.
6. **Not promised, and said so in the first lines of `.node`'s documentation:** the node's fields and classes, which are Python's and change with it; what a name in it means, which the engine has not followed; that two reads give one object; that the tree may be changed (it is shared by the file's elements).
7. **Other hosts.** `node` is Python's alone: in any other host it is refused by name ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5 gains a line), and [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 says so: the record's fields are the same in every host, and `node` is the one member that is not. The text proposed in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) (after its task 120's row) is that paragraph; points 1, 2 and 6 here are what it lacks.

**What this binds eess-py to:** the texts crossing the seam with each batch (16.3 MB read out of JSON in 0.10 s; what writing them costs the engine is task 104's to measure); a call's end as a recorded fact on four Pythons; the agreement of positions held on each supported Python over the wide set, and run again for each new Python before it is claimed; a cause, with words an author can act on, for each text of Evidence 1 that the engine reads and `ast.parse` does not; one more refusal by name in every host that is not Python. **What it does not bind it to:** any shape of `ast`. A new Python that renames a node breaks a rule that names it, and that is said to be the rule's.

**Built in this order, and no wider:** `Function` and `Call` (task 104), since `call()` is there to say which call; the other four records when a rule asks for one (task 106, as its row says).

## Alternatives considered

**A. A record of facts, and no node.** Each question becomes a field: `Call.keywords` (the names as written, `None` for `**`), a count of positional arguments, and so on, one release each.

- _For:_ the record stays the same in every host, so a rule written in Python can be written in TypeScript or Rust ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1); no second parser, so Evidence 1 to 3 do not arise; no parse to pay for (1.0 s against 11.3 s); nothing on the record tempts an author to follow a name. Task 109's second false green, an element with no node dropped inside a loop, cannot happen, and task 110 has nothing to ask.
- _Against:_ the spike measured it: "records alone cannot write the second rule at all". Every rule about a body waits for the engine, and a body has no natural list of facts. It decides against what the review agreed.
- _Cost:_ per fact, the engine's fact, the oracle's recording on four Pythons, the description and a release. Unbounded in number, small each.

**B. The narrow promise** (recommended, above).

**C. `node` promised as eess-py's own API**, its shape included: the same rule gives the same verdict on every supported Python. To keep it eess-py would own a tree: a copy of `ast` held still across versions, or its own node classes. The spike rejected both: "`isinstance(node, ast.Call)` would be false, or eess would own 133 node classes over four Pythons", and the tree would cross the seam, 2.4 million nodes for Django. Not recommended: it promises what Evidence 3 shows eess-py cannot keep.

**D. `node` offered and marked provisional**, promised later. It gets authors the node at once and keeps the decision open. Not recommended: a member of a public record is depended on whatever its documentation says, and the fail-closed half (point 4) has to be built and kept either way, which is most of the cost of B.

## Acceptance criteria

For the narrow promise, each with the corruption that must turn it red. They are task 104's "proves", with what Evidence 1 and 2 add:

- **A node that is another element's is never handed.** Each function and call of the wide set has the node of its own name, parameters and lines, on each of the four Pythons. _Break:_ an element's end moved by one column; that element is then a cause, and no rule passes it.
- **No node is a cause, never a pass.** _Break:_ the lookup answers `None` instead of raising; a predicate that reads `.node` and a condition's `each` are then red for the element, and a function that catches the "cannot judge" still does not have its answer taken.
- **A text Python's parser fails on is one cause for the file.** The three recorded sources that the engine reads and `ast.parse` does not: the nested format spec, `!=` under `barry_as_FLUFL`, and the chain of 5,963 `elif` clauses. _Break:_ the failure taken as "the file has no node to ask for", each element answered as if it had read nothing; the rule must not pass.
- **Warnings do not decide.** `"\d"` in a judged file under `-W error`: the node is there. _Break:_ the parse run without silencing; the test is red.
- **The node is of the text that was judged.** A file changed on the disk between the engine's read and the function's call: the node is of the text read. _Break:_ the host reading the file again.
- **A function is asked once.** A predicate that keeps a `seen` set and reads `.node` keeps every element (the review's B4).
- **Another host refuses by name.** A plan that asks for `node` from a host that is not Python is declined, and the decline fails the run.
- **Non-vacuity:** the spike's second rule finds 5 of 5 in its small project, through `check()` and `eess check`.

For alternative A the criteria are each fact's own: recorded by the oracle on four Pythons, and a rule that reads it red on the corruption it names.

## Open questions

Reserved for the owner:

1. **Is `node` promised**, and if so as B? This is the decision task 104 waits for.
2. **If B: the amendment.** [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 says the record is "the same in every host". B makes one member an exception. Whether that is an amendment of the clause or a reason for A is the owner's to weigh: it is the first thing a Python author can write that a TypeScript or Rust author of eess-py's rules cannot.
3. **If A: which facts first.** The spike's rule needs a call's keywords. Whether to build that one fact now, or to wait for a rule that asks, as task 106's row does for the other subjects.
4. **Names in a body** (task 110) are open under B and absent under A. Whether B is accepted before that spike has run, with the caution in `.node`'s first lines as the only guard.

## Scope

A decision, and the wording of what is promised. Not in it: building `node` (task 104 of [plan 1062](../plans/1062-eess-py-after-its-first-release.md), as its row has it); the records of the other subjects (task 106); conditions over a whole selection (task 109); what a name in a body means (task 110); type reads, which go to ty ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).
