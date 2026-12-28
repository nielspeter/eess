# Bug 1116: the finding of an unmet `expectNonEmpty` drops the rule's suggestion and speaks of a corpus

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on an invented project; the words read at the release's sources.
- **Severity:** Low. Words only: the finding is right, red and unsuppressable. For a rule that says "this call must be there", it is the only finding the rule can have, and it leaves out the one line the author wrote to say what to do.
- **Origin:** inbound · the trial of eess-py 1.0.0 on the first Python adopter, 2026-12-28 (29 rules written from its decision records, compared with another import checker over planted violations); reproduced here on an invented project
- **Reported:** 2026-12-28
- **Scope:** the kernel's words, so every dialect and both hosts; measured in eess-py through `eess check`.

## Symptom

The form the builder's own docstring gives for "a call that must be there": select the calls, and end on
`.expect_non_empty()`. With `id`, `because`, `suggestion` and `docs`; the tests call no such function:

```
  Rule: tests/call-the-stocktake — calls that reside in 'depot/tests/**' and call 'depot.shared.stocktake'

  this rule declared .expect_non_empty() but examined zero units — the corpus this rule asserted should never be empty is empty right now. If that's still true, fix the selection (a glob typo, a missing folder); if the corpus legitimately can be empty, remove .expect_non_empty().
  rules.py:1 — tests/call-the-stocktake
  Why: every test folder takes stock
  Docs: docs/testing.md
```

1. **No `Fix:` line.** The rule's `suggestion` ("Call depot.shared.stocktake from a test in depot/tests/.") is
   not printed, though `Why:` and `Docs:` are.
2. **"units" and "corpus"** for a rule about calls. eess-py's own finding of a rule that examined nothing says it in
   the rule's terms ("none of the 60 calls in the 13 Python files read passes `reside_in(…)`"); this one does not say
   what was looked for or among how many.
3. Its remedy, "remove `.expect_non_empty()`", is the wrong one for this rule. That point is not this record's: it is
   [bug 0474](./0474-the-kernels-expectnonempty-finding-ranks-and-advises-wrong.md), open since October, which holds it for a positive rule and has this run
   as dated evidence.
4. It stands at line 1 of the rule file, which is
   [proposal 039](../proposals/039-a-finding-of-a-rule-itself-is-placed-at-the-rules-line.md)'s and not this record's.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q --link-mode=copy --no-cache eess-py==1.0.0
mkdir -p depot/tests && : > depot/__init__.py
printf 'def stocktake() -> None: ...\n' > depot/shared.py
printf 'def test_nothing():\n    assert True\n' > depot/tests/test_depot.py
cat > rules.py <<'EOF'
from eess_py import calls, project

p = project(".", script_dirs=["."])
RULES = [
    calls(p).that().reside_in("depot/tests/**").and_().call("depot.shared.stocktake")
    .should().expect_non_empty()
    .rule(id="tests/call-the-stocktake", because="every test folder takes stock",
          suggestion="Call depot.shared.stocktake from a test in depot/tests/.", docs="docs/testing.md"),
]
EOF
.venv/bin/eess check rules.py --format terminal; echo "exit $?"
```

## Root cause

The finding is the kernel's, one text for every dialect: `unmet_expect_non_empty_violation`
(`native/crates/eess-kernel-native/src/vacuity.rs:108`) writes the message with "units" and "corpus" and gives the
finding no suggestion of its own, and a finding of the rule itself does not take the rule's. The words were written
when the declaration guarded a selection against emptying by accident; since `call(…).should().expect_non_empty()` is
how a rule says that something must exist, the same finding is also a rule's ordinary red.

[bug 0474](./0474-the-kernels-expectnonempty-finding-ranks-and-advises-wrong.md) is of the same function: it records that the finding outranks a
dead glob and that its remedy is wrong on two shapes of rule. What this record adds is two things that one does not
hold: the rule's own `suggestion` is dropped, and "corpus" and "units" are said of a rule of Python's about calls.

## Fix

Not built; the direction only. The finding carries the rule's own `suggestion` where it has one, and else says what
to do. It says what the rule selects and how many there were to select from, in the dialect's words, as the dialect's
own finding of an empty selection does. What remedy it offers is [bug 0474](./0474-the-kernels-expectnonempty-finding-ranks-and-advises-wrong.md)'s to mend.

## Verification

- [ ] Red test written first: the run above prints the rule's `suggestion` as its `Fix:`; red today.
- [ ] The message names calls and how many were read, and not "units" or "corpus", through a Python host.
- [ ] The recorded cases whose words move are re-recorded by their oracle; eess-ts's stock words are a decided answer where they differ.

Deferred: none
