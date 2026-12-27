# Bug 0856: an eess-py reason is parted in a name that holds a backtick, and says a call in more than one way

## Status

- **State:** Draft — recorded 2026-12-22 from the architecture review of task 43 of
  [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) (its findings 7 and 8), which ran the
  first half. The second half is read off the source.
- **Severity:** Medium — an honesty gap (`BUGS.md`'s Medium row): a finding says something else than what it found. No
  false green: the finding stays red, and nothing suppresses it. Measured reach: none of the 103,841 Python files of
  this machine's interpreters and package caches has a backtick in its name.
- **Origin:** self-found · the review of the pull request that built task 43
- **Reported:** 2026-12-22

## Symptom

**A name parts the text.** eess-py writes why it cannot judge something as one text, "why; what to do", and parts it at
the first `; ` outside backticks: the first part is the finding's message, the second begins its `Fix:`. A path from the
project stands in that text between backticks, and may hold one itself:

- The file ``app/a`; b.py``, which Python cannot parse: the message is "`` `app/a` ``" and no more, and the `Fix:` begins
  "B.py` cannot be parsed: a syntax error".
- The folder ``app/gen`; v2``, which bears the name of a package that is not installed: the message ends "though the
  project's `app/gen`", and the `Fix:` begins "V2/absentlib.py` bears the name".

**A call is said in more than one way.** Four reasons hold `project(root=…)` as a literal, Python's spelling, whatever the
host that sent the rule; the same option is said by `Words::option_of` elsewhere. Three more places write
`format!("{}()", words.step(…))` beside `Words::called`. Only Python sends eess-py rules today, so nobody reads the wrong
one; a TypeScript host would read Python's.

## Reproduction

Not yet a test. A project with one file of each name above and the rule
`modules(project()).should().not_import(modules_named("json"))`.

## Root cause

`words::parted` (`native/crates/eess-py-native/src/words.rs`) counts the backticks before each `; `, so a name that comes
from outside can decide where a text of eess-py's own is parted. The reasons are made in `modules.rs`, `bindings.rs`,
`resolve.rs`, `imports.rs` and `project.rs`, each as one text. The literals are `imports.rs`'s `TOO_MANY`,
`turns_on_the_roots` and `why_open`, and `modules.rs`'s `readings`.

## Fix

Each reason as a pair of texts, why and what to do, made where the reason is made, so that nothing parts a text after it was
said; `words::parted` is then deleted. And one way to say a call: `called` and `option_of`, the reasons that name an option
given the rule's `Words`.

## Verification

- [ ] Red first: both names above, each cause's message whole and its `Fix:` beginning with what to do.
- [ ] No reason is one text to be parted: `words::parted` is gone.
- [ ] A test of the source: no text of the crate holds `project(` but where `Words` makes it, and a rule sent with no `host`
      reads `project({ root })`.

Deferred: none
