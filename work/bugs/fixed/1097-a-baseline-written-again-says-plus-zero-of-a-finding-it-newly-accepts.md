# Bug 1097: a baseline written again says `+0` of a finding it newly accepts

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-what-a-run-says`. Reproduced first on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on the invented project below; the test through `python -m eess` red on that release, green on a wheel of the branch.
- **Severity:** High. The line a person reads before committing a baseline written again says nothing was added where a new violation was: `Baseline updated: 1 → 2 entries (+0, −0)`, with no word that the file now accepts a finding it did not. `eess check --baseline` itself was right and failed on that finding; what lied is the receipt of accepting it, and the pages say to read it. Beside it, findings mended were counted `−0`.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28 (`11 → 9 entries (+0, −0)` while mending entries one task at a time: its figures); the `+` measured here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28
- **Scope:** the baseline `eess baseline` writes (`"identity": "file-and-count"`), which knows a finding as many times as it holds it. eess-ts's own is as it was (Fix).

## Symptom

A rule whose findings say the same, as `have_a_reason()`'s do: three bare `# type: ignore` in `app/m.py` and one in
`app/n.py`, in a baseline of four entries.

```
two of app/m.py's three mended        Baseline updated: 4 → 2 entries (+0, −0).
the last of app/m.py mended           Baseline updated: 2 → 1 entry (+0, −1).
one more added to app/n.py            ✗ eess — … 3 violations · 0 held back by the baseline        (eess check, rightly)
and the baseline written again        Baseline updated: 1 → 2 entries (+0, −0).
then                                  ✓ eess — … 0 failing · 2 held back by the baseline
one in a new file                     Baseline updated: 2 → 3 entries (+1, −0). The +1 are findings this file now accepts that it did not before.
```

The numbers around the arrow count entries. The pair after it counted each text of a file once, however many entries
held it: a finding mended while another of its text stayed in the file was no `−`, and a new finding of a text the file
already held was no `+`, and was accepted without the sentence that says so.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
mkdir app
cat > rules.py <<'RULES'
from eess_py import comments, project

RULES = [comments(project(".")).that().are_type_ignores().should().have_a_reason().rule(id="app/reasons")]
RULES
printf 'x = 1  # type: ignore\nx = 1  # type: ignore\nx = 1  # type: ignore\n' > app/m.py
printf 'x = 1  # type: ignore\n' > app/n.py
.venv/bin/eess baseline rules.py --output base.json          # created: 4 entries
printf 'x = 1\nx = 1\nx = 1  # type: ignore\n' > app/m.py
.venv/bin/eess baseline rules.py --output base.json          # 4 → 2 entries (+0, −0)
printf 'x = 1\n' > app/m.py
.venv/bin/eess baseline rules.py --output base.json          # 2 → 1 entry (+0, −1)
printf 'x = 1  # type: ignore\nx = 1  # type: ignore\n' > app/n.py
.venv/bin/eess check rules.py --baseline base.json --format terminal   # fails: accepted 1, finds 2
.venv/bin/eess baseline rules.py --output base.json          # 1 → 2 entries (+0, −0)
.venv/bin/eess check rules.py --baseline base.json --format terminal   # 0 failing · 2 held back
```

## Root cause

The pointers are to the code as fixed; the sentences say what it did before.

The delta compared two sets of hashes: what the file held before and what is written now (`generate_baseline_as`,
`native/crates/eess-kernel-native/src/baseline.rs:1767`). That is eess-ts's `generateBaseline`, whose baseline knows a
finding once, by its rule and its text, however many entries hold that hash: there a hash counted once is the
identity counted once. The baseline `eess baseline` writes knows a finding by its file too, **as many times as the
file holds it** ([plan 1063](../../plans/completed/1063-a-baseline-for-rules-written-in-python.md)), and has an entry
for each; the delta was taken over with the file and still counted each hash once. So the arrow's numbers and the
pair counted two different things.

## Fix

For a baseline that counts its entries, the delta tells entries apart and not hashes: the second entry of a hash is
another than the first (`Identity::told_apart`, `native/crates/eess-kernel-native/src/baseline.rs:990`), in what the
file held before (`Identity::prior`, `native/crates/eess-kernel-native/src/baseline.rs:1007`) and in what is written.
The pair then counts what the arrow counts: `+` is the entries the file holds more of a hash than it did, `−` the
entries it holds fewer, and the sentence "The +N are findings this file now accepts that it did not before" is said
of each `+`. "No entry survived" is said as before, where every entry left and every one is new.

What it prints for the runs above: `4 → 2 entries (+0, −2)`, `2 → 1 entry (+0, −1)`, and
`1 → 2 entries (+1, −0). The +1 are findings this file now accepts that it did not before.`

Decided, and why:

- **eess-ts's delta is stock's and stays.** Its baseline knows a finding once: two findings of one rule and one text
  are one identity ([bug 1064](../1064-a-baseline-knows-two-findings-of-one-text-in-one-element-as-one.md) is that
  coarseness), and `check` holds back every finding of an identity the file has. So its pair can disagree with its
  arrow where two entries share a hash (`4 → 3 entries (+0, −0)`, pinned by the kernel's test), but its `+0` never
  hides a finding `check` would have reported: one more of a known identity was already known. Its recorded answers
  do not move.
- **Which entry of a text is the new one is not said**, as `check` does not say it either: the count is what the
  baseline knows. So a finding added where another of the same text in the same file was mended is no `+` and no
  `−` (three mended and one added of one text in one file print `(+0, −2)`), which is the limit a run has too
  ([plan 1063](../../plans/completed/1063-a-baseline-for-rules-written-in-python.md), "One mended and one added, of
  the same text in the same file, passes"). The page says so beside the sentence on reading the `+`, and the kernel's
  test pins it.

`docs/python.md` said to read the `−` of the next `eess baseline` for what was mended, which the code did not do for
a text that stayed in the file; it is true now, and the page says beside it to read the `+` before committing, and
what a `+` means. Its example of a renamed file of three findings read `(+2, −2)` and reads `(+3, −3)`.

## Verification

- [x] Red test written first, through `python -m eess`: `packages/py/tests/test_baseline.py`, `test_the_delta_of_a_baseline_written_again_counts_entries_as_its_arrow_does`; red on eess-py 1.0.0 as released (`4 → 2 entries (+0, −0)`), green on a wheel of the branch.
- [x] The kernel's `a_counted_baseline_s_delta_counts_entries` holds each line above, one mended and one added in two files (`+1, −1`), no entry surviving, and eess-ts's own delta as it was; with every hash counted once again it is red.
- [x] The reproduction above, on a wheel of the branch, prints `(+0, −2)`, `(+0, −1)` and `(+1, −0)` with its sentence.
- [x] eess-ts's recorded baseline cases are unchanged and green.

Deferred: none
