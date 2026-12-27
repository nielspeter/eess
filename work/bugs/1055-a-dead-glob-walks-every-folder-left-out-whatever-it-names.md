# Bug 1055: a dead glob walks every folder left out, whatever it names

## Status

- **State:** Draft. Built three times and taken out; how it must be built if it comes back is below, not designed further.
- **Severity:** Medium. Never a pass that should fail: a rule is red where it could be green, and a run is slower than it could be. But one kind of rule is red with nothing its author can write to clear it: a rule about a path that must stay gone (`reside_in("app/**/legacy.py")` … `not_exist()`). It needs a folder the walk leaves out that holds more than 500,000 entries (a very large `node_modules`, a tree of generated output).
- **Origin:** review · the three enforcement reviews of the second pull request of task 107 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) (pull request 467), 2026-12-27
- **Reported:** 2026-12-27

## Symptom

A glob that matches no Python file the walk kept is looked for in every folder the walk leaves out, to say what it does
match (`globs::why_dead`). The glob's own text does not narrow that: `app/**/legacy.py` is looked for in `node_modules`
and in a venv too, though it can match nothing there.

- **In time:** 1.2 to 1.7 s for each dead glob beside a folder of 549,680 entries, and nothing measurable beside an
  ordinary venv and `node_modules` (41,505 entries), as
  [spike 1026](../spikes/1026-what-eess-pys-walks-of-what-is-left-out-cost-and-what-rests-on-them.md) measured it.
- **In verdicts:** beside a folder left out that holds more than 500,000 entries the walk gives up, and a walk that gives
  up answers that the glob is at fault
  ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) clause 1). So
  `modules(p).that().reside_in("app/**/legacy.py").should().not_exist()` is red there, "it may match files in
  `node_modules` … so it was not read", where the folder holds nothing the glob could match.
- **The case with no remedy:** a rule about a path that must stay gone, which is what a glob that matches no file read
  usually is. Every `reside_in` of a rule is diagnosed on its own, so `reside_in("app/**").reside_in("app/**/legacy.py")`
  is red by the second glob, and as `do_not_reside_in` a glob that matches nothing is a dead exclusion, a finding of its
  own. The rule is red for as long as the folder holds that many entries, and the finding says so. A rule about what
  code does has a remedy, which the finding names: select by a glob that matches files eess-py reads (`app/**`), which
  is not looked for in what is left out, and narrow by a filter that is no path (`catch_broadly()`, a call).

## What was built, and why it came out

A gate before the walk: `globs::may_match_under(glob, folder)`, the function that already answers for a folder that
cannot be listed, asked of each folder left out, the walk skipped where it said no. It saved both costs above for a glob
that begins with a folder of the project. It was wrong three times, each time the same way: a reading of the glob's text,
written by hand, that was narrower than the glob's reader, so that a walk the reader needed was skipped and a rule of
absence that was red went green.

1. **Two stars joined to a dot** (`**.gen.py`, which the reader lets cross folders, picomatch's fast path). The gate took a
   name of the glob for a folder's name unless it was `**` alone. Corrected: a name that holds `**` may match anywhere.
2. **A `/` that parts no name** (`app\/b/c.py`, `app[/]b/c.py`). The gate parted the glob at every `/`; the reader does
   not part it at an escaped one or at one a class holds. Corrected: a glob that holds a backslash, a `[`, a `{`, a `(`
   or a `!` is not judged, and may match.
3. **A `|` that no group holds** (`legacy/**|app/**`, `zzz|app/b/c.py`). The reader takes it as "this glob or that
   one"; the gate's first name was `legacy`, so it said no. Not corrected: the gate was taken out.

Why the second correction did not prevent the third: its sentence described what a glob may hold for the gate to judge
it ("every name is letters, `*` and `?`"), and its code was a list of five characters that it does not judge, with every
other character taken for a letter. The reader has more characters that are not themselves than anyone had named.

What did hold, over 8,558 globs of the plain alphabet each asked of a tree and of its twin with the folder left out (the
third review): a trailing `/` and `//`, an empty name, a leading `/`, `.` and `..` as names, `./` and `././`, `***`
alone and joined, `**` joined before and after a name, `*` and `?` against a name that starts with a dot, letter case,
`?` against a letter outside ASCII, a space and a `+` in a folder's name, and `^`, `$`, `]`, `)`, `}`, `,`, `@`, `~`,
`#` as characters of a name. Every one of the 116 misses held a `|`.

The gate's last form, its two tests (the engine's and the reference evaluator's) and the file of shapes both read are in
the history of that pull request, at its commit 2ccdd91b.

## Fix (not designed; how it must be built if it comes back)

The reviewer's sentence: an allowed list. The gate judges a glob only where every character of it is a letter, a digit,
`_`, `-`, `.`, `*`, `?` or `/`; any other character answers "may". And it is held against the reader by a generated test
over the reader's whole alphabet, `|` included: every character the reader gives a meaning, alone and joined, against
paths under a folder, and wherever the gate says no the reader matches no path there. A list of shapes someone thought
of is what failed three times.

The function has two older callers, which ask it of a folder that cannot be listed (`may_match_unread`, `admit_under`),
with the reading that was wrong three times: where it says that a glob cannot match there, a dead glob is diagnosed as a
path that is not there. No way to reach that from a rule is known (the Python builder refuses a project with such a
folder before the engine is asked). The rebuild covers those callers too.

Such a gate would still answer "may" for a brace, a group and a glob of fixed depth, which is
[bug 1052](1052-a-glob-of-a-brace-or-a-group-of-folders-is-looked-for-in-every-folder-left-out.md).

## Verification

- [ ] When fixed: beside a folder left out past the bound, a rule of absence over `app/**/legacy.py` is green and over `**/legacy.py`, `**.gen.py`, `app\/b/c.py`, `app[/]b/c.py` and `legacy/**|app/**` red where the folder left out is `app`; and the generated test is red with any one character moved from "may" to the allowed list that the reader does not read as itself.
