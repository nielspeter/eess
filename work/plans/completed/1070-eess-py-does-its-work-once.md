# Plan 1070: eess-py does its work once

## Status

- **State:** Done — built 2026-12-28 on `eess-py-parse-once`, its three pieces one after the other, and closed with the
  third. Before that: Ready, split from group A of [plan 1062](../1062-eess-py-after-its-first-release.md) the same day,
  with the measurements and the designs of
  [spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md) and
  [spike 0895](../../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md).
- **Priority:** Medium — time and memory. No verdict moves by any of it, and that is its first test.
- **Effort:** Small — three pieces, each a pull request of its own into `eess-py-next`, each about a day.
- **Created:** 2026-12-28
- **Context:** task 121 of [plan 0686](./0686-eess-py-the-python-dialect-on-the-native-engine.md),
  deferred past eess-py's first release by the owner's decision of 2026-12-27.

## Problem

[Spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md) measured where the time
and the memory of eess-py's rules go, on pydantic, on Django and on the largest project of the corpus.
Two things are done more than once and felt, and one thing is held that nothing uses:

1. A text is parsed again for each name asked of it
   ([bug 0896](../../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)): 5,114 parses
   beyond the facts' 2,922 on Django, at most 3.2 s of the 6.0 s that the first rule about imports judges for.
2. What each import names is worked out again by every later rule
   ([bug 0897](../../bugs/fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md)): 0.7 s
   of each later import rule on Django, 0.95 s of each later cycle rule.
3. The facts' vectors hold capacity no record uses: at most 75 MB of the 580 MB that Django's read holds,
   284 MB of the 1,740 MB of the largest project's.

Each figure is the share a thing had when it was measured, the most its cure removes.

## What every piece does

This is performance work, so each piece is a measurement before it is a change:

- **Before:** the spike's figures for the piece, taken again on the branch's own base, on the same
  projects, by the spike's own scratch timers and its example (kept outside the repository, never
  committed). What was run, and how long it took, is written in the bug.
- **The change**, held where the engine already holds a read: a fact of the text with the text's facts,
  or an answer in the run's `Memo`. No new cache.
- **After:** the same measurement, the same way. The peak memory before and after: a time gain bought
  with a larger peak is stated.
- **No verdict moves.** The recorded sets (`native/conformance/cases/py-rules`, `py-facts`), the sabotage
  matrix's `--check` and the random step answer exactly as before. An answer that moves ends the attempt
  for that piece: what is proven is kept, the rest is recorded in the bug.

## Piece 1 — a text is parsed once ([bug 0896](../../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md))

`bindings::binds_on_every_way` and `bindings::always_binds` each parse the whole text for one name. The
module's own statements, as that analysis reads them, are kept with the text's facts instead.

**Files changed:** `native/crates/eess-py-native/src/bindings.rs`, `facts.rs`, `modules.rs`, `disk.rs`, a
new module for the statements kept, and a test that counts the parses.

## Piece 2 — an import's readings are kept with the run ([bug 0897](../../bugs/fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md))

`Modules::readings` is answered again for each rule. The answer is kept in the run's `Memo`, by the file and
the import's place in it. The trap is an answer that read something of the rule's own and is handed to
another rule; the kept law of `random_rules.py` holds it.

**Files changed:** `native/crates/eess-py-native/src/modules.rs`, its tests, `tests/reads_once.rs`.

## Piece 3 — the facts' vectors hold what they use

`facts::read` shrinks its vectors to their length. Measured before it is claimed: an allocator may keep
what is given back. If the gain is small it is left, and recorded. Its pull request also measures the 200
bytes of how each reference and call resolved and records that as a Draft bug.

**Files changed:** `native/crates/eess-py-native/src/facts.rs`.

## Test inventory

- Piece 1: a test counts the parses of a text over several names asked of it (one); the recorded sets and
  the unit tests of `bindings.rs` unchanged and green.
- Piece 2: a test counts the readings worked out by a second rule on one handle (none); the kept law of
  `random_rules.py` green, and red with a rule's own names left in a kept answer; the memo's weight counts
  what is kept.
- Piece 3: the process's memory after the read, before and after.

## Out of scope

- The parse of a class's module for a name of its objects (`classes::stored`), which
  [bug 0896](../../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)'s root cause names and
  its design does not cover: measured in piece 1, and recorded.
- The graph of cycles kept between conditions: decided on the figure piece 2 measures
  ([spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md)).
- A cycle's way written whole
  ([bug 1029](../../bugs/1029-a-cycles-way-is-written-whole-however-long-the-cycle.md)), and a project judged
  without its packages
  ([bug 1028](../../bugs/1028-a-project-judged-without-its-packages-answers-hundreds-of-megabytes.md)).
- How each reference and call resolved, 200 bytes in every record: measured in piece 3, recorded, not built.

## Progress

- [x] Piece 1: [bug 0896](../../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md), fixed
      2026-12-28. On Django the first rule that asks about imports parses 3,260 texts where it parsed 8,036, and
      takes 2.0 to 2.4 s as the cycle rule where it took 5.8 to 6.0 s; every answer the same; the peak 4 MB more
      of 1,013 MB, and 20 MB more of 5,591 MB on the largest project, which gains nothing. The figures are the bug's.
- [x] Piece 2: [bug 0897](../../bugs/fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md), fixed
      2026-12-28. On Django a later import rule takes 0.15 to 0.17 s where it took 0.63 to 0.65 s, and a second
      cycle rule 0.42 to 0.45 s where it took 1.08 s; every answer the same. It is bought with memory: 78 MB more
      of 1,016 MB at the peak there, 235 MB more of 5,611 MB on the largest project. The graph of cycles is not
      kept, decided on the 0.42 to 0.45 s that is left. The figures are the bug's.
- [x] Piece 3: the facts' lists shrunk to what they hold, built 2026-12-28. Measured first, one engine with the shrink
      and without it: the lists held 99 MB that no record uses on Django and 352 MB on the largest project, and a third of
      that comes back to the process, for an allocator keeps the rest: what the read holds falls from 829 to 796 MB and
      from 1,912 to 1,803 MB, and the peak over the eight rules from 1,094 to 1,061 MB and from 5,847 to 5,732 MB
      (pydantic: 295 to 285 MB). No time is lost or won (the read of Django 1.55 to 1.67 s without, 1.61 to 1.68 s with),
      and every answer is the same. Small, and kept: it costs nothing. How each reference and call resolved, 248 bytes in
      every record, is measured and recorded, not built:
      [bug 1073](../../bugs/1073-how-each-reference-and-call-resolved-is-248-bytes-in-every-record.md).

What the three pieces leave, each recorded: the parse of a class's module and of a package's `__init__` for its own path
([bug 0896](../../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md), measured as nothing felt); a
module held once for the imports that name it
([bug 1072](../../bugs/1072-a-kept-reading-holds-each-module-it-names-whole-once-for-each-import.md)); the graph of cycles,
not kept, by decision ([bug 0897](../../bugs/fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md)).
