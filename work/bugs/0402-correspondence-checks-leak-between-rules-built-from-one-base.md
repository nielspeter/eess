# Bug 0402: correspondence checks leak between rules built from one base

## Status

- **State:** Draft — reproduced 2026-10-07 against this repo's build at `9d18f0e`. No red test yet.
- **Severity:** Medium — a false red with a false attribution ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 2). A rule reports a
  finding from a check it never declared, under its own id, so its author goes looking for a fault
  in the wrong rule. Exposure is user-written rule code: every shipped consumer builds a fresh
  `correspondence()` per rule (`packages/crossvalidate/src/md-ts.ts` line 190 at 8595143,
  `packages/crossvalidate/src/md-mermaid.ts` line 126 at 8595143, `packages/crossvalidate/src/mermaid-ts.ts` line 64 at 8595143),
  and no rule file in this repo derives two rules from one base.
- **Origin:** self-found · architect review of [proposal 013](../proposals/promoted/013-md-a-declared-relation-is-reciprocated.md), 2026-10-07.
- **Reported:** 2026-10-07

## Symptom

```ts
import { correspondence } from '@nielspeter/eess'
const side = (label: string, names: string[]) => ({
  elements: names.map((name) => ({ name })),
  label,
  identify: (e: { name: string }) => ({ name: e.name }),
})
const base = correspondence({ left: side('l', ['x']), right: side('r', ['x', 'y']) }).should()
const a = base.beComplete({ direction: 'left-to-right' }).rule({ id: 'a/left-only' })
const b = base.beComplete({ direction: 'both' }).rule({ id: 'b/both' })
export default [a]
```

Only `a` is exported, and `a` checks left to right, where `x` has its match. `eess-ts check` reports
`r "y" has no matching l`: the right-to-left half of `b`'s check, reported by `a`. Exit 1. With
`--format json` the finding carries `"ruleId": "a/left-only"`; the default terminal output prints
`Rule: correspondence` with no id, so there the mix-up is hidden rather than misattributed.

## Reproduction

The rule file above, run with `node packages/ts/dist/cli/bin.js check <file>` from a directory that
links `@nielspeter/eess` and `@nielspeter/eess-ts` to this repo's packages. About 25 ms.

## Root cause

At the native cutover the shared list is still the host glue's: packages/core/src/correspondence.ts
`_checks` (about line 97), pushed by beComplete() and preserveRelations() (about lines 118-132),
which return this. The crossvalidate presets no longer build a correspondence() in TypeScript
(md-ts.ts, md-mermaid.ts, mermaid-ts.ts call eess-crossvalidate-native), so the fix is the host
glue's copy alone.

`CorrespondenceBuilder` keeps its checks in a mutable array field
(`packages/core/src/correspondence.ts` line 88 at 8595143), and both `beComplete()` and `preserveRelations()` push
onto `this` and return `this` (`correspondence.ts:89-95`, `:123-129`) instead of a copy. The class
does not override `copy()`, though `TerminalBuilder.copy()` says a subclass with extra fields "MUST
override this … and call `super.copy()` first" (`packages/core/src/terminal-builder.ts` lines 355-364 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/terminal.rs`)). So
every builder derived from one base, through `beComplete()`, `preserveRelations()`, or the
copy-on-write `rule()`, `because()`, `expectNonEmpty()` and `excluding()`, shares one array: a
check added to any of them is checked by all.

The rest of the family builds rules copy-on-write; this class is the exception the base class's
own comment warns about.

## Fix

A sketch, not a design: `beComplete()` and `preserveRelations()` return a copy, and `CorrespondenceBuilder`
overrides `copy()` to copy its checks, so builders derived from one base are independent.

## Verification

- [ ] Red test written first: two rules built from one base with different `beComplete()`
      directions report only their own findings
- [ ] the same through `.rule()` and `.because()` taken before and after adding a check
- [ ] `npm run validate` green.

Deferred: none.
