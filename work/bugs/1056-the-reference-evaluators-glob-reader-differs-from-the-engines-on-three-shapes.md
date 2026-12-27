# Bug 1056: the reference evaluator's glob reader differs from the engine's on three shapes

## Status

- **State:** Draft. Measured, not designed.
- **Severity:** Low. No verdict of eess-py's is wrong by it: the engine's reader is the kernel's, held against picomatch by its own cases. It is the oracle of eess-py's recorded rules (`native/conformance/record/py/rules.py`) that reads otherwise, so a rule of one of these shapes could not be recorded: the engine would differ from the recorded answer, and the comparison would be red. No recorded rule has one.
- **Origin:** review · the third enforcement review of the second pull request of task 107 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its S4, and the comparison run to close it, 2026-12-27
- **Reported:** 2026-12-27

## Symptom

The evaluator's `glob_regex` and the kernel's `Glob` were each asked which of 144 paths (16 files under each of 9
folders) they match, for 18,258 globs: those of the file of shapes that the gate of
[bug 1055](1055-a-dead-glob-walks-every-folder-left-out-whatever-it-names.md) was held over, and thirteen more that hold
a `|` outside any group. Neither refuses a glob of them. They agree on 17,769 and differ on 489:

- **457 begin with `././`.** The evaluator takes one leading `./` off, the engine every one: `././env/**` matches
  `env/x.py` in the engine and nothing in the evaluator. (A dead glob written so is told of the second `./` by the
  kernel's reading of its text; a glob that matches is not.)
- **28 end in a slash and two stars, after a name that ends in a star** (`env/*/**`, `*/x**/**`, `**/e*/**`). The evaluator lets that ending
  match nothing, so `env/*/**` matches `env/x.py`; the engine does not, as picomatch does not after a star.
- **4 open with `!(…)`** (`!(app)/lib/**`, `!(node_modules)/**/legacy.py`, each also after `./`). The engine matches
  under a folder whose name starts with a dot (`.hidden/lib/site.py`); the evaluator does not.

A `|` outside any group is read alike by both since that pull request (two rules of the recorded set `bounds` hold it),
and so are the escapes and the classes it mended.

## Why no test holds the two readers together

The evaluator is Python and the reader is Rust: a comparison needs the evaluator's answers recorded in a file and a test
of the crate that reads it, which would be red today on the 489. The gate's two tests compared each reader with its own
gate, never one reader with the other, and went out with the gate.

## Fix (not designed)

Mend the three shapes in `glob_regex`, the recorded sets run again byte for byte; then record the evaluator's answers
over a generated alphabet and hold the kernel's reader against them in eess-py-native's tests.

## Verification

- [ ] When fixed: the comparison above, kept as a test, has no difference; and the recorded rule sets are unchanged.
