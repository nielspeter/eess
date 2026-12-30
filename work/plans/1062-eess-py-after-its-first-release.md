# Plan 1062: eess-py after its first release

## Status

- **State:** Draft — a list of what [plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
  leaves unbuilt at eess-py's first release, each row taken from that plan's own row and entry. Nothing
  here is decided beyond "after the first release"; it is split before any of it is Ready (below).
- **Priority:** Medium — none of it changes what a green run of the first release means. Group A is
  time and memory, B bounds two walks that are slow and not wrong, C and E are things an author cannot
  yet write and is told so by name, D aligns eess-py with the family's mechanisms, F is a proof.
- **Effort:** Large — twenty-four rows. That plan sized the rest of its task 120 at about three days and
  the mutation run at five days of machine time; the others stand at its rule of an hour or two a task,
  and three are a spike or a decision with no size yet.
- **Created:** 2026-12-27
- **Context:** the owner's decision of 2026-12-27: eess-py's first release is cut from what is built,
  and tasks 45, 59, 74, 99, 102, 104, 106, 109, 110 and 121 of
  [plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), the two pull requests left of
  its task 107 and the rest of its task 120 are built after it. That plan's Progress disposes each of
  them to this one by link, so that it can be closed when the release is cut.

## Problem

[Plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) grew from 74 tasks to 117 while
it was built: reviews, an audit against the family and three spikes each added rows. The rows below are
the ones still open on 2026-12-27 that the first release does not wait for. Left in that plan they would
keep it open after its release had shipped, and a plan whose finished work reads as open work lies to
every later reader. Here each has its row, why it waited, and what it needs first.

## The deferred work

The task numbers are [plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s, and the
words of "what" and "proves" are its rows', shortened. "Why it waited" is the row's own reason where it
gave one; where it gave none, the reason is the owner's decision of 2026-12-27 alone.

### A. The work done once (task 121)

[Spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md) measured where the
time and the memory of eess-py's rules go, on pydantic, on Django and on the largest project of the
corpus (6,564 Python files: 11.4 s of user time and a peak of 1,733 MB for one rule of `functions`).
Every figure is the share a thing has today, the most its cure removes, not a prototype's result.

**Split 2026-12-28:** the three rows are built by [plan 1070](./completed/1070-eess-py-does-its-work-once.md), one pull
request each; their state is kept there.

| task        | what                                                                                                                                                                                                                                                                   | why it waited                           | needs first                                                                               | proves                                                                                                                                                                  |
| ----------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- | ----------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 121, first  | each text is parsed again for the names asked of it: [bug 0896](../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md) (5,114 parses beyond the facts' 2,922 on Django, at most 3.2 s of the 6.0 s that the first rule about imports judges for) | performance, and no verdict moves by it | nothing: the branch of the `*` imports, which holds `bindings.rs` and `modules.rs`, is in | the bug's verification, measured against the spike's figures                                                                                                            |
| 121, second | what each import names is worked out again by every rule: [bug 0897](../bugs/fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md) (0.7 s of each later import rule on Django, 0.95 s of each later cycle rule)                               | the same                                | the first, which holds the same files                                                     | the bug's verification, which also measures a second cycle rule again and decides on the graph's own half second                                                        |
| 121, third  | the facts' vectors shrunk to what they hold (at most 284 MB of the 1,740 MB the read of the largest project holds, 75 of 580 on Django), measured before it is claimed                                                                                                 | the same                                | the second                                                                                | the peak, before and after; its pull request also measures the 200 bytes of how each reference and call resolved (at most 416 MB there) and records that as a Draft bug |

Deferred by that task before this plan, and not rows here: a cycle's way written whole
([bug 1029](../bugs/1029-a-cycles-way-is-written-whole-however-long-the-cycle.md)).

### B. The bounds (task 107's pull requests 3 and 4, task 100's second half)

The kernel's `Budget` and its marked walk within a budget are built (pull requests 1 and 2 of that
task, [spike 1026](../spikes/1026-what-eess-pys-walks-of-what-is-left-out-cost-and-what-rests-on-them.md)).

| task             | what                                                                                                                                                                                                                                                                                                                                                                                                                                              | why it waited                                             | needs first                                                                                                                                                                                                          | proves                                                                                                                                                     |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 107, 3           | the two walks for a name that is not found: first the sabotage that shows what turns on their three answers, then a cap under which a walk that stopped answers the uncertain side ("not every file was read")                                                                                                                                                                                                                                    | its entry: "after the names work of another branch is in" | that names work, to be checked against what has merged since (the branches of the `*` imports and of a name given a module are in); its own sabotage comes first, for these walks feed answers that code branches on | with each walk broken to find nothing, the recorded verdicts that move are named; a capped walk answers the uncertain side, never a pass                   |
| 107, 4           | the names walk's running out (`MOST_GOALS`) on the kernel's identity: the finding of an instrument that ran out where a verdict rests on it, its rule and id `<tool>: <instrument>`, unsuppressable, folded to one by the kernel's dedupe ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) C3). It was written and tested for the second pull request and taken out again, to come in with its caller         | the same                                                  | 107, 3; and `Exhaustion::for_host` and `listed`, which say "dir" and "entries" for eess-ts's bytes, take the unit's name or move to eess-ts                                                                          | three rules whose names walk ran out are one finding; eess-ts's recorded answers of a walk that gave up do not move by a byte                              |
| 100, second half | the dead-glob diagnosis's walk of the folders left out, bounded by the kernel's exhaustion and never unbounded for each dead glob. Its gate was tried and taken out ([bug 1055](../bugs/1055-a-dead-glob-walks-every-folder-left-out-whatever-it-names.md)): every dead glob walks every folder left out up to its bound, 1.2 to 1.7 s for each beside a folder of 549,680 entries, nothing measurable beside an ordinary venv and `node_modules` | its entry: "waits for task 107"                           | that bug's design, which the gate's three failures are evidence for                                                                                                                                                  | a rule of absence whose glob reaches into a folder left out past the cap is red, and the four recorded verdicts of an absence over such a glob do not move |

### C. The author's own functions (tasks 104a, 104b, 109, 59, 106, 110)

`satisfy()`, `define_predicate`, `define_condition`, `each` and `CannotJudge` over `functions` are built
(tasks 58 and 117 of that plan). The order below is the one
[spike 0875](../spikes/0875-what-a-hand-written-python-predicate-receives.md)'s review gave.

| task | what                                                                                                                                                                                                                                                                                                                                                                                                                    | why it waited                                                         | needs first                                                                                                                                                                                          | proves                                                                                                                                                                                                                                                                      |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 104a | **Built (2026-12-30) by [plan 1069](./completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md).** Split from task 104 (2026-12-28, the owner's ruling on [proposal 035](../proposals/035-py-whether-a-records-node-is-promised.md)). The `Call` record with its arguments as facts (`Call.arguments`, each an `Argument`: its name, how it is given, its value as written), and `satisfy()` on `calls` | none: it waited only because task 104's row was written as one        | nothing                                                                                                                                                                                              | that plan's: the spike's second rule, `subprocess.run` says `check=`, judged through `check()` and `eess check`; each call's arguments recorded by the oracle on four Pythons                                                                                               |
| 104b | **Held (2026-12-28, the same ruling).** `.node` on `Function` and `Call` (Python's own `ast` node of the text the engine read); the texts of a batch's files go with the batch; a parse that fails is one cause for the file; a call's end becomes a recorded fact                                                                                                                                                      | the ruling: `node` is not decided, and waits for a rule that needs it | a rule from an adopter's own documents that needs a function's body, or something the argument facts cannot say; then that proposal's alternative B, with its architect's four changes as conditions | each function and call of the wide set has the node of its name, parameters and lines, on each Python; an element with no such node is a cause; a text that changed on the disk since the read is not what the node is of                                                   |
| 109  | `define_condition` over the whole selection: `evaluate(elements, context)`, refused by name until then. Two false greens of the prototype are closed first (a `StopIteration` inside `map(finding, calls)`, and a loop's `except Exception: continue` over an element with no node)                                                                                                                                     | none of its own                                                       | nothing for the first false green and for `evaluate` itself; the second false green is about an element with no node, which there is none of until 104b: it waits there, and cannot arise before     | red first: both false greens; a finding of another element, and of another element's line, refused                                                                                                                                                                          |
| 59   | **Built (2026-12-28) by [plan 1068](./completed/1068-eess-py-combines-an-authors-predicates.md).** `and_`, `or_` and `not_` over predicates, compiled by the kernel and run by `eess_binding.Predicates` ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 17); no change to the kernel                                                                                 | none of its own                                                       | nothing                                                                                                                                                                                              | the kernel's recorded combination cases through the binding; a leaf that cannot judge, in each combination, as strong Kleene ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)); a leaf that raises, or answers no `bool`, ends the rule in each |
| 106  | `satisfy()` and the records of the other five subjects, one at a time, when a rule asks for one: `except_handlers` first                                                                                                                                                                                                                                                                                                | its row: "when a rule asks for one"                                   | 104a, which makes the engine ask an author's function about a second subject: each record's facts follow it. A record's `.node` waits on 104b                                                        | one rule for each subject judged through `check()`                                                                                                                                                                                                                          |
| 110  | a spike, two hours, open, with no design: names inside a function's body. How does an author ask what a name in a body means: a filter over what a function holds, or a question of the engine about a node?                                                                                                                                                                                                            | its row: "open, with no design"                                       | 104b: it asks about a node, and is Held with it                                                                                                                                                      | a design brought back for decision; until then `.node`'s documentation says so in its first lines                                                                                                                                                                           |

**Evidence for task 104, 2026-12-28** (the trial of eess-py 1.0.0 on a second Python adopter; read on the released
package, where `calls` has `call(…)` as a filter and `not_call`, `not_exist` as conditions and no `satisfy()`): two
sentences of the adopter's documents were about an argument of a call, of the kind "the store is read as the role
`"clerk"`" for a call written `store.fetch("clerk", …)`, and neither could be written. A function of the author's own
that is handed the call's node (`node.args[0]`) writes both, so this is a rule that asks for `satisfy()` on `calls`, and
one more reason for the owner's word on `node`. The family's other shape for it is eess-ts's `haveArgumentContaining`
and `haveArgumentWithProperty`, which eess-py has no twin of; whether it should is not decided here. **Decided since, the same day** ([proposal 035](../proposals/035-py-whether-a-records-node-is-promised.md), the owner's ruling): the argument is a fact of the call, on its record, and `satisfy()` on `calls` hands it to the author's function (task 104a, [plan 1069](./completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)); `node` is Held (task 104b).

**Evidence for task 106, 2026-12-28** (the trial of eess-py 1.0.0 on the first Python adopter; read on the released
package): two rules of its decision records ask for a record this task names or one beside it. "A failure is raised
outside the `except` that caught it" needs a handler handed to the author's function with what its body raises;
`except_handlers` has no `satisfy()` and one condition, `not_be_silent()`, which asks the opposite. And "a function
registered by one decorator carries a second one too" needs `Function` to hold its decorators, which it does not. Both
are asks A and B of [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md),
where the builder's own words for them are the other shape.

### D. The family's mechanisms (tasks 99, 45, 102)

From the audit of eess-py against the family of 2026-12-18.

| task | what                                                                                                                                                                                                                                                                                                                                                                                                                                            | why it waited                                              | needs first                                             | proves                                                                                                                                      |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| 99   | the terminals on the kernel's `terminal` op: eess-py's `rule` op answers its receipt and its rule as eess-md's `judge` does under `context`, and `Dialect.ends` goes; the run's reporting state on a handle of its own, as Node's `reporterHandle()` is; from the reviews of tasks 43 and 44, the waivers' path index built once with the held read, a registered text of a `.py` path, and `Words::unsuppressable` decided by the host's table | none of its own; the runtime's half was built with task 82 | nothing                                                 | a run's summary counts what comments waived; `.check()` takes a baseline through the `terminal` op's options, with no second implementation |
| 45   | baselines, as the kernel keeps them: the `run` request's own `filters`, `baseline` and `diff`, and the `terminal` op's options, on one handle for each run; `haveAReason`'s 616 findings of 635 in the five projects are why it needs one                                                                                                                                                                                                       | none of its own                                            | 99, whose proof is a baseline through the `terminal` op | 328 findings of one rule behind a baseline; a new one fails                                                                                 |
| 102  | a cycle's identity: `cycles.rs` gives each edge the kernel's `cycle-edge::from->to` identity, as eess-ts's `eval_rest` does                                                                                                                                                                                                                                                                                                                     | none of its own                                            | nothing                                                 | an `.excluding()` that matches two edges of a cycle is named by the kernel's notice                                                         |

**Task 45's command line is built** ([plan 1063](./completed/1063-a-baseline-for-rules-written-in-python.md),
2026-12-27, for which eess-py's first release waited): `eess baseline` and `eess check --baseline`, on the
`run` request's own `filters`, for the rules of every dialect. Its proof stands there, on a baseline that
knows a finding by its file too and counts it, since the family's identity let a new finding through for
eess-py. What stays of the row here, after task 99: the `terminal` op's options (`.check(baseline=…)`, so
a rule under pytest), `diff`, and one handle for each run.

### E. eess-crossvalidate in Python (the rest of task 120)

`table_er_agree(entity=…)` and `scenario_citations_resolve(extract=…)` are built. Left, by that task's
own sizing: about three days in three pull requests.

**Split out (2026-12-28), and built:** [plan 1075](./completed/1075-eess-crossvalidates-own-rule-in-python.md) built the three
rows below, and says what was decided for them.

| task   | what                                                                                                                                                                                                                                                                          | why it waited                       | needs first | proves                                                                                                                                                                                                                                                        |
| ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------- | ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 120, 1 | the seam (Rust, half a day): the kernel's `rule` op answers a host rule with its context, as each dialect's engine does (`RuleContext::said`)                                                                                                                                 | its entry: "sized and brought back" | nothing     | the kernel's recorded cases of a host rule do not move                                                                                                                                                                                                        |
| 120, 2 | the kernel's rule in Python (a day): a selection (`elements`, `label`, `identify`), `correspondence(left=, right=, key_by=, match_by=, suggest=)` with `be_complete()` and `preserve_relations()`, the calls it asks in the dispatcher, and `files()` in `eess_crossvalidate` | the same                            | 120, 1      | red first, as task 117's: whatever such a function raises, and an answer of another kind, refuses the rule by name, and is never a pass; each call with its twin in TypeScript; the row of an ADR's Enforcement table for "no document is passed over for it" |
| 120, 3 | a side that is a rule's selection (a day): `select()` of eess-md, eess-gherkin and eess-mermaid, which `LEFT_OUT` keeps out until `correspondence()` is there                                                                                                                 | the same                            | 120, 2      | each with its twin in TypeScript                                                                                                                                                                                                                              |

### F. The mutation run (task 74)

| task | what                                                                                   | why it waited                                                                                                                                                                     | needs first                                                                                                    | proves                                            |
| ---- | -------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| 74   | the mutation run of `eess-py-native` (`code-quality/run.sh mutants -p eess-py-native`) | its row: it "waits for the engine to settle, and for a smaller form: 3,598 mutants on 2026-12-22, one at a time, at about 2 minutes each as the sabotage rows took, is five days" | a form by file, for the files a group has finished, to be decided; and groups A and B, which change the engine | the surviving mutants are each killed or recorded |

### G. What no Rust test reaches (the rest of task 70)

[plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 70 asked that each line of `eess-py-native` that can decide an answer and that no test reaches has
a case or is gone. For the first release its baselines were tightened and no more (the coordinator, 2026-12-27).
Measured that day at 4ef9eb67, before the last two branches of the engine were in: 99.29% of lines and 99.52% of
functions, 106 lines of 14,900 at 75 places in 27 files. **The reading below is by eye, not yet by sabotage**, and
the line numbers are that commit's: the first step is to measure again (`native/code-coverage/run.sh tests`, then
`report`; 34 minutes) and to break each place in turn, which says whether anything turns on it.

| task                        | what                                                                                                                                                                                                          | why it waited                                                                                              | needs first                                                                                                                                                              | proves                                                                                                                                                       |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 70, the places that decide  | about 31 places, each a branch that gives an answer and that no Rust test enters (the list below)                                                                                                             | more than a day of fixtures and sabotage rows, and two branches of the engine were still open in its files | the measurement again, and a sabotage row for each place: one that breaks nothing recorded has no test and gets one, red first through `rule.check()` or a recorded case | the ratchet's figure for eess-py-native rises and is tightened; each place below has a case, or is shown to decide nothing and is moved to the list after it |
| 70, the words               | 9 places that choose a sentence and no answer: `imports.rs` 784, 802, 833, 846, 852, 877, 990; `cycles.rs` 352; `project.rs` 139; `words.rs` 64                                                               | the same                                                                                                   | nothing                                                                                                                                                                  | a case where a neighbouring test already builds the fixture                                                                                                  |
| 70, the arms nothing enters | 35 places: a `let … else` or `_ =>` arm over a kind its caller has already matched, the closing line of a branch that is always taken, and the compile-time `Send` check of `judge.rs`, which no test can run | the same                                                                                                   | the sabotage above, which moves to the first row any that turn out to be reachable                                                                                       | each is written so that no line is left (a true invariant keeps an `expect` under its reason, the house form), or has its case                               |

The places that decide, by file (line at 4ef9eb67: what the branch answers):

- `bindings.rs` 96: a `*` import of a package that is no file binds nothing. 135: a submodule a `*` may bring that
  resolves to nothing is left out. 400: a `*` over a module whose `__all__` is not read is not known. 436: a name every
  module has is bound.
- `defined.rs` 594: what a module holds, where the module it comes from is not found, is not known.
- `imports.rs` 387, 392: a name given what `import_module` or `__import__` returns for a name not written out is no import.
- `judge.rs` 761: one way of running out, met twice, is one cause. 1446: an element two runs select is one element. 1886:
  a root given twice is one root.
- `modules.rs` 459, 541: a path met twice (an extension beside its source; a link) is one path. 757: a module imported by
  a file that is not read is not "off the path". 1285: a name of a module found, with no decline to say why. 1777: what is
  neither a file nor a namespace has no entries.
- `names/ways.rs` 446, 684: a held import, or a `*` import, that resolves to no module is passed over. 695: a `*` import of
  a namespace package binds no name. 819: a module that may be another than the one found is a gap, so a cause.
- `names/walk.rs` 331: a node of another kind leads nowhere.
- `own_path.rs` 109, 118: forms of `__import__("m").f(…)` that are no call of the names asked.
- `project.rs` 615: a folder that cannot be read may hold Python. 618: a folder a link leads back to is not entered twice.
  742: a link whose target is the folder itself is written `.`. 983: `project(ignore=…)` with a glob that does not read
  is refused. 1087: a parse that fails as a module is declined as not read. 99: an option of `project()` that nothing
  reads is refused.
- `resolve.rs` 406: an owner asked of a path with no real path. 737, 897: a package's folder that is a file, or nothing,
  holds no children.
- `variables.rs` 134: a base class in a module whose facts are not read is passed over.
- `plan.rs` 520: a rule's step given an option that is `project()`'s is refused. `targets.rs` 136: a target of no known
  kind is refused.

Of the row's own list of 2026-12-22: `project.rs`'s folder that cannot be read or is met twice is still among them, and
`bindings.rs` 94, 324 and 341 are the 96, 400 and 436 above; the others it named are covered or gone.

### H. Three checks that [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s rows wait for

Rows 1, 2 and 6 of its Enforcement table are `pending`, each for one mechanism that is not built ([plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md),
"Done", item 4, as the coordinator amended it on 2026-12-27).

| row | what                                                                                | why it waited                                                                                                                 | needs first                                                                                                                                      | proves                                                                                             |
| --- | ----------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------- |
| 1   | a check over the sources of `eess-py-native` that it spawns no process              | the row's other half runs in `py-tests`; this half was never built                                                            | nothing: the family's way is a `disallowed-methods` entry of `native/clippy.toml`, which the crate denies as a whole, or a test over its sources | red with a `std::process::Command` planted in the crate; the row is `gated`                        |
| 2   | a check over the same sources that the engine opens no configuration file by name   | the same                                                                                                                      | nothing; `pyvenv.cfg` is probed as a marker and never opened, which the check must tell apart                                                    | red with a read of `pyproject.toml` planted; the row is `gated`                                    |
| 6   | a recorded rule over a file nested too deeply: its decline is a cause, never a pass | the parse half runs; `native/conformance/cases/py-rules/declined` holds a syntax error and a codec, and no file of 100 levels | a fixture file, recorded by the oracle as every rule set is                                                                                      | the rule's verdict written by hand is red by a cause, and the engine's is that; the row is `gated` |

### I. The filters before a recorded `select()` (from [plan 1075](./completed/1075-eess-crossvalidates-own-rule-in-python.md)'s review)

| row | what                                                                                                                                                                                                                                                           | why it waited                                                                                               | needs first                                                                      | proves                                                                                        |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| 1   | Python's replay compares the chain before `select()` for the eight recorded plans that end in one (`scripts/api/replay-python.mjs`): Python writes and sends those filters, and no `select` step, so today the replay counts them apart, compared with nothing | found in the review of that plan's third piece; the filters are held by the rules written in both languages | the replay reading a recorded chain up to a step, which it has no way to say yet | the eight plans' filters equal the recorded ones, and the count of what is left apart is none |

## Known limits that are not work

The owner decided on 2026-12-27 that a false pass in a form met nowhere in the 314-project corpus is a
recorded limit of the first release: a Draft bug with its measurement, named in `docs/python.md`, and
not a row here. A limit becomes work when a project is found that writes the form.

## To decide before it is Ready

- **The split.** This is eight pieces of work, not one: a plan must close with one delivery, and group F
  could still be unrun when A is merged. Before anything here is Ready each group becomes a plan of its
  own (or, for A, its three bugs are built as bugs and need no plan), and this record is closed as
  done-otherwise by them. The groups are by relationship: A shares one spike and three files; B one
  kernel mechanism; C one runtime (`eess._functions`) and one decision; D one audit; E one seam change
  that its other two pull requests stand on; G one measurement and one crate's tests; H one ADR's table.
- **Whether `node` is promised** (group C; the owner's, asked on 2026-12-23).
- **The order of the groups.** Nothing above orders them; A is the one an adopter with a large project
  meets first.

## Test inventory

Each row's "proves" cell is its test, in the words of
[plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s row. What that plan asks of
every task holds here: red first through `rule.check()`, `eess check` or a recorded case; a sabotage row
for each branch that decides something; what Python does is decided by running Python.

## Out of scope

- Anything the first release needs: tasks 70, 73 and 92 of
  [plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) stay there.
- The wide comparison's venvs ([bug 1021](../bugs/1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md),
  [bug 1022](../bugs/1022-the-wide-comparison-of-rules-knows-not-whose-venvs-it-reads.md)): bugs of their own.
- New forms of source as written. A false pass is a bug, recorded and ranked as the section above says.
- The two combinations of a host and a dialect that have no builders, carried here as
  [plan 0686](./completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) had them when it closed, in its words; `check:api` reads
  them here (`NOT_YET`, `scripts/check-api.mjs`), for a closed plan is no home:
- **eess-ts's Python builders.** [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 asks for them, but they need eess-ts's
  syntax-only Python views and eess-ts's argument checks moved from TypeScript into the engine
  (clause 4) first; a project with TypeScript code has Node already. Section G describes eess-ts
  (tasks 75 and 78), so its Python builders are a plan of their own on this one, named in
  [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)'s row for clause 1 until it is written.
  **The argument checks, as measured by task 80** (its third part, which is that plan's): asked with the values
  TypeScript refuses at the call, the engine refuses six too (`areHtmlElements()` with no tag,
  `haveArgumentWithProperty()` with no name, `haveMaxExports(-1)`, an unknown kind, `workspace([])`,
  `crossLayer()` of one layer) and judges two: `areOfKind()` with no kind passes over `notExist()`
  ([bug 0867](../bugs/0867-a-kind-filter-with-no-kind-selects-nothing-and-passes.md)), and `expectEmpty()` with `expectNonEmpty()` is read as `expectEmpty()` (what the other dialects do of the two is [bug 0874](../bugs/0874-the-kernel-lets-the-last-of-two-contradictory-emptiness-declarations-win.md)). Not
  asked: `havePropertyNamed()` and its two kin, which want the type checker first, and
  `crossProject()`'s two checks. The gate `check:api` reads this entry (`NOT_YET`,
  `scripts/check-api.mjs`): when this plan closes, it fails until the plan that builds them is named.
- **eess-py's TypeScript builders** (`@nielspeter/eess-py`), which [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 also
  asks for: the TypeScript emitter of task 79 writes them from eess-py's description; packaging them
  for npm is a plan of its own after this one. That plan is [plan 1101](./1101-typescript-builders-generated-from-a-description.md), a
  Draft since 2026-12-28; this line stays the gate's home for them until that plan's first pull request moves it.

## Progress

- [x] A. Task 121: its two bugs and the facts' vectors, each measured: done by [plan 1070](./completed/1070-eess-py-does-its-work-once.md), 2026-12-28.
- [ ] B. Task 107's pull requests 3 and 4, and the second half of task 100.
- [ ] C. Tasks 109 and 106. Task 104a is built: [plan 1069](./completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), 2026-12-30. The owner's word on `node` is given
      (2026-12-28, [proposal 035](../proposals/035-py-whether-a-records-node-is-promised.md)): tasks 104b and 110 are Held, and
      109's second false green with them. Task 59 needed none of that and is built:
      [plan 1068](./completed/1068-eess-py-combines-an-authors-predicates.md).
- [ ] D. Tasks 99, 45 and 102.
- [x] E. done-otherwise — the rest of task 120, built and closed 2026-12-28 by [plan 1075](./completed/1075-eess-crossvalidates-own-rule-in-python.md).
- [ ] F. Task 74, in the form decided for it.
- [ ] G. The rest of task 70: the places no Rust test reaches, by sabotage first.
- [ ] H. The three checks of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s rows 1, 2 and 6.
- [ ] I. The filters before a recorded `select()`, compared in Python's replay.
