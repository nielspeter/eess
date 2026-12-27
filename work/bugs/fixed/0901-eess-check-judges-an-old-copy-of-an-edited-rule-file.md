# Bug 0901: `eess check` judges an old copy of an edited rule file

## Status

- **State:** Fixed — 2026-12-22, on `eess-py-rule-file-read`
- **Severity:** High — a false green, until the next edit. It is rare: it takes two edits of one size in one second with a run between them, which a
  script does and a person does not.
- **Origin:** self-found · the adopter review of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 43, its finding 11
- **Reported:** 2026-12-22
- **Scope:** eess-py's `eess check`. Not the JavaScript dialects: a rule file that Node does not import goes through jiti, whose cache on disk holds
  a hash of the source (the same two edits give the new text).

## Symptom

A rule file that forbids `re` passes. It is edited to forbid `os`, which the project imports, and is run again:

```
✓ eess — 1 rule across 1 file · 0 failing
```

It stays green until the file is edited again, or its `__pycache__` is deleted.

## Reproduction

`packages/py/tests/test_cli.py` · `test_an_edited_rule_file_is_read_again_however_soon_and_like_it_is`, through the command line, with the
two times set inside one second so that it does not turn on how fast the machine is.

## Root cause

`_cli.py` loaded the file with `exec_module`, which goes through Python's bytecode cache. The cache tells a changed file by its time of
modification in whole seconds and by its size. `python <file>`, which the command says it imitates, uses no cache for that file.

## Fix

`eess check` reads the rule file's source and compiles it each time. No `__pycache__` is left beside a rule file by it; nothing counted on one.

**Left: what the rule file imports, and a rule file that pytest imports.** Both go through Python's own cache, as the modules of any program do,
and both were measured green over a violation by the same two edits: a helper under `eess check`, and `arch_rules.py` imported by
`test_arch_rules.py` under pytest. A plain program and its module, with no eess, does the same. Under pytest the
imports are made before eess-py is called. Under `eess check` the command could stop Python writing a cache while it loads the file, which
helps only until pytest or the project's own program writes one, so it would be half a promise. `PYTHONDONTWRITEBYTECODE=1` closes all of
them where rules are edited that fast (measured).

**Looked at, and sound:**

- The kernel's kept reads compare the length, the times of modification and of change to the nanosecond, the inode and the device, and trust
  no stamp of a path that changed less than two seconds before the read (`native/crates/eess-kernel-native/src/stamp.rs`). eess-py's roots are judged
  by the same stamp.
- `_written.py` keeps what it parsed by the time in nanoseconds and the size, for one process. Two writes one after the other never had one
  time in 20,000 tries (Linux 7.0, ext4), and 300 rewrites in one process were each told of rightly. A clock with a coarser grain could give
  two writes one time; what is lost then is that a forgotten `.check()` is told of, and no rule's verdict.

## Verification

- [x] The test is red on the build before (exit 0 where 1 is due) and green after, on Python 3.12.
- [x] The two cases left, the remedy, and the plain program: run by hand, each with the times set as the test sets them.
