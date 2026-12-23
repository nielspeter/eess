# Bug 0858: a rule that examined nothing is told so in words that no Python author has, and not which filter kept nothing

## Status

- **State:** Draft — recorded 2026-12-22 from the adopter's review of task 43 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md) (its finding 3); built with task 42
- **Severity:** Medium — an honesty gap (`BUGS.md`'s Medium row): the advice, followed as it is written, turns a mistyped
  decorator's rule green. The finding itself is right, and red.
- **Origin:** self-found · the review of the pull request that built task 43
- **Reported:** 2026-12-22

## Symptom

`except_handlers(p).that().catch_broadly().should().not_be_silent()` over a module whose one broad handler was made narrow, as the
rule's own `Fix:` says to:

```
this rule examined zero units. Find the cause before acting, since each has its own fix: a dead selector or an empty
project (widen the selection, or load the source); subjects written in a form this rule does not read, such as links in a
syntax it does not parse (write them in a form the rule reads); a rule that never reaches its own examining seam (fix the
rule); or a source that is legitimately empty right now, and only then declare it with .expect_empty(). Do not suppress this finding.
```

494 characters and no `Fix:` line. "Links in a syntax", "examining seam" and "units" mean nothing to a Python author, and the right
answer is the last of the guesses. A mistyped `have_decorator("click.comand")` gets the same text, with no word about
`click.comand`: there `.expect_empty()`, as told, turns the typo green.

## Reproduction

Not yet a test. The two rules above, each over a project of one file.

## Root cause

The text is the kernel's, one for every dialect (`eess-kernel-native`), which knows only that nothing was examined. The engine
knows which filter kept nothing, of how many subjects and files.

## Fix

The kernel lets a dialect say its reason. eess-py says which filter kept nothing, of how much, and what to do:

```
no except handler in the N files read passes catch_broadly(), so this rule checked nothing
Fix: If that is how it should be, add .expect_empty(). If not, correct the filter.
```

And of a decorator that nothing has: "no function is decorated with click.comand". eess-ts's text does not change.

## Verification

- [ ] Red first: each rule above names the filter that kept nothing, and how many files were read.
- [ ] A request with no `host`, and each other dialect's, says what it said.

Deferred: none
