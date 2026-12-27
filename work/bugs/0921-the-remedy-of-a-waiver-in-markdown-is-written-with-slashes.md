# Bug 0921: the remedy of a waiver in Markdown is written with `//`

## Status

- **State:** Draft
- **Severity:** Low — the verdict is right and the line it says to write does waive, but it is a line every reader of the
  document sees
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 114, eess-md's
  sentences in Python's words
- **Reported:** 2026-12-23

## Symptom

A Markdown file waives a finding in an HTML comment that gives no reason. The remedy says to write it as a comment of
TypeScript's:

```text
Fix: Add a reason: // eess-exclude docs/links: <why>. A reason is prose and nothing verifies it, …
```

The author wrote `<!-- eess-exclude docs/links -->`. The line the remedy gives waives as well, since the kernel reads both forms in a
file that is no code. But in Markdown it is no comment: it is a paragraph of the page. The same in TypeScript and in Python, and in
eess 8595143 (before the native engine). The notices of a region that names no rule, and of one without a reason, are written the
same way.

## Reproduction

```text
# A

<!-- eess-exclude docs/links -->
[b](missing.md)
```

```ts
import { corpus, links } from '@nielspeter/eess-md'

const rule = links(corpus({ roots: ['docs/**'] }))
  .should()
  .resolve()
rule.rule({ id: 'docs/links' }).check()
```

## Root cause

`parse_classified` (`native/crates/eess-kernel-native/src/exclusion_comments.rs`) looks for the directives after one introducer and
in the HTML forms, and writes every sentence with that introducer, `//`, whichever form the directive had.

## Fix

Not built. A directive found in an HTML form is one whose sentences are written in it, closed with `-->`. The recorded answers of eess
8595143 hold today's sentence, so each that changes is a decided answer.

## Verification

- [ ] The remedy of the reproduction is `<!-- eess-exclude docs/links: <why> -->`; red before the fix.
- [ ] A directive after `//` in a Markdown file keeps its sentence, and so does every file of code.
