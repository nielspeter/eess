# Bug 0905: a loop in a loop forgets its count, and never ends or matches otherwise

## Status

- **State:** Fixed — 2026-12-23, on `eess-ts-bugs-0812-0905-0638`: upstream's own repair of the
  matcher, taken into the vendored crate as patch 4.
- **Severity:** High — **false green**, and a run that never ends; both in every dialect, and
  released (eess-ts 1.0.5 and before). A pattern with a repeated group inside a repeated group could
  match a text JavaScript says it does not: a condition passed that should fail, a selector took too
  many subjects, an exclusion waived another finding, and nothing said so. It could miss one it
  matches. Or the rule never ended and took ever more memory, naming no rule and no pattern.
- **Origin:** self-found · the review of the patterns of
  [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), which found the
  run that never ends; the wrong matches were found measuring it.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

**It matches too much.** Where the inner group has a longer and a shorter way:

| pattern                          | text        | Node | eess 1.0.5 |
| -------------------------------- | ----------- | ---- | ---------- |
| `^(?:(?:aa\|a)?){2}$`            | `aaaaa`     | no   | **yes**    |
| `^(?:(?:(?:a\|c)?b\|abb)?b){2}$` | `abbbbbb`   | no   | **yes**    |
| `^(?:a(?:a\|aab){0,2}?){2}$`     | `aaaabaaaa` | no   | **yes**    |

The first takes four letters at most, and in eess-ts 1.0.5 from npm
`classes(p).that().haveNameMatching(/^(?:(?:aa|a)?){2}$/)` selects a class `aaaaa`.

**It never ends.** Where the inner group can match nothing and the text does not match. Node says
`false` at once to each:

| pattern                     | text         |
| --------------------------- | ------------ |
| `^(?:(?:a\|)*)+$`           | `aab`        |
| `(?:(a\|)?)*b`              | `aaaac`      |
| `^((app\|lib\|)?/?)*\.txt$` | `app.models` |

In eess-ts 1.0.5, `haveNameMatching(/(?:(a|)?)*b/)` over a class `aaaac` had not ended after 12 s.

**A path glob does it too**, where one extglob stands inside another: picomatch makes such a pattern of
it. `resideInFile('**/src/+(b|?(*(a)|b)).ts')` over a project with a `src/aac.ts` had not ended after
8 s in eess-ts 1.0.5; now it passes the file over, as picomatch does. The review ran picomatch's own
patterns: of 900 random globs of that shape 17 never ended and 1 answered wrongly before, and none
after; of 1,500 ordinary globs (`**`, `{a,b}`, `*(a|b)`, `!(a)`) none did either.

**It misses.** Rarer: `^(()(?:a(?:|ab??|bab){1,3})+){2}\w{0,1}` did not match `aab`, and Node matches
its first three letters. Of 2,400 small patterns built from two nested groups over 62 texts, 8
matched too much, none missed, and 537 had not ended after 40 ms.

## Reproduction

Red first, on 1.0.5's engine:

- the matcher beside Node: `native/crates/eess-kernel-native/tests/js_loops.rs` ·
  `loops_in_loops_answer_as_node_does`, 408 patterns whose answers (the match and every capture) were
  recorded from Node by `js_loops/record.mjs`. It names each answer that differs, and fails a pattern
  that has not answered in 5 s in place of waiting for it;
- through a rule of eess-ts: `packages/ts/tests/predicates/a-loop-in-a-loop-in-a-name-pattern.test.ts`,
  the wrong selection, and the run that never ends in a process of its own, stopped after 20 s;
- through eess-mermaid and eess-md, which hand their patterns to the same matcher:
  `packages/mermaid/tests/builders/class-rule-builder.test.ts` and `packages/md/tests/sections.test.ts`.

## Root cause

`EnterLoop` in `native/vendor/regress/src/classicalbacktrack.rs` set the loop's count of rounds to
zero, and left nothing on the backtrack stack to set it back. When a loop is inside another, the outer
loop's next round enters it again. If that round fails, the matcher goes back into the inner loop's
earlier round, and found the count zero in place of the rounds already made. So the inner loop went
round again: past its maximum, which matches too much; or for ever where a round takes no character,
for the check that ends such a loop (ECMAScript's RepeatMatcher: once the minimum is met, a round that
takes nothing is no round) reads that same count.

The vendored crate is regress 0.12.0, the newest release. Its repository repaired this on 2026-10-17,
as a hang (`941e2d8312`, "Fix a hang in certain nested loops"), and has not released since.

## Fix

Upstream's commit, whole and with its own test, as `eess-native patch 4` in `native/vendor/regress`,
listed where that crate is patched (`native/Cargo.toml`). It was compared with the commit in
upstream's repository before it was taken, and applies to the vendored file as it is. `run_loop` is
given the round it is at, zero from `EnterLoop`, so the loop's data is overwritten only after it has
been pushed for the way back; a resumed lazy loop puts back the count it found. No newer version of the
crate is taken.

**Each of its changes is held by a test.** The review put one line of it back (what a lazy loop keeps to
be resumed with, `EnterNonGreedyLoop`'s `data`), and every test stayed green, upstream's own too, while
`^(?:(?:ab){0,2}?c)+$` no longer matched `ababcababc`. 1.0.5 matches it, so it was no part of this bug,
but the patch is carried by hand and can lose a line. That pattern is now one of the recorded ones: red
with the line put back, green with the patch.

**Measured beside Node's `RegExp`**, the match and every capture, on random patterns of optional
groups, empty alternatives and nested loops, greedy and lazy, with captures and back-references, each
over ten short texts:

| 3,000 patterns         | before | after |
| ---------------------- | ------ | ----- |
| had not ended (250 ms) | 272    | –     |
| had not ended (3 s)    | –      | 1     |
| an answer not Node's   | 7      | 6     |

After it, 80,000 more: 13 had not ended in 3 s, and 231 gave an answer that is not Node's.

- **Every pattern that still differs, all 237, refers to a group from inside that group** (`(a|a\1)`):
  another cause, with its own repair upstream and its own record,
  [bug 0908](../0908-a-back-reference-inside-its-own-group-reads-a-capture-the-matcher-took-back.md).
  With that repair too, none differed.
- **What was right before and is not now: one answer**, of the 407 wrong ones those 237 patterns still
  give. Its pattern holds such a back-reference, and the two faults had cancelled each other there.
- **Each of the 14 that took more than 3 s ended**, the longest after 33 s. They are exponential
  patterns, which have no limit in JavaScript either; none is without end.
- **Nothing recorded changed.** The 369 patterns in the recorded cases (`native/conformance`), over
  1,607 of their texts, gave the same 592,983 answers before and after.

**Every dialect is reached**: each hands its patterns, and those of `.excluding()`, to this one matcher.

## Verification

- [x] The patterns above red before the patch and green after, beside Node's recorded answers, in a
      test with a limit of time.
- [x] A rule of eess-ts, of eess-mermaid and of eess-md red before it and green after.
- [x] A random comparison with Node: the recorder is kept beside the test and makes any number of
      patterns from a seed; the test reads another set through `EESS_JS_LOOPS`.
- [x] No recorded answer of any dialect changed.

Deferred: none
