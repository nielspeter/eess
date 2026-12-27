# Bug 0855: a waiver after another instruction in one comment is dropped in silence

## Status

- **State:** Draft — recorded 2026-12-22 while building task 43 of
  [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), which says it for a `#`
  comment of a Python file. Measured for a `//` comment through the built `eess-ts check`.
- **Severity:** Medium — an honesty gap between a stated claim and its mechanism (`BUGS.md`'s Medium row), beside
  [bug 0421](./0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md): `docs/violation-reporting.md`
  says "A directive that cannot apply says so", and this one says nothing. No false green: the finding stays red.
- **Origin:** self-found · the reviews of [#398](https://github.com/nielspeter/eess/pull/398), which found it for a
  `#` comment, and its fix there.
- **Reported:** 2026-12-22

## Symptom

A comment that holds another tool's instruction first, and then the waiver, waives nothing, and nothing says so:

```ts
export function one(): void {
  // eslint-disable-next-line no-eval // eess-exclude demo/no-eval: read once
  eval('1')
}
```

The rule `demo/no-eval` reports the call. Its author wrote a waiver with a reason, and reads no word of it: not that
it was not read, nor how to write one. The same waiver as a comment of its own on that line waives the call.

## Reproduction

Not yet a test. Through the built `eess-ts check`, the function above beside a second one whose waiver is a comment of
its own: one violation (line 3), "1 finding suppressed by inline // eess-exclude comments" for the second, and no notice for line 2.

## Root cause

`scan_lines` (`native/crates/eess-kernel-native/src/exclusion_comments.rs`) reads what follows a line's first `//`, and a
directive only where that begins with `eess-exclude`. A line that holds the word and no directive falls through. Where a
dialect lends the comments its lexer found (`parse_lexed_comments`, eess-py's), such a comment is a warning
(`WarningKind::Unread`), which the filters say to the rule whose id it names; for a text the kernel masks itself it is
not made, since each new word on stderr is one that every eess-ts user may read.

## Fix

Not decided. The mechanism is there: `Scan::not_read` called for a masked line too. What has to be settled first is what
counts: a prose comment that quotes the syntax (`// see the // eess-exclude form`) names no rule of the run, so the
filters' test of the id keeps it quiet, but a comment that quotes a real rule's id would be told that it waives nothing.
The recorded stock answers say nothing here, so the notice is a decided answer that names this record.

## Verification

- [ ] Red first through `eess-ts check`: a waiver after `eslint-disable-next-line` in one comment is said to waive nothing,
      with how to write one.
- [ ] A comment that names no rule of the run gets no notice.

Deferred: none
