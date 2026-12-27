# Bug 0865: an engine ignores a pattern's flag it does not know

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-patterns`: the kernel refuses what `RegExp` refuses of a pattern's flags, in every dialect.
- **Severity:** Low — no host writes one today: a JavaScript `RegExp` can hold only its own flags, and eess-py's builder
  takes no pattern. A second host that writes a flag of its own language (Python's `re.X`) gets a verdict on another
  pattern, which can be a pass, so it is fixed before one does.
- **Origin:** self-found · [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 80
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

`classes(project).that().haveNameMatching({ regex: '^foo$', flags: 'x' }).should().notExist()`, sent as a plan over a
class `Foo`: judged, no finding. With `flags: 'i'`, which the author of `x` for "verbose" may have combined it with, one
finding. eess-mermaid's and eess-md's engines answer the same way, and so does eess-ts's `excluding()`, whose report then
prints the pattern as `/^foo$/x`. `u` and `v` together, which JavaScript refuses to build, are judged too.

The plan's schema refuses both since task 80 (`plan-pattern`, `native/conformance/eess-plan-1.schema.json`), but no
engine reads the schema: it is held by tests.

## Root cause

`Flags::new` (`native/vendor/regress/src/api.rs`) skips what it does not know, as its comment says, and
`JsRegex::new` (`native/crates/eess-kernel-native/src/jsre.rs`), which compiles every pattern of a plan, hands it the
flags as they came, less `g`, `y` and `d`.

## Fix

One function compiles a rule's pattern for each of the family's matchers, `eess_kernel::jsre::compiled`
(`native/crates/eess-kernel-native/src/jsre.rs`), and refuses a flag that is not one of `dgimsuvy`, one written twice, and
`u` with `v`. The record said `JsRegex::new` compiles every pattern; it does not: eess-md and eess-crossvalidate compile
with `jsre16::Re`, which dropped every flag it did not know, and eess-md's mentions with a third, so all three now ask that
one. The vendored crate stays as it is.

**eess-ts, eess-md and eess-mermaid do not change for a rule written in TypeScript**: `RegExp` has refused these flags
before a rule holds them. Each of the 1,739 patterns the recorded cases hold (256 with flags) is read, and no recorded
answer changed.

## Verification

- [x] `a_pattern_no_engine_can_read_is_refused_and_never_read_as_another_languages`
      (`native/crates/eess-seam/tests/seam/plan_values.rs`) sends each of the three to eess-ts, eess-mermaid and eess-md:
      judged before, refused now. `every_recorded_pattern_is_read`, beside it, holds the second paragraph above.
- [x] Three rows of the sabotage matrix (`native/crates/eess-py-native/tests/sabotage.py`), one for each flag check.
