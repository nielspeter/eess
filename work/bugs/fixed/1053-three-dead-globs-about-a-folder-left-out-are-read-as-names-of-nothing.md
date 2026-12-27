# Bug 1053: three dead globs about a folder left out are read as names of what is not there

## Status

- **State:** Fixed — 2026-12-27, on the branch `eess-py-left-out-faults`: the first two of its three. The folder's fault and the separator's are asked of the files that the bounded walk of each folder left out lists, as of the kept ones. The third, a link named through a wildcard, is not built and is [bug 1057](../1057-a-link-named-through-a-wildcard-is-read-as-a-name-of-what-is-not-there.md): no question to the glob's reader answers it without listing what lies behind the link.
- **Severity:** Medium: each is a rule of absence that is green where its glob is about Python the walk leaves out, which is the pass that the selector fault exists to stop. Older than task 107: the three paths of `why_dead` are the same lines before its pull requests.
- **Origin:** review · the enforcement review of the second pull request of task 107 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its first small finding, 2026-12-27
- **Reported:** 2026-12-27 · **Fixed:** 2026-12-27

## Symptom

A rule of absence, `….that().reside_in(glob).….should().not_exist()`, passes with `declaredEmpty: true` where the glob is
about a folder the walk leaves out that holds Python, and where the same glob written rightly is the selector fault. None
is a false pass about code that is judged, for what lies there is never judged: each is a selector that eess-py holds the
evidence against and does not use. Measured by the second look of that review, on the head of the pull request (a venv
`env` with a handler in `env/lib/site.py`, a link `link` to it), ranked by how often an author writes the shape:

| rank | shape                                  | green                                         | its red twin                                     | why it is not seen                                                      |
| ---- | -------------------------------------- | --------------------------------------------- | ------------------------------------------------ | ----------------------------------------------------------------------- |
| 1    | a folder left out, named without `/**` | `env`, `env/`, `env/lib`, `node_modules`      | `env/**`; and `app/domain` for a kept folder     | "it names a folder" is asked of the folders of kept files only          |
| 2    | a folder left out, written with `\`    | `env\lib\**`, `env\**`, `node_modules\p\y.py` | `env/lib/**`; and `app\domain\**` for kept files | the separator fault is asked of kept files only                         |
| 3    | a link, named through a wildcard       | `l*/**`, `lin?/**`                            | `link/**` and `link`                             | a link is the fault only where the glob begins with its name as written |

The first is the family's folder fault and the commonest mistake (`reside_in("node_modules")`); the second is the reading
that kept files already get; the third needs a link and a wildcard at once. They are next after that pull request, as one:
the folder, separator and link questions asked of what the walk left out as of what it kept.

## Root cause (by reading)

`globs::why_dead` asks three of its faults of what the walk kept, and names a link by comparing texts. A glob that would
be at fault for a kept folder is a name of what is not there for one left out.

## Fix

In `globs::why_dead`, for each folder left out, after the glob itself is asked of the files its bounded walk lists:

- **The folder's fault** is the kept files' own question, asked of those files: whether the glob's text, without one
  leading `./` and a trailing `/`, is the path of a folder that holds Python there. It is no reading of the text as a
  glob, so `*` is not taken for a folder's name. The finding: "it names a folder, and a glob matches files: the folder
  holds 1 Python file, in `env`, which the walk leaves out (a venv: it holds pyvenv.cfg): the rule is about a folder
  that eess-py does not read, so nothing can be said of what it holds: write the rule about the project's own folders".
- **A folder that holds kept files is asked first**, and keeps the finding it had, with what to write ("write
  'app/\*\*'"), whatever lies left out below it: a `node_modules` under `app` is not what `reside_in("app")` named (the
  review of the pull request, which also found `./env` green: the one leading `./` is taken off for both questions).
- **The separator's fault** gives the glob with its `\` written as `/` (the kernel's `backslashes_as_separators`, as
  for kept files) to the glob's reader over those files: "a `\` is an escape in a glob, not a path separator:
  `'env/lib/**'` matches 1 Python file in `env`, which the walk leaves out: …".
- Past the walk's bound nothing of the folder was read, so neither is said: the walk's own uncertain answer stands, and
  the rule is red by it.

The reference evaluator asks the same two. A glob with both mistakes at once (`env\lib`) is still read as a name of what
is not there, as `app\domain` is for a kept folder: neither fault is asked of the other's rewriting. That is a row of
[bug 1043](../1043-a-glob-written-almost-right-passes-a-rule-of-absence-in-eess-py.md) now.

**The link is not built.** The reader asked of the link's own name answers wrongly both ways: `link/lib/**`, which the
comparison of texts catches today, does not match `link`; and `l*/**` does not match it either, for after a name that
ends in a star the reader lets `/**` match nothing less than a name. What the glob matches behind a link is known only
by listing what lies there, a new walk of a link's target on which a verdict would rest. That is a design, and [bug 1057](../1057-a-link-named-through-a-wildcard-is-read-as-a-name-of-what-is-not-there.md).

## Verification

- [x] The first two rows are red with a finding that names the folder: `a_folder_left_out_named_as_a_folder_or_with_backslashes_is_at_fault` (`native/crates/eess-py-native/tests/rests.rs`), seven globs, each beside a twin of what is truly not there that is green, `./env`, a kept folder with a folder left out below it, and past the bound the walk's answer.
- [x] Red first through `.check()`: `test_a_rule_of_absence_about_a_folder_left_out_is_red_however_the_folder_is_written` (`packages/py/tests/test_dead_globs.py`), seven of seven "DID NOT RAISE" on a wheel of the tree before the fix, the six twins green before and after; `./env` and the kept folder were added after the review.
- [x] Recorded: nine rules in the set `absence`, on four Pythons (`env`, `env/lib`, `env\lib\**`, `./env` red by the folder left out; `./app/domain` red with what to write; `legacy`, `env/legacy`, `env\legacy\**`, `./legacy` green), and two in `bounds`, whose fixture gains a hidden folder below `app` (`app` red with "write", `app/.gen` red by the folder left out), the engine answering each as the evaluator. No other recorded verdict moved; every answer of `bounds` names the new folder among what the walk leaves out.
- [x] Six sabotage rows (`left out: …`): two that take a fault out, two that say it of every folder, one that asks the folder left out before the kept files, one that compares the text after `./` as written.
- [x] The third row: deferred to [bug 1057](../1057-a-link-named-through-a-wildcard-is-read-as-a-name-of-what-is-not-there.md).
