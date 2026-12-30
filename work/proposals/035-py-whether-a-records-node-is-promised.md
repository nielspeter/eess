# Proposal 035 — py: whether a record's `node` is promised

**State:** Draft — filed 2026-12-28; reviewed the same day by the architect and the product lenses, which differed; ruled the same day by the owner (Split and sequence, [Review](#review--2026-12-28)): a call's arguments as facts are [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), and `node` is Held. A decision paper and no design of its own: [spike 0875](../spikes/0875-what-a-hand-written-python-predicate-receives.md) and its review are the design. Read for it: the spike, the rows of tasks 104, 106, 109 and 110, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5. Measured for it, on 2026-12-28: Python's `ast` on CPython 3.12 to 3.15, and the recorded differences between the engine's parser and CPython. Nothing built.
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

**8. What a trial of the released package asked for** (added with the review of 2026-12-28). On 2026-12-28 eess-py 1.0.0 was tried on a second Python adopter, with 13 rules taken from the project's own documents. It could not write the rules about a call's arguments, and one about what a module does not reach through others. None of the 13 asked for a node or for a function's body. The trial's own record of it is the dated evidence for task 104 in [plan 1062](../plans/1062-eess-py-after-its-first-release.md), group C: two sentences of the adopter's documents were about an argument of a call, and neither could be written. What it asked for of reach is [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md). Of the other records the trial and the adoption left (twelve bugs, from [bug 1080](../bugs/fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md) to [bug 1091](../bugs/fixed/1091-the-github-formats-annotations-name-files-from-the-working-folder.md), and three proposals, from [proposal 038](./038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md) to [proposal 040](./040-a-run-says-what-its-baseline-holds-in-every-format.md)), none is about a call's arguments: each was searched for the word.

**Not measured:** whether a rule an adopter has asked for needs a body or a call's arguments (this paper did not look for one, and a proposal is not evidence of demand; _the trial of Evidence 8 has since looked: a call's arguments, and no body_); positions in a file with a byte order mark, form feeds or line endings other than `\n`; any interpreter but CPython.

## Proposed API

**Recommended: the narrow promise.** `node` is offered, and what eess-py promises of it is where it comes from, never what it is:

1. **Which text.** The node is of the text the engine read for this verdict, sent with the batch, never read again from the disk.
2. **Which parser.** CPython's `ast.parse`, by the interpreter that runs the rule, with warnings silenced. eess-py promises `node` on the Pythons its CI runs (3.12 to 3.15 today), as eess-ts names its ts-morph versions.
3. **Which node.** The one that starts and ends where the engine's element does, by positions the engine sends and the oracle records. Its type is in the record's annotation: `ast.FunctionDef | ast.AsyncFunctionDef` for a function, `ast.Call | ast.Name | ast.Attribute` for a call. _(Marked by the review of 2026-12-28, the architect: this contradicts Evidence 4. A decorated function's element is at its first decorator's line and its node at the `def`'s, so the node is found by a span the engine sends for it, apart from the element's `line`, and anything but exactly one node there is a cause.)_
4. **None is never a pass.** An element with no such node is a cause that nothing waives ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)): reading `.node` raises the runtime's "cannot judge" for it, also where the function catches it. A text that `ast.parse` fails on is one cause for the file, which says to leave the file out or to run the rules on a newer Python.
5. **The parse judges nothing** ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 1): which elements there are, which a filter keeps, and where a finding is, are the engine's.
6. **Not promised, and said so in the first lines of `.node`'s documentation:** the node's fields and classes, which are Python's and change with it; what a name in it means, which the engine has not followed; that two reads give one object; that the tree may be changed (it is shared by the file's elements).
7. **Other hosts.** `node` is Python's alone: in any other host it is refused by name ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5 gains a line), and [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 says so: the record's fields are the same in every host, and `node` is the one member that is not. The text proposed in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) (after its task 120's row) is that paragraph; points 1, 2 and 6 here are what it lacks. _(Corrected by the review of 2026-12-28, both reviewers: `node` would be the first such member of eess-py's, not of the family's. Four fields of eess-md's and eess-mermaid's records are TypeScript's alone, and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5 already refuses type reads and `mermaidParser()` outside Node. And the architect: `.node` is read as the function is called back and is never in a plan, so "refused by name" is no plan declined; see its change 2.)_

**What this binds eess-py to:** the texts crossing the seam with each batch (16.3 MB read out of JSON in 0.10 s; what writing them costs the engine is task 104's to measure); a call's end as a recorded fact on four Pythons; the agreement of positions held on each supported Python over the wide set, and run again for each new Python before it is claimed; a cause, with words an author can act on, for each text of Evidence 1 that the engine reads and `ast.parse` does not; one more refusal by name in every host that is not Python. **What it does not bind it to:** any shape of `ast`. A new Python that renames a node breaks a rule that names it, and that is said to be the rule's.

**Built in this order, and no wider:** `Function` and `Call` (task 104), since `call()` is there to say which call; the other four records when a rule asks for one (task 106, as its row says).

## Alternatives considered

**A. A record of facts, and no node.** Each question becomes a field: `Call.keywords` (the names as written, `None` for `**`), a count of positional arguments, and so on, one release each. _(Corrected by the review of 2026-12-28, product: these two fields were sketched without reading the sibling. eess-ts has `haveArgumentContaining`, `notHaveArgumentContaining`, `haveArgumentWithProperty` and `identifyByArgument`; the review's shape is one field, `Call.arguments`, of an `Argument` beside `Parameter`.)_

- _For:_ the record stays the same in every host, so a rule written in Python can be written in TypeScript or Rust ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1); no second parser, so Evidence 1 to 3 do not arise; no parse to pay for (1.0 s against 11.3 s); nothing on the record tempts an author to follow a name. Task 109's second false green, an element with no node dropped inside a loop, cannot happen, and task 110 has nothing to ask.
- _Against:_ the spike measured it: "records alone cannot write the second rule at all". Every rule about a body waits for the engine, and a body has no natural list of facts. It decides against what the review agreed. _(Corrected by the review of 2026-12-28, product: the spike's sentence is of today's record, which has no `Call` at all. One fact, a call's arguments, lets its second rule be written.)_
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
- **Another host refuses by name.** A plan that asks for `node` from a host that is not Python is declined, and the decline fails the run. _(Marked by the review of 2026-12-28, the architect: this cannot be built as worded, for no plan asks for `node`.)_
- **Non-vacuity:** the spike's second rule finds 5 of 5 in its small project, through `check()` and `eess check`.

For alternative A the criteria are each fact's own: recorded by the oracle on four Pythons, and a rule that reads it red on the corruption it names.

## Open questions

Reserved for the owner:

1. **Is `node` promised**, and if so as B? This is the decision task 104 waits for.
2. **If B: the amendment.** [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 says the record is "the same in every host". B makes one member an exception. Whether that is an amendment of the clause or a reason for A is the owner's to weigh: it is the first thing a Python author can write that a TypeScript or Rust author of eess-py's rules cannot. _(Corrected by the review of 2026-12-28, both reviewers: the first for eess-py, not for the family, as under point 7. The architect reads the precedent as the answer: an amendment.)_
3. **If A: which facts first.** The spike's rule needs a call's keywords. Whether to build that one fact now, or to wait for a rule that asks, as task 106's row does for the other subjects.
4. **Names in a body** (task 110) are open under B and absent under A. Whether B is accepted before that spike has run, with the caution in `.node`'s first lines as the only guard.

## Scope

A decision, and the wording of what is promised. Not in it: building `node` (task 104 of [plan 1062](../plans/1062-eess-py-after-its-first-release.md), as its row has it); the records of the other subjects (task 106); conditions over a whole selection (task 109); what a name in a body means (task 110); type reads, which go to ty ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).

## Review — 2026-12-28

**Ruling: Split and sequence**

The owner's, 2026-12-28. The architect and the product lenses reviewed this paper and differed: the architect recommended `Ship with changes` (the narrow promise now), product recommended this ruling. The coordinator put the split to the owner ("Do you want the split?"), and the owner answered: "yes, the split". Each review is given below under its reviewer. Where a review falsified a sentence of this paper, the sentence is annotated in place above, and listed under "Corrections to this record".

### Disposition, per ask

| Ask                                                                                                           | Disposition            | What it becomes                                                                                                                                                                                                                                                                                                                                                                                               |
| ------------------------------------------------------------------------------------------------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **a** — a call's arguments, as facts on a `Call` record, and `satisfy()` on `calls`                           | **Accepted, reshaped** | [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), built 2026-12-30. Reshaped from this paper's alternative A as product's change 2 says: one field, `Call.arguments`, of an `Argument` beside `Parameter`, the same in every host. It is what the trial and the spike asked for, and it waits for no decision.                                                  |
| **b** — `node`: Python's own `ast` node on a record, with the texts of a batch and the agreement of positions | **Held**               | Not decided, and not built. It unholds when a rule from an adopter's own documents needs a function's body, or something the argument facts cannot say. If it is then built, it is this paper's alternative B, and the architect's four changes below are its conditions: the promise in an ADR, point 7 as a mechanism that can go red, points 3 and 4 repaired, and no mechanism beside the two that exist. |

### Where the two agree

- The paper's evidence is measured and its alternatives are costed fairly. C and D are rightly not recommended.
- If a node is ever offered, B is its design, and `node` is its name.
- "The first thing a Python author can write that a TypeScript or Rust author cannot" is true of eess-py and not of the family.
- Either way nothing breaks 1.0.0: the records are frozen, slotted and keyword-only, and a new member, a `Call` record and `satisfy()` on `calls` are additive.
- No rule that anyone has asked for needs a function's body.

### Where they differ

- **The architect: decide B now.** What B promises (where the node comes from, and that no node is a cause) is all eess-py can keep and all it needs to keep; the family has both mechanisms it needs; A cannot write the rule the spike measured; and holding it back for task 110 would not bring that task's answer sooner.
- **Product: facts first, and leave `node` undecided.** Every measured ask is for a call's arguments, which a fact answers in every host with no second parser. A first and B later is additive at both steps; B first cannot be withdrawn inside 1.x. Once `.node` exists it takes every later ask, so the record that all hosts share stops growing.
- **The point between them** is the paper's own sentence "a body has no natural list of facts". To the architect it is the reason to offer the node; to product it is an argument about a consumer nobody has met.

### The architect's review

It recommends `Ship with changes`: B is right and fits the family; four changes to its wording and to where it is recorded, none of which reopens the design. Read for it: this paper, the spike, the rows, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6, [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clauses 5 to 7, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clauses 1, 2 and 5, eess-py's Python package, `packages/core/python/src/eess/_functions.py`, the format of the descriptions and its emitters. Not read or run: the engine, the wide set.

**Findings.**

- **The ask is no duplicate, and the plumbing exists.** The format of the descriptions already has a field that one host alone has (`host`, in `native/api/eess-api-1.schema.json`, whose own words name "Python's own `ast` node"); four fields of eess-md's and eess-mermaid's records carry it as `typescript`. The "cannot judge" that counts when it is caught is the kernel runtime's (`CannotJudge` and its record of each one made, in `eess._functions`), and `Unread` is the pattern for a field that raises when it is read. So `node` is a new member of an existing record, by an existing word of the description, failing through an existing door.
- **[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 needs an amendment, a smaller one than the paper fears.** "The same in every host" is false once `node` exists. But the clause's first sentence supports B ("in the shape its host's adopters already use"), and precedent answers open question 2: an amendment, not a reason for A.
- **[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5 needs more than a line.** Its heading says "what only Node can answer"; `node` is what only Python can. The clause is generalised to "what only one host can answer", heading included.
- **[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 2 holds if `node` goes through the description**, as a field of `Function` and `Call` with `host: "python"`, so that `check:api` holds it. The emitter (`scripts/api/python-elements.mjs`) has the slot today and no shape for it.
- **[ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) is consistent as it stands.** By analogy with [ADR-020](../../adr/020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md), "promised on the Pythons its CI runs" must cite a mechanism CI runs (the recorded cases on four Pythons), not the wide set, which is a local run.
- **A binding decision has no home.** The only text is a paragraph quoted in a completed plan. Points 1 to 7 are seven enforceable clauses and belong in an ADR with Enforcement rows.
- **Kernel or dialect:** the node, the parse, the lookup and the `Call` record are eess-py's host. Nothing new belongs in the kernel. Two dialects would then hand a host a file's text in two ways (eess-ts on request, `native/crates/eess-ts-native/src/host_view.rs`; eess-py with the batch): tolerable, and task 104's row should say why.
- **It can go red, with two repairs.** A missing node is a cause when it is raised, when it is caught on the function's thread, through `hasattr` and `getattr`, in a whole-selection condition (refused until task 109), and for a file the parser fails on. The repairs: **point 3 contradicts Evidence 4**, for a decorated function's element is at its first decorator's line and its node at the `def`'s (5,709 in Django), so "starts and ends where the engine's element does" either makes those causes or is not how the node is found; and **"fails" must mean whatever `ast.parse` raises**, not a list.
- **Point 7 as worded cannot be built.** `.node` is read inside the host's function when it is called back and is never in the plan, so no plan can be declined for it; and no other host writes eess-py's rules today. The family's treatment of a field one host has is to leave it out elsewhere, which is loud in Python and in Rust and silent in JavaScript, where a member that is not there reads `undefined`.
- **What "no node is a cause" does not close, and cannot:** a rule that read a node and judged it wrongly (Evidence 3 and 6). eess-ts's view has the same boundary, so it is no reason against B, but the claim is to be worded exactly: "never a pass for want of a node".
- **Measured for the review** (CPython 3.14.4, warnings silenced), three of this paper's "not measured":

  | text handed to `ast.parse`        | result                                                |
  | --------------------------------- | ----------------------------------------------------- |
  | a `str` that begins with U+FEFF   | `SyntaxError: invalid non-printable character U+FEFF` |
  | the same as `bytes`               | parses; the call at line 1, column 0                  |
  | `\r\n` and lone `\r` line endings | parses; lines and columns as with `\n`                |
  | a form feed before a statement    | parses; `col_offset` counts the form feed as one byte |

  The engine reads a UTF-8 file with a byte-order mark ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 5). If its text crosses the seam as a `str` with the mark kept, every such file is a cause for every rule that reads `.node`: no false pass, but a red on a file the engine judges, with a remedy that is wrong for it. Not measured: the engine's positions for the three, and the other three Pythons.

**Its four changes.**

1. **Give the promise a home in an ADR.** Points 1 to 7 become a clause with Enforcement rows (recommended: a new clause of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)); [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6's sentence becomes "the fields the engine sends are the same in every host; `node` is the Python host's own, made by its runtime"; [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5 is generalised.
2. **Restate point 7 and its criterion as a mechanism that can go red:** `node` is a field of the description with `host: "python"`; an emitter for a host where an absent member is no error writes a member that throws by name; the row is `pending`, owned by eess-py's TypeScript builders ([plan 1062](../plans/1062-eess-py-after-its-first-release.md), "Out of scope").
3. **Repair points 3 and 4.** The node is found by the span the engine sends for it, a recorded fact apart from the element's `line`, and by its class; anything but exactly one is a cause; a parse that raises anything is the file's cause; the claim is "never a pass for want of a node". Task 104's proofs gain a recorded case each for a byte-order mark, a form feed and `\r\n`.
4. **Task 104 builds on the two mechanisms that exist and adds none:** the kernel runtime's `CannotJudge`, raised on the thread that asks, with its limit (one caught on another thread is not seen) carried into `.node`'s documentation; and the description's `host` field, not a line written into a generated file.

**Minor.** The ADR clause should keep "one file's tree at a time" as a stated bound, since nothing else stops a later change from keeping every tree. On open question 4: accept B before task 110.

### The product review

It recommends `Split and sequence`, the closest value of the lane's to its own words, "needs more evidence for the node; ship the facts first". Read for it: this paper, the rows, the names of eess-py's and eess-ts's descriptions, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5, the records' declaration, the spike's lines on keywords. Nothing run.

**Findings.**

- **The ask as written is a node; the ask as evidenced is a call's arguments.** The spike's first rule is written on records today, and its second needs a call's keywords and nothing else. The trial of the released package (Evidence 8) was stopped by a call's arguments and by a transitive "does not reach". The count: two consumers for a call's arguments, one for transitive reach, none for a body.
- **The sibling has the words, and this paper did not look.** eess-py's `calls` has no word about arguments. eess-ts ships `haveArgumentContaining`, `notHaveArgumentContaining`, `haveArgumentWithProperty` and `identifyByArgument`. So the gap is a capability the flagship dialect already names, not a missing escape hatch; and alternative A invents `Call.keywords` and a count without having read them.
- **A node does not answer the trial's question better than a fact.** Where an argument is a name, `call.node` gives an `ast.Name`, and the author follows it by hand, which Evidence 6 measured. A fact gives the same text and the same limit.
- **Across Python versions**, B's quiet half is the product's cost: a rule written before a new kind of node passes over it in silence (Evidence 3), and "that is said to be the rule's" will be read as eess's by an adopter at each upgrade. B also ties each new Python to a second parser, and costs 11 times the CPU, which an adopter meets as a slow gate.
- **Across hosts** the direct cost is small, for a Python project writes its rules in Python. The cost that is real is indirect: with `.node` there, nobody files "I need a call's arguments", shared rules and presets ([ADR-006](../../adr/006-framework-rules-architecture.md)) are written on `ast`, and the other hosts of eess-py stay behind.
- **A's cost, said fairly:** a question the record cannot answer waits for a release, where B answers the same day. That is the one argument for B, and why the review does not say "do not ship".
- **Scope:** task 104's row holds four things behind one decision: the `Call` record, `satisfy()` on `calls`, the texts crossing the seam, and `.node`. The first two have a consumer and need no decision, and tasks 106, 109 and 110 queue behind the row.
- **`Call.node` is not always a call.** For a decorator that is a name alone it is an `ast.Name` (2,146 in Django), and the spike's own `call.node.keywords` is then an `AttributeError` that refuses the whole rule. A fact has no such corner: a bare decorator has no arguments.
- **Tier:** a node invites an author to decide by hand what a name means, inside a rule that reports as a static check. A sentence in the documentation is not a guard.
- **Packages:** eess-py a minor; `@nielspeter/eess-binding` a minor for the new facts. Under A no ADR changes. `.node` taken out again would be a major.

**Its four changes.**

1. **Split task 104.** `Call`, its arguments and `satisfy()` on `calls` are a task that waits for no decision; `.node`, the texts with the batch and the agreement of positions are a second, which waits.
2. **Shape the facts on what exists:** an `Argument` beside `Parameter` (`name`, the keyword or `None`; `kind`, positional, keyword, `*` or `**`; `value` as written), one field `Call.arguments` in place of A's two; any word on `calls` is the sibling's (`have_argument_containing`), never a second word for it.
3. **Give the node a trigger in place of a decision now.** Open question 1 stays open, and what closes it is written down: a rule from an adopter's own documents that needs a body, or that the facts cannot say.
4. **Correct two statements** (both annotated above), and file transitive "does not reach" as a proposal of its own (filed since: [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md)).

**Not checked by it:** whether eess-ts's argument conditions are documented for adopters; what sending a call's arguments as facts costs the engine.

### Corrections to this record

- **"The first thing a Python author can write that a TypeScript or Rust author … cannot"** (open question 2, and point 7's "the one member that is not"). True of eess-py, false of the family: four record fields are TypeScript's alone already, and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5 refuses type reads and `mermaidParser()` outside Node. Both reviews. Annotated in both places.
- **"Records alone cannot write the second rule at all"** (alternative A, _Against_) is a sentence about today's record, which has no `Call`. One fact removes it. Product. Annotated.
- **Alternative A sketched its facts without a survey**, which this lane exists to prevent: eess-ts's four words about a call's arguments were not read. Product. Annotated.
- **Point 3 contradicted this paper's own Evidence 4**, and point 7's acceptance criterion named a refusal that cannot be built. The architect. Both left as written and marked, for they are part of what is to be decided.
- **The board's row had five cells of six.** Mended.
