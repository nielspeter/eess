# Bug 0638: eess-ts's `generateBaseline` drops a configuration finding without a word

## Status

- **State:** Fixed — 2026-12-23, on `eess-ts-bugs-0812-0905-0638`: eess-ts's `generateBaseline`
  writes what a baseline can accept, prints each configuration finding, and returns them as `refused`.
  It does not throw, so the script still exits 0 (see "What stays").
- **Severity:** High — a false green: the same defect as [bug 0595](./0595-generate-baseline-drops-a-configuration-finding-without-a-word.md), on eess-ts's own copy, which is
  the route the docs teach.
- **Origin:** self-found · the build review of [bug 0577](./0577-a-preset-under-report-warn-exits-0-on-a-configuration-finding.md), [bug 0586](./0586-the-kernels-collect-violations-swallows-a-configuration-error.md) and [bug 0595](./0595-generate-baseline-drops-a-configuration-finding-without-a-word.md), 2026-11-07.
- **Reported:** 2026-11-07 · **Fixed:** 2026-12-23

## Symptom

A rule that could not judge (its selector matched nothing, an instrument of its own failed) gives a
configuration finding, marked `bypassFilters`, which no baseline accepts. eess-ts's
`generateBaseline` left it out of the file, returned a `BaselineDelta` that does not say so, and
printed nothing. Measured on 1.0.5 from npm, over a rule whose selector matches no class and one with
eight violations: `{"after":8,"added":8,"removed":0,"priorUnreadable":false}`, nothing printed, exit 0.
A script that writes its baseline this way reports success over a rule that enforces nothing.

`eess-ts baseline` was not affected: the command lists what it could not baseline and exits 1. A
script was: `docs/core-concepts.md` ("Baseline Mode") teaches `collectViolations` with
`generateBaseline` as the programmatic route. The kernel's copy printed and threw since
[bug 0595](./0595-generate-baseline-drops-a-configuration-finding-without-a-word.md), so the family's
two `generateBaseline`s disagreed.

## Root cause

The two share one writer in the native kernel
(`native/crates/eess-kernel-native/src/baseline.rs`), and only the kernel's exported function reported
what the writer left out. eess-ts's (`generate_baseline` in
`native/crates/eess-ts-native/src/called.rs`) returned the writer's delta as it was.

## Fix

- What the kernel's prints is a function of its own (`say_refused`): each configuration finding with
  its `Fix:` line. Both exported functions use it, after the file is written.
- eess-ts's delta has an optional member `refused`, which holds the caller's own findings that were left
  out. It is there only where there are any, so a delta of a run that judged everything is as before.
- **The command prints each once.** `eess-ts baseline` calls the writer and lists what was refused
  itself, with the rule file it came from, so it does not pass through that function.
- **The recorded cases.** Stock's two answers over a configuration finding, which say nothing of it,
  stay recorded: `7c0af61823e0` in `native/conformance/cases/functions/eess-ts/generateBaseline.json`
  and `generateBaseline #72` in `native/conformance/cases/ts-called/stock-8595143.json`. Native's are
  pinned under this record in the `decided.json` beside each.

**Other dialects.** eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate have no
`generateBaseline` of their own; the kernel's was right already.

**Not closed here:** `collectViolations` hands on a builder's findings without its evidence, so a
builder of the caller's own that examined nothing and returns a bare empty array leaves nothing to
print. That is [proposal 011](../../proposals/011-core-name-the-evidence-gate.md)'s ask C, held.

## What stays

**The script itself still exits 0.** `generateBaseline` returns, where the kernel's own throws and
`eess-ts baseline` exits 1, so a script nobody reads the output of still ends as if all was well. That is
[bug 0917](../0917-a-script-that-writes-a-baseline-over-a-rule-that-could-not-judge-exits-0.md), for the
next major that is due anyway.

**Why it does not throw.** A call that returned and now throws is a break, and from 1.0 a break is a
`major` (`RELEASING.md`). It was built that way first, and the review measured what the break would buy:
the gap never reaches a green check. Over the file such a script writes, `eess-ts check --baseline` exits
1 and names the rule, on 1.0.5 already, because no baseline accepts a configuration finding. A major
would have kept this fix, and those of [bug 0812](./0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md)
and [bug 0905](./0905-a-loop-in-a-loop-forgets-its-count-and-never-ends-or-matches-otherwise.md), from everybody on `^1.0.0`, for a check that fails either way.

## Verification

- [x] Red test first: eess-ts's `generateBaseline` over a configuration finding from a real rule
      returns it as `refused`, prints it once, and still writes the rest
      (`packages/ts/tests/helpers/generate-baseline-refuses.test.ts`). Red on 1.0.5's engine, green after.
- [x] `eess-ts baseline` prints each refused finding once: same file, through the built CLI. Green
      before and after.
- [x] Where every finding can be accepted, the delta has no `refused` and nothing is printed: same file.

Deferred: the script's exit code →
[bug 0917](../0917-a-script-that-writes-a-baseline-over-a-rule-that-could-not-judge-exits-0.md).
