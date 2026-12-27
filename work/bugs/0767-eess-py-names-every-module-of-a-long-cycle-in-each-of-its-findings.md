# Bug 0767: eess-py names every module of a long cycle in each of its findings

## Status

- **State:** Draft
- **Severity:** Low — the process is killed for want of memory where an import cycle has tens of thousands of modules. Nobody writes
  such a cycle, but input that a user can write should never end the process.
- **Origin:** self-found · the reviews of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93, looking for
  recursion over the input
- **Reported:** 2026-12-18

## Symptom

20,000 modules, each `import` the next, the last the first. `modules(p).should().beFreeOfCycles()` gives a finding for each import, and
each finding names every module of the cycle (line 1 of `m0.py`, then line 1 of `m1.py`, and on). 500 modules take 0.1 seconds, 1,000 take 0.3 and 2,000 take
1.2; 20,000 ran for 23 minutes and was killed by the system (rc -9).

## Reproduction

```bash
python3 - <<'PY'
import pathlib
n = 20000
root = pathlib.Path("cycle")
root.mkdir()
for i in range(n):
    (root / f"m{i}.py").write_text(f"import m{(i + 1) % n}\n")
PY
```

Then judge `modules(project()).should().beFreeOfCycles()` over `cycle`.

## Root cause

What the findings say grows with the square of the cycle's length: one finding for each of its imports, each naming all of
them (`cycles.rs`). It is no recursion: the cycle is found without the stack.

## Fix

Not designed. A finding could name the first few modules of the cycle and how many more there are.

## Verification

- [ ] Red test written first
- [ ] 20,000 modules in a cycle are judged in seconds
