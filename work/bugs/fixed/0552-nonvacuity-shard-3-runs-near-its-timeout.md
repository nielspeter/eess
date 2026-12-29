# Bug 0552: the slowest nonvacuity shard runs near its 20-minute timeout

## Status

- **State:** Fixed — 2026-12-29, on the branch `ci-nonvacuity-shards-even`: the one row far dearer than
  the rest is four rows, the engine mutants are built in the folder the library was, and every run
  prints what each shard took. Found 2026-10-27 reading the CI shard times of PR #268.
- **Severity:** Medium — nothing passes that should not: a shard that times out is red, and a rerun
  clears it. But it reds a PR for a reason the PR did not cause, and already can on an unchanged tree:
  two runs of the same harness over the same examples differed 1.6x (below), and the slowest shard
  took about 17 minutes on #268. Its cost grows with every row added and every time `check:corpus` or the eess-md examples
  grow, with no row added. This is the second shard timeout this week, after
  [bug 0547](./0547-eess-md-parses-a-text-more-than-once-per-process.md)'s (PR #260, shard 2).
- **Origin:** self-found, 2026-10-27, while building
  [plan 0542](../../plans/completed/0542-this-repositorys-record-mentions-are-migrated.md)'s Phase 1. Recorded
  rather than fixed there: it is CI capacity, not that plan's work.
- **Reported:** 2026-10-27 · **Fixed:** 2026-12-29

## Symptom

`check:nonvacuity` runs as four shards in CI ([plan 0509](../../plans/completed/0509-shard-check-nonvacuity-in-ci.md)),
each with `timeout-minutes: 20` (`.github/workflows/ci.yml:127`). The `npm run check:nonvacuity`
step per shard, on `main` and on #268 (run ids in the Evidence section):

| commit (PR)         | shard 1 | shard 2 | shard 3    | shard 4 |
| ------------------- | ------- | ------- | ---------- | ------- |
| 62473535 (pre-#260) | 8m38s   | 12m18s  | 7m54s      | 9m08s   |
| 49f4a343 (#260)     | 5m24s   | 8m09s   | 11m02s     | 9m36s   |
| c9e55336 (#262)     | 8m19s   | 8m59s   | 14m39s     | 6m40s   |
| acfd806c (#263)     | 8m09s   | 5m38s   | 8m59s      | 9m59s   |
| 8e1c2b33 (#264)     | 8m15s   | 8m03s   | 9m58s      | 9m57s   |
| 10a71839 (#265)     | 9m39s   | 7m36s   | **14m00s** | 10m19s  |
| 11cbfd95 (#266)     | 6m25s   | 9m03s   | **14m49s** | 10m39s  |
| c6e7b8f9 (#267)     | 6m36s   | 8m53s   | **14m54s** | 10m53s  |
| ae030ed2 (#268, PR) | 9m37s   | 8m53s   | **17m01s** | 11m32s  |

Since #265 shard 3 has been 14–15 minutes on three `main` runs in a row (and #267's PR rerun,
14m46s), then 17m01s; its job on #268 ran
17m40s with checkout, `npm ci` and the build. Each shard held 64 fixtures on #268, so the gap is cost,
not count. Which shard is slowest is this week's: `k mod N` moves every later row to another shard
when one is inserted ([plan 0509](../../plans/completed/0509-shard-check-nonvacuity-in-ci.md)'s
Decisions), so it was shard 2 on #260. The workflow's comment still says "About 10.5 min in CI at
the slowest shard" (`.github/workflows/ci.yml:125`), the drift
[bug 0378](../0378-ci-jobs-have-no-timeout.md)'s rule (a timeout set from a measured green run)
exists to stop.

#267's first attempt timed out on shard 3 from both causes at once: `actions/setup-node` took 10
minutes there (3 seconds on shard 1), a runner flake, and the shard then needed more than the
remaining 10. Its fixtures had run 9m47s and were four rows short.

## Cause

`selectShard` assigns fixture `k` to shard `k mod N` by position (`scripts/lib/nonvacuity-shards.mjs:53`);
a fixture's cost does not enter. On #268, each shard's fixture seconds, rebuilt from the log's
per-row timestamps:

| #268 shard | rows | fixture s | rows over 30 s (their s) | other rows' s |
| ---------- | ---- | --------- | ------------------------ | ------------- |
| 1          | 64   | 574       | 1 (73)                   | 501           |
| 2          | 64   | 530       | 1 (49)                   | 481           |
| 3          | 64   | 1,017     | **6 (531)**              | 486           |
| 4          | 64   | 689       | 2 (154)                  | 535           |

Without its heavy rows shard 3 costs what the others do: the whole imbalance is six rows.
`examples/md-fixtures-are-load-bearing` took 213 s (it prints its own time: 65 judgements proven
load-bearing both ways), then `corpus/record-mention/production-base` 87 s,
`arch/no-new-kernel-registry` 82 s, `corpus/record-mention/raised-from-zero` 58 s,
`arch/examples-md-public-blocks-only` 50 s and `corpus/record-mention/ts-archunit-skipped` 42 s (added
by [plan 0542](../../plans/completed/0542-this-repositorys-record-mentions-are-migrated.md)'s Phase 1).

The rows also cost more over time: at #265 shard 3 kept its 63 rows and went from 596 s to 837 s;
its corpus rows went from 294 s to 450 s, and the examples row grows with the examples it proves (40
judgements at 77–123 s, 65 at 180–213 s). And runners vary: c9e55336 and acfd806c ran the same
harness over the same examples, and shard 3 went 14m39s → 8m59s, its slowest rows scaling together.

## Fix

Chosen 2026-12-29, after shard 4 ran out of its 20 minutes on a slow runner and turned a sound pull
request red ([pull request 526](https://github.com/nielspeter/eess/pull/526)).

**Measured**, from the logs of the last six green runs (ids under Evidence): 306 rows, 76 or 77 to a
shard. Each shard's set-up is 32 to 50 s where a cache holds eess's library (once 422 s, six minutes of it
the checkout) and 156 to 317 s where it builds one. The run of the rows, by shard: 351 to 507 s, 314 to 521 s, 305 to 501 s and **574 to
803 s**. Runners differ by about 1.5 times. The slowest job was 18.2 minutes. Of a shard's rows:

- the first row that asks for an engine mutant waits for their library to be built: 166 s at the
  median, 213 s at most, in every shard. The log shows it as a dear `corpus/mermaid-parser/…` row;
  the row itself takes about a second;
- `examples/md-fixtures-are-load-bearing` takes 178 s (134 to 190), all of it in shard 4. It starts
  vitest 176 times: once for each of 22 examples and twice for each of their 77 judgements, and grows
  with every example;
- the next is `corpus/in-process-leak-caught`, 59 s; only three more are over 30 s; the 305 rows but
  that one sum to 1,031 s;
- the check at a shard's end that the corpus runs agree takes 23 s.

A row's cost was known to nothing that divides the rows: `selectShard` takes every N-th by position. Each
shard's report held it, read by nobody and kept a day.

**What each way would give**, the rows' measured times put through the division, in seconds of a
shard's run without its set-up. "Median" is each row at its median of the six runs, "slow" each at its
slowest; the last column is the median of the slowest shard after 20 rows of up to 12 s are put in at
random places, over 4,000 tries.

| way                                                              | shards, median                    | slowest | slow | 20 rows later         |
| ---------------------------------------------------------------- | --------------------------------- | ------- | ---- | --------------------- |
| as it was, 4 shards                                              | 435 · 415 · 392 · 723             | 723     | 809  | 643                   |
| a fifth shard alone                                              | 383 · 357 · 569 · 452 · 394       | 569     | 670  | 577                   |
| six shards                                                       | 333 · 339 · 328 · 617 · 356 · 371 | 617     | 705  | 543                   |
| by measured cost, 4 shards                                       | 491 in each                       | 491     | 590  | as fresh as the times |
| the dear row in 4 parts, 4 shards                                | 455 · 453 · 495 · 562             | 562     | 649  | 567                   |
| **that, and the mutants built in the library's folder** (chosen) | 364 · 362 · 404 · 471             | **471** | 532  | 475                   |
| that, and a fifth shard                                          | 298 · 328 · 359 · 335 · 379       | 379     | 448  | 420                   |

- **The dear row is four rows**, `examples/md-fixtures-are-load-bearing (1 of 4)` and so on, each over
  every fourth example. Consecutive rows go to different shards. An example is judged as before and in
  one part; nothing it held is lost, and an example added later joins a part by itself.
- **The mutants' library is built in the folder the shard has just built eess's library in**
  (`.github/workflows/ci.yml`). The profile is the same, so only the crates the mutants change are
  compiled again. Measured here once, on a busy machine: 363 s for the library, then 165 s for the
  mutants', 0.45 of it; in CI the two took about the same. Where a cache held the library there is no such folder and the
  build is whole, but then the set-up is some three minutes shorter.
- **By cost** was left: it is the evenest on the day it is measured, but the times are a second list
  that goes stale unseen, and shards that each read the last run's times can divide the rows by two
  different lists. **A fifth shard** was left: alone it leaves the dear row whole, and with the rest it buys a
  minute and a half for a fifth runner on every push. It is there to take if the rows grow.
- **It is said on every run**: the `nonvacuity` job prints a `shard times` line, each shard's time, the
  mutants' library in it, and the five dearest rows. It decides nothing, for a limit on a time would
  red a pull request for its runner. The comment in the workflow names that line and holds no number. The
  limit is on the whole job, and the set-up is not in that line; both the line and the comment say so.

The limit stays 20 minutes. By these times the slowest job is about 12 minutes at the median and 14 on
a slow runner, set-up included. That was computed before any run. The first run
([pull request 527](https://github.com/nielspeter/eess/pull/527), run 52506557090, no library in the cache) took 10m38s, 9m26s, 10m14s
and 12m40s; the rows 353, 317, 347 and 452 s of it, the mutants' library 44 to 57 s.

That every row runs in exactly one shard is proven where it was: `mergeShardReports`
(`scripts/lib/nonvacuity-shards.mjs`) reads what each shard ran, in the `nonvacuity` job that `main`
requires, and reds on a row in none or in two. That every example is proven is held beside it: each of the four
rows puts the examples it proved in its shard's report, and `unevenlyProven` compares them with the folder.

### What was written before the fix

A performance design, so a time-boxed spike comes first and brings a design back. Its
question: what keeps every shard well under its limit as rows are added and grow, across runner
variance? Totals frame it: #268's fixtures sum to 2,810 s, so a perfect split over four shards is
about 11.7 minutes each, and 1.6x variance puts that near 19. Candidates to measure, not choose:

- **Make the heavy rows cheaper or split them.** [Bug 0548](./0548-check-corpus-exits-on-a-second-list.md)'s
  fix runs `check-corpus.mjs` once per corpus row instead of twice, about half their cost (372–567 s
  of each shard on #268). The examples row is one row: no assignment can put less than its 213 s on
  the shard that gets it.
- **Assign by cost.** Each shard's report already carries per-fixture `durations`
  (`scripts/check-nonvacuity.mjs:6792-6828` as of 2026-11-27), kept one day (`retention-days: 1`); the logs carry
  per-row times for 90 days. It keeps [plan 0509](../../plans/completed/0509-shard-check-nonvacuity-in-ci.md)'s first property (the merge checks the partition from
  what each shard reports it ran, so a wrong assignment is red, never green) and weakens its second
  ("nothing is kept by hand"): a cost table is a second list, a fixture with no recorded cost needs a
  default, and the list's digest covers names only.
- **More shards**, or **a raised timeout**, which only moves the limit.
- **Say it on every run**: the merge has every shard's `durationMs` and prints none of it; printed
  against the timeout, this drift would show without reading CI by hand.

[Spike 0546](../../spikes/0546-where-a-corpus-check-spends-its-time.md) measured where a corpus check
spends its time and is the starting point.

**2026-11-27:** [bug 0548](./0548-check-corpus-exits-on-a-second-list.md)'s fix landed in
[PR #344](https://github.com/nielspeter/eess/pull/344): 46 terminal runs of `check-corpus.mjs` that
asserted only an exit are gone. One run each side, as job durations: 13m59s, 10m52s, 14m14s, 10m46s
before; 13m26s, 11m44s, 9m07s, 11m13s with the first 30 removed. One run is not this bug's five-run
criterion, so it stays Draft; the candidates above stand, less the first one's corpus half.

**2026-11-28:** [plan 0662](../../plans/completed/0662-the-corpus-rows-run-in-one-process.md) runs the corpus rows in the harness's process
([PR #346](https://github.com/nielspeter/eess/pull/346)). One run each side, as job durations:
10.4, 7.6, 9.8, 11.1 minutes before (run 45969038139); 12m40s, 7m06s, 8m07s, 7m06s after (run
46112549103), shard 1 on a runner 45% slower than before. The corpus rows fell from 1,343 to 599 s.
The "cheaper rows" candidate's corpus half is done; the examples row (four minutes on shard 1) is now
the largest single row. One run is not this bug's five-run criterion, so it stays Draft.

## Evidence

Runs (`gh api repos/nielspeter/eess/actions/runs/<id>/jobs`): main 40176679421, 40205617787,
40233126271, 40293435731, 40333280637, 40375964409, 40523499908, 40531301145; PR #267 40524730583
(attempts 1 and 2); PR #268 40575108272. Measured 2026-10-27.

2026-12-29: the green runs 52451060475, 52453484693, 52459400856, 52464502083, 52474782967 and
52485554248, each row timed by the log's own timestamps, and run 52496724032, whose shard 4 was
stopped at the limit.

## Verification

- [x] Each row's CI cost and the runners' variance are measured, and the ways to divide the rows compared
      by them (Fix, above). Done in this record, not in a spike of its own.
- [x] Done otherwise: this asked for five CI runs of the fix below a stated share of the limit, and for
      the slowest time in the workflow's comment. A bug closes with its pull request, and a time in a
      comment is what went stale. The times after are computed from six measured runs, and each run
      from now on prints its own.
- [x] Red first, `scripts/lib/nonvacuity-shards.test.mjs`: `test('the examples load-bearing check is rows in parts, each part in a shard of its own')`,
      `test('the merge says what each shard took and which rows cost most')` and
      `test('a merge of reports without a time says so and stays green')` fail on the harness as it was.
- [x] Every example is in one part: `test('the parts of a list hold every item exactly once')` asks the
      function that divides both the rows and the examples. By the count of folders the parts hold 6, 6, 5 and 5
      examples with 22, 10, 33 and 12 judgements, the 22 and 77 of the row before. The row's own function was run
      for parts 2 and 4 outside the harness: green, with those counts.
- [x] Every example is proven by one row, which the review of pull request 527 found held by nothing: with the first
      part in all four rows, everything stayed green and 16 of the 22 examples were proven by nobody.
      `test('an example that no row proved fails the merge')`, `test('an example that two rows proved fails the merge')`
      and `test('the same part in every row fails the merge, and so does a report that names no example')` are red on
      the harness as that pull request left it.

Deferred: none
