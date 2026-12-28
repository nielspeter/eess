# Bug 1083: each rule file's `project()` reads the project again in one `eess check`

## Status

- **State:** Fixed — 2026-12-28, on `fix-eess-py-read-once-a-run`. Measured on eess-py 1.0.0 as released (from PyPI, Python 3.13), on a generated project; the code read at the release's sources.
- **Severity:** Medium: a cost, never a verdict. Two rule files cost twice one: 2.1 s for two rules in one file, 4.2 s for the same two rules in two files, on a generated project of 3,001 files. Nothing a rule file can write avoids it under `eess check`.
- **Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28 (its two rule files, one for the rules that hold and one for those behind a baseline, cost 2.5 s where one cost 1.24 s); measured here on a generated project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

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
after the files are written costs more, which is [bug 1085](../1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md).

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
[bug 1085](../1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md).

Not this bug: that nothing is kept from one run of `eess check` to the next. A first and a second run cost the same by
design: a read is checked against the disk and held in the process, and no record promises a cache on disk.

## Fix

Within one run of `eess check` every project is judged on the run's one engine handle (`Project.engine`,
`packages/py/src/eess_py/_runtime.py`): the handle is kept for the run as each environment already is (`kept_in_run`), so
two rule files that each call `project(".")`, or that import one `p` from a helper the command forgets between them, are
answered from one read. The run's handle is asked of the run each time and never kept on the project, so a project
that outlives the run holds nothing of it, and one judged before the run is judged on the run's handle within it. Nothing
in `_cli.py`.

- **What makes two `project()` calls the same is decided where it already was: by the handle.** It keeps a read by
  everything the read is made with (the folder, `root`, `script_dirs`, `ignore`, the roots and Python's version: `HeldKey`)
  and the runs by the environment, the roots in their order, the runs and the host's words, and it checks each kept read
  against the disk for each rule. Two projects that are read otherwise are two reads on the one handle.
- **The family's way.** eess-ts keeps a shared project for the process by what it is read with (its tsconfigs), and
  whoever asks with the same is handed it (`native/crates/eess-ts-native/src/loading.rs`); a Python host has no such
  registry in the engine, and has the run (`one_run`), which this uses.
- **Nothing is kept across processes, or after the run:** the run's kept things are let go when it ends, and a context
  copied from it reads afresh, as the environment does.
- **Outside a run a project keeps a handle of its own, as before** (`pytest`, a notebook): there a `Project` is the
  author's object and `clear()` is theirs to call. Decided so: it changes nothing an author can see, and a handle shared
  by every `Project` of a process would be a kept thing with no end.
- **Within a run, `clear()` of one project forgets the read of every project of the run,** for the handle is the run's:
  each reads again, which costs time and no answer. Said in its documentation.
- **Inside two seconds of a change two rule files still read twice, and that is right:** a read made then is not handed
  out again, whoever asks
  ([bug 1085](../1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md),
  [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)).

Not this bug: the Python hosts of the other dialects make a handle for each corpus object the same way
([bug 1103](../1103-each-corpus-object-of-the-other-dialects-python-hosts-makes-a-handle-of-its-own.md), read from the code,
not measured); and a helper imported for the first time writes its bytecode into the project, which is a change to it, so
that run reads once more ([bug 1104](../1104-a-helpers-bytecode-written-during-a-run-makes-the-next-rule-file-read-again.md)).

## Verification

- [x] Red test written first: one run of `eess check` over three rule files of one project (two that call `project()`
      alike, one that imports `p` from a helper) reads the project once
      (`test_one_eess_check_judges_the_rule_files_of_one_project_on_one_handle`, `packages/py/tests/test_held_reads.py`),
      counted where the engine reads a project (`eess_binding._native.python_projects_read`, the count
      `project::loads` keeps for a process; a door for eess-py's tests, as `threads_started` is, and no part of what
      `eess_binding` offers). Red before: three reads, on three handles. Four projects that are read otherwise are four
      reads in one run. Two more tests hold the handle to the run: a project judged before a run is judged on the
      run's handle within it, and one that outlives a run keeps nothing of it.
- [x] The measurement above again: two rule files cost what one does. The reproduction as written, eess-py 1.0.0 from
      PyPI and a wheel of the branch in turn, twice, Python 3.13, files at rest, on a machine at a load of 11 to 14 on 12
      cores (so the times are to be read against each other in a row):

      | the rule files       | released, wall | peak   | the branch, wall | peak   |
      | -------------------- | -------------- | ------ | ---------------- | ------ |
      | `one.py`             | 4.0 to 4.5 s   | 895 MB | 4.3 to 6.1 s     | 894 MB |
      | `first.py second.py` | 8.3 to 9.7 s   | 937 MB | 3.2 to 6.0 s     | 896 MB |
      | `third.py fourth.py` | 7.6 to 9.9 s   | 937 MB | 3.3 to 6.6 s     | 896 MB |

      Right after `touch pkg/m1.py` the two files took 11.5 s on the branch: twice, by the rule above.

- [x] Two `Project`s that differ in `script_dirs`, `ignore` or the folder do not share a read: four rule files of four
      such projects answer in one run, on one handle, as each answers run alone
      (`test_two_projects_of_one_run_that_are_read_otherwise_share_no_read`). `runs` is in the runs' key, which the
      engine's `reads_once.rs` holds.

Deferred: none
