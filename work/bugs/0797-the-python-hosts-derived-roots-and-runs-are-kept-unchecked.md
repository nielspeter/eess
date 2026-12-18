# Bug 0797: the Python host lists each folder once per run that collects it

## Status

- **State:** Draft — measured by [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md);
  not fixed by [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md),
  which reads the engine's side only.
- **Severity:** Low — a cost, not a wrong answer: the host's walk is made once per handle, not per
  rule.
- **Origin:** self-found · [spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)
- **Reported:** 2026-12-18

## Symptom

The Python host emulates pytest's collection to give each run its test folders
(`packages/py/src/eess_py/_roots.py`, `_collected`). It walks each run's start folders with its own
`iterdir`, so a folder that two runs collect is listed twice: on a workspace of three members with
`runs="members"`, the project's run and each member's run list every member's folder, and
`strace` by thread shows the host's thread listing each of the fixture's 14 folders twice, the
engine's once.

## Reproduction

[Spike 0786](../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)'s `test_reads_once.py`: inotify counts 41 listings of 14 folders on the prototype, where
the engine's thread listed 14.

## Root cause

Each run's collection is walked on its own, from its own start folders, with nothing shared between
the runs of one handle.

## Fix

Not decided. One walk of the project for every run, each run's collection read from it, or the
host's listings asked of the engine's read ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
puts what only the runner knows in the host).

## Verification

A count of the host's listings on a project of several members and runs, each folder once.
