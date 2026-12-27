# Bug 1004: real record numbers have reached those the non-vacuity fixtures plant

## Status

- **State:** Draft
- **Severity:** Medium: no gate passes that should fail. A pull request that adds a record with one of three numbers goes red in `nonvacuity`, about 20 minutes into CI, with words that name a fixture and not the record.
- **Origin:** self-found, on 2026-12-25: the fix of [bug 0969](./fixed/0969-a-name-taken-from-a-module-nobody-finds-is-said-to-be-none-of-those-asked-for.md) added two records numbered 0996 and 0997, and its CI was red
- **Reported:** 2026-12-25
- **Scope:** `scripts/check-nonvacuity.mjs`, `kit/scripts/next-number.mjs`

## Symptom

`npm run next-number` gives out the highest number and one. On 2026-12-25, on that branch, it said 0998, which the fixtures of `corpus/record-mention` plant. With a real record of that number, two files hold one record number, and `check:corpus` says so beside what
the fixture planted. Each fixture asks for its exact findings, so it fails:

```
nonvacuity: corpus/record-mention/target-title-link — FAILED (did not fail on violating input) · the title link → exit 1, green: false · … exact findings: false
nonvacuity: corpus/record-mention/key-shared — FAILED (did not fail on violating input) · … exact findings: false
```

The review of [plan 0541](../plans/completed/0541-this-repositorys-record-mentions-are-gated.md) foresaw it and accepted it: the probe numbers "will one day be real, and the rows then red loudly". They did. What it cost is the way from the red row to the number.

Neither line names the record. `check:corpus` and `check:numbers` are green on the branch, for the probe is there only while its fixture runs. Measured by planting one probe under `work/bugs/` beside a real record of its number: four findings of `check:corpus` where
the probe alone has none.

## What the fixtures plant

| number            | where it is planted, for as long as its fixture runs                                                                   | a real record of that number                                                                                           |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| 0998              | `work/bugs/__nonvacuity_probe_mention__/`, or the same under `work/bugs/fixed/`, by 17 rows of `corpus/record-mention` | a finding more in each that asks for its exact findings                                                                |
| 0997              | `work/bugs/__nonvacuity_probe_mention__/`                                                                              | red, seen in CI: `target-title-link`, `ts-archunit-skipped`                                                            |
| 0996, and `996-`  | the same folder, and `work/bugs/__nonvacuity_probe_title__/`                                                           | red, seen in CI: `key-shared`, `ts-archunit-skipped`. The fixture of the title asks only for its own finding, and held |
| 0993              | `work/__nonvacuity_probe_title_lane__/`                                                                                | holds: that fixture asks only for its own finding, and it was there beside a real 0993, measured                       |
| 0994, 0995        | in a probe's title alone; no file has the number                                                                       | holds                                                                                                                  |
| 9999              | in a mention that must name no record, and in a probe's title                                                          | far off                                                                                                                |
| 997, 998 and 9001 | `work/proposals/`, whose numbers have three digits and are at 034                                                      | far off                                                                                                                |

0996, 0997 and 0998 are kept out of use by hand until this is fixed; the sequence goes on from 1000.

## What a fix has to settle

- Which numbers the probes take. One that no sequence reaches, such as 9996 to 9998, moves the trap and does not close it, though by some nine thousand records.
- Or a probe that takes its number as it runs, one past the highest there is, as `next-number.mjs` finds it. Then no record can hold it.
- Whether `next-number.mjs` should know of numbers that are kept out. It is part of the kit that other repositories take, so a list of this repository's does not belong in it.
