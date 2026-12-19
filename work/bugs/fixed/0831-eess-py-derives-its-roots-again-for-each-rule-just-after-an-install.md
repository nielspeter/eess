# Bug 0831: eess-py derives its roots again for each rule just after an install

## Status

- **State:** Fixed — 2026-12-19, on `eess-py-host-door`, as recommended (decided the same day).
- **Severity:** Medium. Nothing is wrong in a verdict; the cost falls on the run an adopter's CI makes. Right after
  `uv sync`, one `eess check` of the twenty-member trial's 13 rules spends about 0.35 s more CPU than before
  [bug 0797](./0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md). The cost is bounded by the
  racily-clean window, 2 s of wall clock after the change.
- **Origin:** self-found. Measuring the cold run of [bug 0797](./0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)'s pull request (#399) at the coordinator's request.
- **Reported:** 2026-12-19

## Symptom

Each run was cold: the first `eess check` right after a fresh install of its build, the same install method
(`uv pip install --reinstall --no-deps`) for both builds, five alternating rounds, at load 1.6 to 2.2 on 12 cores.
"Before" is `df6b2909`; "after" is [bug 0797](./0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)'s `c1384c05`.

| install                        | before, CPU | after, CPU  |
| ------------------------------ | ----------- | ----------- |
| no bytecode compiled           | 1.36–1.56 s | 1.70–1.86 s |
| with `--compile-bytecode` (uv) | 1.34–1.59 s | 1.72–1.84 s |

The `.pyc` compile is not the cause: the gap is the same with and without it. Imports cost the same (`-X importtime`:
`eess_py` 48 ms before against 51 ms after, `eess_binding` 30 ms on both).

## Reproduction

One cold `eess check` per build, timed by function (at load 3.2):

| build  | derivations of the roots and environment | roots   | environment | engine, 13 requests | `derived` op, 12 requests |
| ------ | ---------------------------------------- | ------- | ----------- | ------------------- | ------------------------- |
| before | 1                                        | 0.049 s | 0.017 s     | 1.301 s             | none                      |
| after  | 7                                        | 0.319 s | 0.117 s     | 1.287 s             | 0.031 s                   |

The engine's time is the same. The difference is six more derivations. The count is 7 when the run starts right after
the install, 2 when the same run follows it at once, and 1 when 3 s pass between install and run.

## Root cause

- [Bug 0797](./0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md) holds the host's derivations to the disk with the kernel's door. A kept read whose entries changed less
  than 2 s before it was read is not settled, so `holds()` is false (the racily-clean rule,
  `native/crates/eess-kernel-native/src/stamp.rs`). The host then derives again, and the new read is kept with the
  same young stamps. So for 2 s after a change, every rule derives again.
- Right after an install, one input of 842 is young: the venv's `site-packages` folder, which the environment lists for
  its `.pth` files. None of the roots' 820 inputs are young.
- The host keeps one record for both derivations (`Project._read`, merged from the roots' and the environment's), so the
  young folder makes it derive the roots again too, which is three quarters of the cost.

## Fix

Built as recommended. `Project` holds the roots by their own record and each environment by its own
(`packages/py/src/eess_py/_runtime.py`, `_roots_read` and `_environment_reads`). `fresh()` asks the engine about each and
forgets only the ones that no longer hold. The racily-clean rule stays, so a young input of the environment derives the
environment again, and only it. Answering "holds" for a kept read that is unsettled while every stamp is equal stays
rejected: that is a false green on a file system with coarse times, the case the rule exists for.

## Verification

- Red first, in `packages/py/tests/test_held_reads.py`, counting derivations across two checks of one `Project`. Before
  the split, both counted the roots and the environment twice:
  - `test_a_young_input_of_the_environment_derives_the_environment_again_and_not_the_roots`: a file written into the
    venv's `site-packages` between the checks;
  - `test_a_changed_input_of_the_roots_derives_the_roots_again_and_not_the_environment`: a `pytest.ini` made where the
    roots probed for one.
- Both are green after it, with `test_held_reads.py`, `test_roots.py` and `test_environment.py` (42 passed), and
  `mypy --strict` is clean.
- Cold, five alternating rounds against `df6b2909` as in the Symptom, at load 0.6 to 0.8:

  | install                        | before, CPU | after, CPU  |
  | ------------------------------ | ----------- | ----------- |
  | no bytecode compiled           | 1.33–1.37 s | 1.46–1.50 s |
  | with `--compile-bytecode` (uv) | 1.31–1.35 s | 1.43–1.48 s |

  The gap is 0.12 to 0.13 s, against 0.35 s before the split. One counted cold run: the roots derived once (0.045 s),
  the environment 7 times (0.110 s, six more than before, while the site folder is younger than 2 s), 24 `derived`
  requests (0.018 s). The engine's 13 requests take 1.16 s.
