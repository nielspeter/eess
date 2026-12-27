# Bug 1019: A scenario or a class is named to a function by its place, and read a second time to find it

## Status

- **State:** Draft
- **Severity:** Low, and not reproduced: the two reads are milliseconds apart, inside one `check()`. A file that changes between them and leaves as many scenarios hands a function another scenario than the engine judged.
- **Origin:** self-found · building task 85 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-25

## Symptom

eess-gherkin's and eess-mermaid's engines name an element to a function by its index among those they read. TypeScript finds it
in the list it read when `features()` or `diagram()` was called; Python reads the list of the engine when the first call comes
(`eess_gherkin._runtime._scenarios`, `eess_mermaid._runtime._classes`). An index past the end is a fault by name
(`element-not-read`); one within it is taken.

## What would have to be true

For a function to be handed another element than the engine judged, all of these: (1) a rule of eess-gherkin's or eess-mermaid's
has a function of the author's; (2) a feature file or the diagram is written to after the engine read it for that rule and before
the rule's first call of a function, a few milliseconds within one `check()`; (3) what was written changes which element stands at
a place and leaves at least as many (one fewer, and the place past the end, is a fault by name). Then the function answers of the
new element and the engine applies the answer to the old one. A file changed before or after the `check()` is read the same by
both. So it needs a writer that runs beside the check: a formatter on save, a generator in the same build step, a test that writes
its own feature files in another thread. TypeScript has the same form with a wider window: its list is read when `features()` or
`diagram()` is called, and the engine reads again when the rule is judged.

## Root cause

The call names a place, not the element: `{"call": "test", "elements": [0, 1]}` (`recorded_rule.rs`), where eess-md's and eess-py's send what they read.

## Fix

Not built. The engine sends each element's view with the call, as eess-md's does, to a host that says it is not TypeScript; or the two reads are held to one key of what was read, as a corpus is.

## Verification

- [ ] A feature file rewritten between the engine's read and the host's is a fault by name, or cannot happen.
