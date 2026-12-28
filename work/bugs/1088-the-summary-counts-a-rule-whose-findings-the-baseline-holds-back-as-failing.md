# Bug 1088: the summary counts a rule whose findings the baseline holds back as failing

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project; the cause read at the release's sources. No red test written.
- **Severity:** Low. Words only: the exit code and the findings shown are right. The first line a reader sees names more failing rules than the report shows, in the one run where they look for what broke.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28 ("3 of 13 rules failing · 1 violation", with one planted import: its figures); verified here on an invented project
- **Reported:** 2026-12-28
- **Scope:** the kernel's command, so `eess check --baseline` and, by reading, `eess-ts check --baseline`; eess-ts was not run here.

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

The failing rules are counted before the baseline is asked. Each rule's receipt is gated as its rule file is read, and
a rule with any finding adds one to `failed_rules` (`Check::found`,
`native/crates/eess-kernel-native/src/cli.rs:180`). The baseline takes its findings out afterwards, over the whole run
(`Check::finish`, `native/crates/eess-kernel-native/src/cli.rs:188`; `filter_new` at
`native/crates/eess-kernel-native/src/cli.rs:190`), and the count is not made again. A green run hides it, for the line
of a run with no errors left writes "0 failing" and does not read the count.

By reading, the same holds for the diff's filter of `eess-ts check`, which is applied in the same place.

## Fix

Not built; the direction only. The number of failing rules is the number of rules with an error among the findings
left after the filters, as the violations beside it are. A finding of a rule file itself still counts one, as it does
today ([bug 0200](./0200-a-failing-rule-file-reports-one-of-zero-rules.md) is that count's other oddity).

## Verification

- [ ] Red test written first: the run above says "1 of 3 rules failing · 1 violation · 2 held back by the baseline"; red today.
- [ ] `eess-ts check --baseline` is run for the same and says the same, or its difference is recorded.

Deferred: none
