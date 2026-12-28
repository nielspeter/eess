# Bug 1088: the summary counts a rule whose findings the baseline holds back as failing

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-what-a-run-says`. Reproduced first on eess-py 1.0.0 as released (from PyPI, Python 3.13), on the invented project below; the test through `python -m eess` red on that release, green on a wheel of the branch. `eess-ts check --baseline` said the same and is mended by the same change.
- **Severity:** Low. Words only: the exit code and the findings shown are right. The first line a reader sees names more failing rules than the report shows, in the one run where they look for what broke.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28 ("3 of 13 rules failing · 1 violation", with one planted import: its figures); verified here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28
- **Scope:** the kernel's command, so `eess check --baseline` and `eess-ts check --baseline`, which was run for the fix (Verification).

## Symptom

Three rules. Two have one old finding each, both in a baseline. Then one new finding of the third:

```
$ eess baseline rules.py --output baseline.json
Baseline created: 2 entries accepted (no previous baseline).
$ eess check rules.py --baseline baseline.json
✓ eess — 3 rules across 1 file · 0 failing · 2 held back by the baseline
$ printf 'import sqlite3\n' > lending/shelf.py
$ eess check rules.py --baseline baseline.json
  Rule: lending/one-driver — modules that reside in 'lending/**' should not import modules named 'sqlite3'
✗ eess — 3 rules across 1 file · 3 of 3 rules failing · 1 violation · 2 held back by the baseline
```

One rule has a finding that is left. The line says three, of the two rules it called "0 failing" a run earlier.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
mkdir lending
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
: > lending/__init__.py
printf 'import os\n\nHOME = os.environ["HOME"]\n' > lending/desk.py
printf 'import os\n\nBRANCH = os.getenv("BRANCH")\nprint(BRANCH)\n' > lending/loans.py
printf 'SHELF = None\n' > lending/shelf.py
cat > rules.py <<'EOF'
from eess_py import calls, modules, modules_named, project, references

p = project(".")
RULES = [
    references(p).that().reside_in("lending/**").and_().do_not_reside_in("lending/desk.py")
    .should().not_read("os.environ", "os.getenv")
    .rule(id="lending/one-desk", because="settings are read in one place"),
    calls(p).that().reside_in("lending/**").should().not_call("print")
    .rule(id="lending/no-print", because="print() is not our log"),
    modules(p).that().reside_in("lending/**").should().not_import(modules_named("sqlite3"))
    .rule(id="lending/one-driver", because="one module owns the database"),
]
EOF
.venv/bin/eess baseline rules.py --output baseline.json
.venv/bin/eess check rules.py --baseline baseline.json --format terminal     # 0 failing · 2 held back
printf 'import sqlite3\n' > lending/shelf.py
.venv/bin/eess check rules.py --baseline baseline.json --format terminal     # 3 of 3 rules failing · 1 violation
```

## Root cause

The pointers are to the code as fixed; the sentences say what it did before.

The failing rules were counted before the baseline is asked. Each rule's receipt is gated as its rule file is read, and
a rule with any finding adds one to `failed_rules` (`Check::found`,
`native/crates/eess-kernel-native/src/cli.rs:190`). The baseline takes its findings out afterwards, over the whole run
(`Check::finish`, `native/crates/eess-kernel-native/src/cli.rs:197`; `filter_new` at
`native/crates/eess-kernel-native/src/cli.rs:199`), and the count was not made again. A green run hid it, for the line
of a run with no errors left writes "0 failing" and does not read the count.

The same held for the diff's filter of `eess-ts check`, which is applied in the same place.

## Fix

The run's end counts again where a filter ran (`finish_run`, `native/crates/eess-kernel-native/src/cli.rs:304`): a rule that
had a finding before the filters and has none after them is not failing, and is taken off the count
(`native/crates/eess-kernel-native/src/cli.rs:388`). The line's three numbers are then of one list, the findings left:
its mark and the exit code from the errors among them, the violations their count, and the failing rules the rules
that still have one.

A filter hands findings back and not which rule each was of (eess-ts's own baseline is called back in TypeScript), so
a rule's findings are found again by what they say: the rule, the element, the file, the line and the message
(`told_by`, `native/crates/eess-kernel-native/src/cli.rs:448`). Each rule's place among the run's findings is kept as they
are collected (`native/crates/eess-kernel-native/src/cli.rs:190`).

What the line reads for:

| the run                        | the line                                                                                            |
| ------------------------------ | --------------------------------------------------------------------------------------------------- |
| no baseline: nothing held back | `✗ eess — 3 rules across 1 file · 2 of 3 rules failing · 2 violations`                              |
| some held back, and none new   | `✓ eess — 3 rules across 1 file · 0 failing · 2 held back by the baseline`                          |
| some held back, and one new    | `✗ eess — 3 rules across 1 file · 1 of 3 rules failing · 1 violation · 2 held back by the baseline` |
| the last, by `eess-ts check`   | `✗ eess-ts — 3 rules across 1 file · 1 of 3 rules failing · 1 violation`                            |

One line more, and what it means: `✗ eess-ts — 2 rules across 1 file · 0 of 2 rules failing · 1 violation`. The mark and
the exit code are of the errors left, and the one left is no rule's: the run's own finding, which no filter takes (a
baseline's of itself). It is met where a baseline or `--changed` takes every finding of every rule and such a finding
stands beside them. The words are kept: "0 of 2 rules failing" is true of the rules, "1 violation" is true of the
run, and the finding printed above the line says whose it is. A line that counted the run's own finding as a rule
would say a rule fails that has nothing left. Pinned by the kernel's test below.

Decided, and why:

- **Counted again only where a filter ran.** With no baseline and no `--changed` the count is the one it was, by
  construction, so no line of a run without them moves, eess-ts's recorded ones among them.
- **A rule is failing while it has any finding left**, an error or a warning, as before the filters: the count's
  meaning does not change, only when it is taken.
- **A rule file that failed to load, or holds no rule, still counts one**, as it does today
  ([bug 0200](../0200-a-failing-rule-file-reports-one-of-zero-rules.md) is that count's other oddity): what it says no
  filter may take.
- **eess-mermaid's line is another** (`Reporting`, which reports each rule as it goes and takes no baseline) and does
  not change.

## Verification

- [x] Red test written first: the run above says "1 of 3 rules failing · 1 violation · 2 held back by the baseline"; red on eess-py 1.0.0 as released, where it said "3 of 3" (`packages/py/tests/test_baseline.py`, `test_the_summary_counts_as_failing_only_a_rule_with_a_finding_left`), green on a wheel of the branch. The kernel's `a_rule_whose_every_finding_a_filter_took_is_not_counted_as_failing` pins each line of the table, a rule with one of two findings held back, a rule file that failed, and the diff's filter; with the count taken before the filters again it is red.
- [x] `eess-ts check --baseline` is run for the same and says the same, or its difference is recorded: run through `runCheck` on the library of before the change, it said `✗ eess-ts — 3 rules across 1 file · 3 of 3 rules failing · 1 violation`, and says `1 of 3` on the branch's (`packages/ts/tests/cli/what-a-run-says.test.ts`, which pins the three lines for eess-ts). One recorded answer of eess-ts's moves, and no other: `changed-base-work · terminal` of `native/conformance/cases/eess-ts-cli/decided.json`, a run with `--changed` whose diff takes all 63 findings of three of its four rules, said `4 of 4 rules failing · 2 violations` and says `1 of 4`. It was a decided answer already; its entry names this bug and keeps what the earlier record decided of the rest. The other 239 recorded commands and 82 comparisons of eess-ts's command line are as they were.

Deferred: none
