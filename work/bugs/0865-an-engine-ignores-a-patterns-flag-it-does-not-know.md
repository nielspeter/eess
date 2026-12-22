# Bug 0865: an engine ignores a pattern's flag it does not know

## Status

- **State:** Draft
- **Severity:** Low — no host writes one today: a JavaScript `RegExp` can hold only its own flags, and eess-py's builder
  takes no pattern. A second host that writes a flag of its own language (Python's `re.X`) gets a verdict on another
  pattern, which can be a pass, so it is fixed before one does.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 80
- **Reported:** 2026-12-22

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

Not built. `JsRegex::new` refuses what `RegExp` refuses: a flag that is not one of `dgimsuvy`, one written twice, and `u`
with `v`, naming the flags. It is the one place all the engines compile through, so the vendored crate stays as it is.

## Verification

- [ ] A unit test of `JsRegex::new` for each of the three, and the schema's refused flags refused by each engine in
      `native/crates/eess-seam/tests/seam/plan_values.rs`, where only the schema says it now.
