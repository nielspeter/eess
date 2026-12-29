# Bug 0836: a reasonless waiver that waives nothing is reported by no rule

## Status

- **State:** Draft — recorded 2026-12-19 from the enforcement review of the pull request that fixed
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md),
  which measured it through the built `eess-ts check`.
- **Severity:** High for a waiver with a reason, regraded 2026-12-28 on a measurement in eess-py ("Seen again"
  below): the comment that nobody was told is stale waives the next finding of its rule on that line, and the run
  exits 0 over a new violation. The run does list it ("1 finding suppressed by inline # eess-exclude comments"), in the
  terminal's and the github format, so it is a green that says what it rests on and not a silent one. As first
  recorded, for a reasonless waiver, Low — no false green: the waiver suppresses nothing, so every finding it might
  have been meant for is still reported, and a finding that later appears under it fails the rule ("This exclusion
  states no reason", measured the same day). It leaves a dead directive with no reason in place, and nothing in the
  run says so.
- **Origin:** self-found · the enforcement review of the fix of
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
  (its finding 4). That fix made a reasonless waiver the finding of the rule it names only; before it,
  another rule with a finding in the file reported this case, by accident and under the wrong id.
- **Reported:** 2026-12-19

## Symptom

A waiver with no reason gives no finding and no stale notice where:

- its id names no rule in the run (a rule in another rule file, a removed rule, a glob such as
  `demo/*`, which ids never are);
- its id is mistyped;
- the rule it names has no finding in that file.

The review's probes: `p01`, `p02`, `p03` and `p10`. The corpus gate's recorded mutation case 169
(`native/conformance/cases/gates/corpus.json`, a reasonless waiver of `corpus/pointers-resolve` over a
line with no pointer) is one too.

A waiver with a reason in the same places is just as silent: the stale notice is said only by the
rule a waiver names, and only for a file that rule reads because it has a finding there. So this is
the stale notice's reach, for both kinds of waiver.

**Seen again, 2026-12-28, in eess-py** (the adoption of eess-py 1.0.0 in a second Python adopter's project; measured here on
the released package with an invented project). A waiver with a reason, `# eess-exclude lending/one-desk: nothing here
any more`, above a line the rule finds nothing on:

- in a file where the rule has no finding: nothing is said, exit 0;
- in a file where the rule has a finding on another line, the stale notice:

  ```
  [eess] Exclusion comment for 'lending/one-desk' at lending/loans.py:5 suppressed nothing. It may be stale, or out of reach: …
  ```

So the reach is as said above, for a Python host too. The adopter's document tells its readers to delete the comment
with the fix, and nothing checks that they did.

What the comment does next, measured the same day on the released package: a read of `os.getenv` put on the line under
the stale comment, in the file where the rule had no finding, is waived. The run exits 0:

```
[eess] 1 finding suppressed by inline # eess-exclude comments. They are exemptions, not passes:
  - lending/one-desk in lending/shelf.py:4

✓ eess — 1 rule across 1 file · 0 failing
```

A finding is waived by a reason written for another ("nothing here any more"). It is not silent: the list above
names the line, in `--format github` too. The same comment without a reason does not waive: the rule fails with "This
exclusion states no reason". eess-ts was not run for this.

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
mkdir lending
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
: > lending/__init__.py
printf 'import os\n\nSEPARATOR = os.sep\n' > lending/loans.py
printf '# eess-exclude lending/one-desk: nothing here any more\nSHELF = None\n' > lending/shelf.py
cat > rules.py <<'EOF'
from eess_py import project, references

p = project(".")
RULES = [
    references(p).that().reside_in("lending/**").should().not_read("os.environ", "os.getenv")
    .rule(id="lending/one-desk", because="settings are read in one place"),
]
EOF
.venv/bin/eess check rules.py --format terminal; echo "exit $?"      # 0, and no word of the comment
printf 'import os\n\n# eess-exclude lending/one-desk: nothing here any more\nSHELF = os.getenv("SHELF")\n' > lending/shelf.py
.venv/bin/eess check rules.py --format terminal; echo "exit $?"      # 0: "1 finding suppressed", lending/shelf.py:4
```

## Reproduction

Not yet a test. Through the built `eess-ts check`: one rule `demo/a` over `src/a.ts`, whose line 1 is
`// eess-exclude demo/typo` above a call `demo/a` bans. The run fails on the call, and nothing names
line 1.

## Root cause

`stale_said` and `undocumented_findings` (`native/crates/eess-kernel-native/src/filters.rs`) each
speak only of the waivers of the rule being filtered, in the files that rule's findings name. A waiver
whose id no rule in the run holds, or whose rule reads no finding in its file, is no rule's to say.

## Fix

**Measured across the dialects, with the designs, 2026-12-28:**
[spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md). It holds in
eess-py, eess-ts and eess-md alike, for the line and the block waiver; the cause is that a rule reads a file's waivers
only where it has a finding in that file, which
[bug 0255](./fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) chose for cost. The spike recommends that a
rule read its waivers in every file it read and that one that waives nothing be a finding, and names what the owner
decides first (it turns green runs red). That covers the second and third boxes below. A waiver of an id no rule in the
run holds (the first box) is not the rule's to say under that design either, and stays as written here.

**Decided 2026-12-28 by the owner**, in their words as the coordinator relayed them: "dont we agree that a 'waiver
comment' make no sense if the code chages and should be an error?" and "a 'warning' can and will be ignored by a ai
agent". So [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) (Proposed until the owner has read its wording): a waiver that names a rule and waives nothing is
a finding of that rule wherever its project read the file, an error at every door from the release that ships it.
(The coordinator had first decided, under the owner's delegation, a warning until a major release; that was built
once and taken out again.) Built by [plan 1094](../plans/completed/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md).

Not decided. It needs a place that sees every rule of the run (the run's summary, as the
comment-suppression list already is), which no single rule's filters are. Whether a waiver of an id
the run does not hold is a finding, a notice, or out of scope where rules are split across rule files
run separately, is the question.

## Verification

- [ ] Red first through `eess-ts check`: a waiver of an id no rule in the run holds is named.
- [x] Red first through `eess check` (a Python host): a waiver with a reason, over a line its rule finds nothing on, in a file where that rule has no finding, is named; red on eess-py 1.0.0, where the run says nothing and exits 0. The test: `packages/py/tests/test_waivers.py`.
- [x] The same waiver does not waive in silence a finding that later appears under it. Decided: it is named before, and stays an error in every run until the comment is gone; a comment that waives a finding again is in use, and is in the run's list as before. Measured on both hosts, in eess-py, eess-ts and eess-md: `packages/py/tests/test_waivers.py`, `packages/ts/tests/integration/a-waiver-that-waives-nothing.test.ts`, `packages/md/tests/a-waiver-that-waives-nothing.test.ts`.

Deferred: none
