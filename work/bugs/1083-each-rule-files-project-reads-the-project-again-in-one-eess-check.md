# Bug 1083: each rule file's `project()` reads the project again in one `eess check`

## Status

- **State:** Draft. Measured on eess-py 1.0.0 as released (from PyPI, Python 3.13), on a generated project; the code read at the release's sources. No test written.
- **Severity:** Medium: a cost, never a verdict. Two rule files cost twice one: 2.1 s for two rules in one file, 4.2 s for the same two rules in two files, on a generated project of 3,001 files. Nothing a rule file can write avoids it under `eess check`.
- **Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28 (its two rule files, one for the rules that hold and one for those behind a baseline, cost 2.5 s where one cost 1.24 s); measured here on a generated project
- **Reported:** 2026-12-28

## Symptom

A project of one package of 3,000 generated modules (40 functions each, 8.2 MB of source) and its `__init__.py`. The same
two import rules, written three ways, each run of `eess check` timed with `/usr/bin/time`, on files at rest:

| the rule files                                                                  | wall, two runs | peak memory |
| ------------------------------------------------------------------------------- | -------------- | ----------- |
| `one.py`: both rules, one `p = project(".")`                                    | 2.8 s, 2.1 s   | 893 MB      |
| `first.py second.py`: a rule each, each with its own `p = project(".")`         | 4.9 s, 4.2 s   | 934 MB      |
| `third.py fourth.py`: a rule each, each `from shared_project import p`, one `p` | 4.4 s, 4.0 s   | 934 MB      |

Measured a second time with the commands below as written, on a machine busy with other work: 6.8 s and 7.0 s for
`one.py`, 10.8 s and 12.8 s for the first pair, 13.7 s and 10.7 s for the second; the peaks were the same three figures.

The second rule of one file costs next to nothing. The second rule file costs as much as the first. The third row is
what an author would write to share the read, and it shares nothing.

The reason to have two rule files is the one `docs/python.md` gives: "keep a rule that is being adopted in a rule file of
its own, run by `eess check --baseline`, until it holds".

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
printf '[project]\nname = "big"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
mkdir pkg && python3 - <<'PY'
import pathlib
p = pathlib.Path("pkg"); (p / "__init__.py").write_text("")
for i in range(3000):
    body = f"import json\nimport os\nfrom pkg import m{(i + 1) % 3000}\n\n" + "\n".join(
        f"def f{j}(x):\n    y = json.dumps(x)\n    return os.path.join(y, str({j}))\n" for j in range(40))
    (p / f"m{i}.py").write_text(body)
PY
rule() { echo "modules(p).that().reside_in(\"pkg/**\").should().not_import(modules_named(\"$1\")).rule(id=\"no-$1\", because=\"x\")"; }
head='from eess_py import modules, modules_named, project'
printf '%s\np = project(".")\nRULES = [%s, %s]\n' "$head" "$(rule sqlite3)" "$(rule socket)" > one.py
printf '%s\np = project(".")\nRULES = [%s]\n' "$head" "$(rule sqlite3)" > first.py
printf '%s\np = project(".")\nRULES = [%s]\n' "$head" "$(rule socket)" > second.py
printf 'from eess_py import project\np = project(".")\n' > shared_project.py
printf '%s\nfrom shared_project import p\nRULES = [%s]\n' "$head" "$(rule sqlite3)" > third.py
printf '%s\nfrom shared_project import p\nRULES = [%s]\n' "$head" "$(rule socket)" > fourth.py
for files in "one.py" "first.py second.py" "third.py fourth.py"; do
  /usr/bin/time -f "$files: %e s, %M KB" .venv/bin/eess check $files --format terminal 2>&1 | grep -E 'eess —| KB'
done
```

The last three lines are the table's rows. Run the loop again a few seconds later for files at rest: the first run
after the files are written costs more, which is [bug 1085](./1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md).

## Root cause

The read is kept by the engine's handle, and the handle belongs to the `Project` object.

- A `Project` makes its own handle the first time a rule of its is judged
  (`packages/py/src/eess_py/_runtime.py:267`), and the handle keeps what it read "so that the rules of one project read
  it once" (`Held`, `native/crates/eess-py-native/src/judge.rs:1639`). Two calls of `project(".")` are two objects, two
  handles and two reads, though what they are read with (`HeldKey`, `native/crates/eess-py-native/src/judge.rs:1833`)
  is equal.
- `eess check` loads each rule file as a module of its own and forgets, after each, the modules it imported from its
  own folder (`_loaded`, `packages/core/python/src/eess/_cli.py:251`; the forgetting at
  `packages/core/python/src/eess/_cli.py:278`), so that one rule file's helper is never taken for another's of the same
  name. A helper that holds the one `p` is therefore imported again by the second rule file, and is a second `Project`.

Each half is right for what it guards. Together they leave no way to share.

Seen beside it: the first run of `one.py`, within a second of the files being written, took 5.2 s and a peak of
1,743 MB, twice the later runs' on both counts. It is not in the table and not this bug: it is
[bug 1085](./1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md).

Not this bug: that nothing is kept from one run of `eess check` to the next. A first and a second run cost the same by
design: a read is checked against the disk and held in the process, and no record promises a cache on disk.

## Fix

Not built; the direction only. The read is shared by what it was read with, not by which object asked: within one run
of `eess check`, two `Project`s whose folder, `script_dirs`, `ignore` and `runs` are equal judge on one handle, as the
environment is already read once for the run (`kept_in_run`, `packages/py/src/eess_py/_runtime.py:158`). Whether the
same should hold outside a run, where a `Project` is the author's own object and `clear()` is theirs to call, is to be
decided with it. It belongs with group A of
[plan 1062](../plans/1062-eess-py-after-its-first-release.md), "the work done once".

## Verification

- [ ] Red test written first: one run of `eess check` over two rule files that each call `project(".")` alike reads the project once (the handle's count of reads); red today, it reads twice.
- [ ] The measurement above again: two rule files cost what one does, within the noise of two runs.
- [ ] Two `Project`s that differ in `script_dirs`, `ignore` or `runs` do not share a read.

Deferred: none
