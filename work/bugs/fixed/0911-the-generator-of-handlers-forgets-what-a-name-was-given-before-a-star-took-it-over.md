# Bug 0911: the generator of handlers forgets what a name was given before a `*` took it over

## Status

- **State:** Fixed — 2026-12-23, beside task 42 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch `eess-py-report`.
- **Severity:** Low — no answer of eess is wrong. CI's random step takes a seed of its own on every run, so any pull request could end
  red for it: 2 of 84,080 projects made, so about one run in 500 (a run makes 80).
- **Origin:** self-found · the random comparison under seed 210419300, run for task 43
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

`random_rules.py` ends red under seed 210419300, in project 20 of `elements`:

```text
inner.py ia17 is said not to be known, and what it catches is written there
```

The module, without what does not matter:

```python
from low import *        # low's lc1 is BaseException
ia2 = lc1
lc1 = ValueError
from low import *

def ia17(go, flag):
    try:
        go()
    except ia2 as error:
        ...
```

## Reproduction

`python3 -I native/conformance/record/py/random_rules.py <python3.12> --only-elements --projects 21 --seed 210419300`, on fb52ff56 or
043960b5.

## Root cause

Not the engine, nor the evaluator. Python gives `ia2` low's `BaseException`, so the handler is broad. eess says that it is not known,
since `lc1` is bound here and a `*` import binds it too: which of the two it is turns on their order, and eess does not read the order of
a module's lines (`names/ways.rs`). That is a cause and never a pass, and both say it in the same words for all seven rules of
the project.

The generator (`random_elements.py`, `take`) knows this of `lc1`, which it marks as not known when it writes the second `*`. It left `ia2`
as it was held before, so it expected eess to know what `ia2` is.

## Fix

Each name that is given by one other name alone (an assignment, or a function's `global`) is kept with that name. Where a name is bound
once more, what was given it before is no more known than the name is (`Module.bind`).

## Verification

- [x] Red first: seed 210419300, project 20.
- [x] The shape is rare, so it was looked for: 84,080 projects were made, and 37 of them have it. Each such name was asked for by a handler of
      its own, and each project run by Python 3.12 and read by the evaluator. With the generator of before 9 of the 37 are red (2 without the added handlers), with this one
      none. The ten names it expects not to be known are all said not to be; of the other 29 either is allowed, as for
      any name that two `*` imports give.
- [x] `--only-elements` under the seeds 210419300, 123541415 and 154177658: 0 differ.

Deferred: none
