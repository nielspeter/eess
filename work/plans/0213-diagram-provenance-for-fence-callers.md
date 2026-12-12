# Plan 0213: a fence caller should not have to re-attribute every violation

## Status

- **State:** Draft — **blocked on [bug 0211](../bugs/0211-diagram-sniffs-its-input-and-reads-arbitrary-files.md)**,
  and reshaped by it. Review found `diagram()`'s path-vs-source dispatch is unsound, so
  the entry point has to be split for correctness anyway; this plan is what that split
  should hand the caller, not a separate overload bolted onto the sniff.
- **Implements:** [proposal 006](../proposals/006-mermaid-beyond-classdiagram.md)
- **Priority:** Medium — every current and future fence consumer hand-rolls the same
  workaround, and the workaround is lossy (below).
- **Effort:** Small — two packages. This plan **adds and consumes** the `provenance`
  parameter (`eess-mermaid`) and rewires the caller (`eess-crossvalidate`). Adding an
  optional parameter is **additive**: a minor, not a break — the break is [bug 0211](../bugs/0211-diagram-sniffs-its-input-and-reads-arbitrary-files.md)'s split,
  declared by its changeset. This plan needs **its own** changeset naming both packages;
  `check:release` is diff-scoped, so "declare nothing because another record declared the
  break" would red its own PR. An earlier draft said exactly that.
- **Created:** 2026-08-22

## Problem

`diagram(fenceString)` parses a lifted fence today, but returns a project with
`filePath: undefined`. So every violation from it is attributed to `<inline>`
(`packages/mermaid/src/conditions/class.ts` line 14 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-mermaid-native/src/rules.rs`) — `file: c.project.filePath ?? '<inline>'`)
with a line number that is an offset into the fence body, pointing at nothing on disk.

`md-mermaid` works around it by re-attributing inside `identify`:

```ts
identify: (c) => ({ name: c.name, file: doc.file, line: block.line })
```

Two costs:

1. **Every fence consumer must know to do this**, and the next one will forget. The
   workaround is a comment in one file, not a property of the API.
2. **It is lossy.** It reports the _fence opening line for every class_, discarding the
   per-class line the AST already has. So a diagram with twenty drifted classes points
   twenty findings at one line.

Under [ADR-009](../../adr/009-agent-first-failure-surfaces.md) that is an attribution failure in the dialect's own front door: a finding an
agent cannot act on.

## Approach

[Bug 0211](../bugs/0211-diagram-sniffs-its-input-and-reads-arbitrary-files.md) splits `diagram()` because content sniffing is unsound, leaving a source parser
that takes `(text)`. This plan adds provenance to it **and consumes it in the same
delivery** — an accepted-and-ignored parameter is worse than none:

- the **path loader** reads a file and sets `filePath` as it does now;
- the **source parser** takes `(text, provenance?)` where provenance carries `{ file, line }`.

With `line` treated as an **offset**, a class at body-line _n_ reports
`docs/architecture.md:line + n` — precision no consumer has today, and strictly better
than the workaround it replaces.

**One naming hazard, called out because it is silently wrong if fumbled.** `line` is
ambiguous between "the line the fence opens on" and "the line the diagram body starts on".
`packages/md/src/model/document.ts:41` documents `MdCodeBlock.line` as the 1-based line
where the fence _starts_, so the arithmetic is `line + n`, not `line + n - 1`. Name and
document the datum precisely.

## Verification

- [ ] A violation from a fence reports the markdown file and the **class's own** line,
      not the fence opening line.
- [ ] Mutating the provenance to a constant reds a fixture. [Bug 0209](../bugs/fixed/0209-md-mermaid-crashes-on-a-non-classdiagram-fence.md)'s matrix already has
      the half of this shape that works (`parse-error line → 1` reds 1 test).
- [ ] The standalone-`.mmd` path still reports `filePath` unchanged.
- [ ] `md-mermaid`'s `identify` workaround is removed, and its findings get _better_
      attribution than before — that is the regression test that this was worth doing.

## Files Changed

- `packages/mermaid/src/parser/` — the `provenance` parameter and the `line + n` arithmetic
- `packages/mermaid/src/conditions/class.ts` — `file`/`line` from provenance when present
- `packages/crossvalidate/src/md-mermaid.ts` — remove the `identify` re-attribution
- `packages/crossvalidate/tests/` — fixtures
- a changeset: `@nielspeter/eess-mermaid` minor (additive parameter),
  `@nielspeter/eess-crossvalidate` patch (attribution output changes — consumer-observable,
  so not `none`)

## Out of Scope

- **The sniffing defect itself** — [bug 0211](../bugs/0211-diagram-sniffs-its-input-and-reads-arbitrary-files.md).
  This plan consumes its fix; it does not duplicate it. Sequence 0211 first.
- Whether `diagram()` keeps its name once it is one loader among several. Raised by review
  as a fifth open question on [proposal 006](../proposals/006-mermaid-beyond-classdiagram.md); not settled here.
