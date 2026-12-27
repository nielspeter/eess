# [Spike 1026](./1026-what-eess-pys-walks-of-what-is-left-out-cost-and-what-rests-on-them.md): what eess-py's walks of what is left out cost, and what rests on them

Run 2026-12-26, about two and a half hours, read at `eess-py` 008c5eeb, for task 107 of
[plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md). The task's row moved eess-ts's exhausted disk
walk into the kernel and said that eess-py's counts of what its walk leaves out are bounded the same way, running out a
finding and the project red once ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)). The
questions: what does eess-ts have and what would the kernel own; which walks of eess-py are unbounded and what do they cost on
a large tree; what does each feed; and is a red the right answer to running out.

**Answer: the walks are cheap until the tree left out is very large, and then they cost on every rule; and the two that run
for every project feed no verdict, so they are capped and say so, with no finding.** That is clause 6 of the ADR before its
clause 1. It was decided by the coordinator on this measurement (below), against the row as it stood. The other two walks,
which run when a name is not found, do feed three answers that code branches on, which this record found on a second
reading: a cap on them must answer on the uncertain side, and the pull request that caps them shows it first.

## What the family already does

1. **eess-ts bounds one walk and says so.** `ENTRY_BUDGET` is 500,000 directory entries
   (`native/crates/eess-ts-native/src/vacuity.rs:381`). The walk counts what it reads under each top-level folder before it
   checks the budget, and one that gave up knows nothing else and names what consumed it. `Ground::walk_exhausted`
   (`native/crates/eess-ts-native/src/vacuity.rs:742`) makes the finding only for a rule that asserts absence and whose
   selector the disk would decide; its rule and id are `eess-ts: disk walk`
   (`native/crates/eess-ts-native/src/eval/judge.rs:1129`) and its element the walk's root.
2. **It never counts what a project does not own.** Thirty names are pruned before an entry is spent
   (`native/crates/eess-ts-native/src/vacuity.rs:349`): `node_modules`, `.git`, and build and cache output. So its budget is
   reached only by output a project can move.
3. **One failure is one report.** The kernel's `dedupe.rs` takes two unsuppressable findings for one when file, rule id,
   element, line, message and suggestion are equal. eess-ts's message names the walk and never the rule; only `because`
   names the rule, and it is not in that identity (clause 3 of the ADR).
4. **The kernel had no budget.** `file_walk.rs` walks without one; `bounded.rs` bounds what a handle keeps, not a walk.

## eess-py's walks, and what each feeds

In `native/crates/eess-py-native/src`. Every listing goes through eess-py's read, which keeps it and puts the folder in the
read's fingerprint.

| #   | walk                                                    | where                                                     | when                                    | bounded by                                                                                       | feeds                                                                                                                                               |
| --- | ------------------------------------------------------- | --------------------------------------------------------- | --------------------------------------- | ------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | the project's own                                       | `load`                                                    | each read                               | the project; folders left out are not entered                                                    | everything                                                                                                                                          |
| 2   | `python_files_in` of each folder left out, and a link's | `native/crates/eess-py-native/src/project.rs:334`, `:676` | each read, always                       | nothing: every folder of every venv, `node_modules` and `.git`                                   | the count in one note: whether the folder is said at all (`native/crates/eess-py-native/src/judge/rests.rs:25`), and its number                     |
| 3   | `python_files_under`                                    | `native/crates/eess-py-native/src/globs.rs:210`           | each dead glob, each folder left out    | nothing; it lists every path each time                                                           | the words of the dead-glob finding, and of a target that names no file (`native/crates/eess-py-native/src/globs.rs:156`)                            |
| 4   | `python_files_not_kept`                                 | `native/crates/eess-py-native/src/project.rs:413`         | once per read, when a name is asked for | hidden folders and `__pycache__` only; venvs, `node_modules` and version control are passed over | hints, and two answers that code branches on: `native/crates/eess-py-native/src/modules.rs:759`, `native/crates/eess-py-native/src/modules.rs:1364` |
| 5   | `each_bearer_under`                                     | `native/crates/eess-py-native/src/project.rs:599`         | the same                                | the same                                                                                         | hints, and whether all of it was read: `native/crates/eess-py-native/src/modules.rs:1584`                                                           |

- **Walks 2 and 3 feed words only**, by reading: nothing but the note reads a count, and the diagnosis is a text. Not proven
  by a test: the pull request that caps them breaks each to find nothing first, and no recorded verdict may move.
- **Walks 4 and 5 feed more than hints.** `files_not_kept().is_empty()` is part of whether every file was read for the
  names a module is called by, an unread file that would bear a name is asked for in a condition, and `bearers` hands back
  whether every folder could be read. The design note this record was made from said "hints" of both; that was a reading
  of their names, not of their callers. Whether a verdict turns on any of the three is for the sabotage of their own pull
  request.
- **The one instrument of eess-py that already runs out and decides** is the names walk's `MOST_GOALS`
  (`native/crates/eess-py-native/src/names/sought.rs:50`). Running out is a cause and never a pass
  (`native/crates/eess-py-native/src/judge.rs:746`), but the cause's element is the rule's id, so three rules that ran out
  are three findings: clause 1 holds, clause 3 does not.

## Method

A release build of a harness that sends one rule (`functions(…).should().haveTypeHints()`, with zero, one or three
`resideIn` globs that match nothing) through `judge::rule_request`, and prints the time and the peak resident memory
(`VmHWM`); and a second mode that times walks 2 and 3 alone through eess-py's read, then what the read keeps and one check
that it still holds. Pinned to four cores. The machine's load was about 20 from other work, so the wall time of a whole rule
was noise; user time and the timings of the walks alone repeated.

The trees: the largest project of the corpus (6,564 Python files, 7,882 entries), as it is; with a real venv copied in as
`.venv` (14,022 entries, 3,905 `.py`); with a real `node_modules` copied in as well (27,483 entries); and one Python file
beside 20 hard-linked copies of that `node_modules` (549,680 entries in 50,441 folders), which is over eess-ts's budget.

## Measured

One rule over the largest project of the corpus:

| tree                             | entries left out | user time | peak memory |
| -------------------------------- | ---------------- | --------- | ----------- |
| as it is                         | about 10         | 11.4 s    | 1,733 MB    |
| with the venv                    | 14,022           | 11.4 s    | 1,740 MB    |
| with the venv and `node_modules` | 41,505           | 11.3 s    | 1,752 MB    |

The read and the parse of the project's own files is the whole cost. The walks alone, on the third tree: the count 50 to
820 ms (the high figure is the first, cold run), one dead glob's walk 55 to 340 ms, 8.3 MB kept for 4,153 folders listed,
and one check that the read holds 20 to 65 ms.

One Python file beside 549,680 entries left out:

| rule             | time   | peak memory |
| ---------------- | ------ | ----------- |
| no dead glob     | 1.27 s | 219 MB      |
| one dead glob    | 2.61 s | 269 MB      |
| three dead globs | 4.99 s | 276 MB      |

The walks alone: the count 1.1 to 1.4 s, each dead glob's walk 1.2 to 1.7 s (it lists 499,040 paths every time), about
100 MB kept, and each later check that the read holds 100 to 230 ms. A handle that keeps the project pays that check once
for each rule; one that does not pays the whole 1.3 s for each.

## The two designs, and the decision

**A, as the row said: one budget, and running out is one red.** Walks 2 and 3 share a budget for a read; over it, each
rule's receipt carries one unsuppressable finding that the command folds to one. It is clause 1 of the ADR to the letter. But
it makes a project red for the size of a folder it does not own and that no rule asked about, where eess-ts, by its pruning,
does not; and the remedy eess-ts gives ("delete or relocate") is none a Python author can take for a venv.

**B, bounded by the question (clause 6).** The count stops at a cap and the note says "more than N"; the dead-glob walk
stops at its first match; neither is a finding. The note stays honest about what it does not know (clause 7).

**Decided: B for walks 2 and 3** (the coordinator, 2026-12-26, on the measurement above): no verdict rests on them, so the
instrument limits what is known and says so, and no project goes red for the size of a `node_modules` or a venv it does not
own. If the sabotage shows that a verdict does rest on one, B is wrong for that walk and the work stops there.

**Walks 4 and 5 are not decided by that.** They feed answers that code branches on. A cap on them is sound only if a walk
that stopped answers "not every file was read" and "not all of it could be read", the uncertain side, which is what a folder
that cannot be read answers today. Their pull request shows by sabotage what turns on those answers before it caps anything.

## The sabotage of walks 2 and 3 (added 2026-12-26)

Each walk broken to find nothing, then eess-py's unit tests, its recorded rule cases against the reference evaluator and
its verdicts written by hand, on `eess-py` cf772243 with the kernel's budget beside it.

| broken to find nothing      | recorded cases that differ | what differs                                                                                                               | verdicts that move |
| --------------------------- | -------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| the count (walk 2)          | 1,980 of 5,728             | the number in `leftOut`, in all 1,980; in 4 of them also the words of the kernel's finding of a source that loaded nothing | none               |
| the dead-glob walk (walk 3) | 24                         | the words of a dead glob's finding (12) and of a target that names no file (12)                                            | none               |

Of the 3,732 verdicts written by hand, 280 differ under the first, each in a count only: none in whether the rule is red or
by what kind of finding. So on `eess-py` as it is, no verdict rests on either walk, as read.

**That does not hold once `not_exist()` is in.** The same break of walk 3 on the branch that brings it
(`eess-py-conditions` at 9f5814a0, in review) moves four recorded verdicts from red to green: the case "an absence over a
glob of what the walk leaves out", under each of the four Pythons. There a dead glob is at fault, and the rule of absence
red, where the glob matches Python in a folder left out; with the walk finding nothing the glob reads as a name of what is
not there, which is what the rule asserts. A walk that stopped at a cap before its match would answer the same: a pass by
running out, which clause 1 of the ADR forbids. So design B is wrong for walk 3 as decided, from the day that branch
merges; it stands for walk 2.

**Decided for walk 3** (the coordinator, 2026-12-26, on the table above): clause 1 of the ADR holds for this walk, because
a verdict does rest on it.

1. It is bounded by the question first: a folder left out is walked only where the glob could match under it
   (`globs::may_match_under`), so a glob of the project's own folders never walks a venv or `node_modules`.
2. It stops at its first match.
3. A walk that gives up before any match answers the uncertain side, by the route a selector at fault already takes: the
   glob is at fault, and says that it may match files in a folder that was not read past the cap. A rule of absence is then
   red, never green by running out. It is not a finding of a fixed identity: after step 1 the failure is that rule's own,
   and its remedy, narrowing the glob, is one the author can take.

Owed where it is built: the case of absence red where the walk gives up (a fixture with a folder left out past the cap),
the four verdicts of the table's third row unchanged, and a sabotage row that takes the uncertain answer out and turns
that test from green to red.

## As built (added 2026-12-26)

- **Two bounds, not one cap.** The count is read up to 100,000 entries of a folder left out: about a quarter of a second
  and 18 MB by the measurement above, which counts nearly every venv and stops at a tree of generated output. The
  dead-glob walk is read up to 500,000, eess-ts's budget for its own walk, because a verdict rests on it and a bound that an
  ordinary venv passes would red an ordinary rule of absence written with a leading `**`.
- **The walk does not stop at its first match.** Within its bound it counts, as before, so its words and every recorded
  answer are unchanged; the bound makes it finite. This differs from step 2 as decided, and is said in the plan's entry.
- **A walk that gave up answers whatever it had found:** the glob is at fault because the folder was not read, even where
  a match was already seen, so that the answer does not turn on the order a folder is listed in.

## What its review found (added 2026-12-27)

The question that bounds the dead-glob walk, whether the glob could match under the folder, was answered by a reading
of the glob's text that was narrower than the glob's reader: a `**` joined to a dot crosses folders (`**.gen.py`), the
reading took it for a name, the walk was skipped, and a rule of absence that was red went green. A bound by the question
is only as sound as the question's answer, so that answer is now held against the reader by a test, in the engine and in
the reference evaluator, and a name that holds `**` is taken to reach anywhere.

A second look found the same mistake in another place (an escaped `/`, a class that holds one), and the gate was
narrowed to the globs it can read as the reader does: names of letters, `*` and `?` parted by `/`. That was its limit: with
one more miss it was to be taken out.

**The gate was tried and taken out (2026-12-27).** A third look found the miss: a `|` that no group holds
(`legacy/**|app/**`), which the reader takes as "this glob or that one" and the gate read as part of a name. Step 1 of
the decision above is therefore not built: every dead glob walks every folder left out up to its bound, as before this
work but bounded, and a walk that gives up still answers the uncertain side (step 3). The measured cost is the tables'
above: 1.2 to 1.7 s for each dead glob beside a folder of 549,680 entries, and nothing measurable beside an ordinary venv
and `node_modules` (41,505 entries). Past the bound, narrowing the glob no longer clears the finding. A rule about what
code does has a remedy: select by a glob that matches files eess-py reads, which is not looked for in what is left out,
and narrow it by a filter that is no path. A rule about a path that must stay gone has none yet, for every `reside_in` is
diagnosed on its own: it is red for as long as the folder holds that many entries, and the finding says so. What the gate saved, its three
corrections and how it must be built if it comes back are
[bug 1055](../bugs/1055-a-dead-glob-walks-every-folder-left-out-whatever-it-names.md). The comparison its tests forced
also showed that the reference evaluator's glob reader is not the engine's on three shapes, none of them in a recorded
rule: [bug 1056](../bugs/1056-the-reference-evaluators-glob-reader-differs-from-the-engines-on-three-shapes.md).

## What the kernel owns, and the order

- The kernel: a `Budget` (what may still be read, counted for each consumer before it is checked) and an `Exhaustion` (what
  the instrument was run over, the budget, the consumers largest first); then a marked walk within a budget, and the
  finding's fixed identity for a dialect whose instrument does decide. eess-ts keeps its walk, the size of its budget, who is
  blamed and every sentence.
- Five pull requests, each a day or less: the move of `Budget` and `Exhaustion`, with eess-ts's walk spending the kernel's;
  the kernel's walk within a budget and the identity; walks 2 and 3 capped, after their sabotage; walks 4 and 5, after
  theirs; `MOST_GOALS` on the kernel's identity, one finding for a project.

## Left out, each with its home

- The row's other five clauses (a cycle's causes gathered once, the graphs built once, lookups shared across runs, a
  cycle's way shortened, the project parsed once for each rule) are task 121 of the plan, a spike first. The 1.7 GB peak
  above is where it starts.
- A budget on the project's own walk: it is bounded by what the user asked to judge, and nothing measured asks for one.
- eess-ts's walk moved onto the kernel's: it would change the order and the pruning that its recorded answers hold.
- eess-ts's depth-capped selection ([bug 0370](../bugs/0370-a-depth-capped-selection-narrows-silently.md)), the ADR's own
  open row: not eess-py's.

## Not measured

A slow disk or a cold cache, where a listing costs far more than here. The cap's value: it is set from the corpus in the
pull request that adds it (clause 5). Whether a verdict turns on walks 4 and 5.

## Artefacts (outside the repository)

The harness was an example of eess-py-native that was never committed; the trees were copies and are deleted.
