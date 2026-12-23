# Bug 0917: a script that writes a baseline over a rule that could not judge exits 0

## Status

- **State:** Draft — reproduced 2026-12-23; for the next major that is due anyway, since the fix is a
  break.
- **Severity:** Medium — an honesty gap, not a false green: the script ends as if all was well, and the
  next `eess-ts check --baseline` over the file it wrote exits 1 and names the rule.
- **Origin:** self-found · what [bug 0638](./fixed/0638-eess-ts-generate-baseline-drops-a-configuration-finding-without-a-word.md) leaves, by its review.
- **Reported:** 2026-12-23

## Symptom

`docs/core-concepts.md` ("Baseline Mode") teaches a script that calls `collectViolations` and then
eess-ts's `generateBaseline`. Where one of its rules could not judge (its selector matched nothing), the
three ways to write a baseline end differently:

| the baseline is written by       | the configuration finding       | the run     |
| -------------------------------- | ------------------------------- | ----------- |
| `eess-ts baseline`               | listed                          | exits 1     |
| `generateBaseline` of the kernel | printed, and thrown             | exits 1     |
| `generateBaseline` of eess-ts    | printed, and returned `refused` | **exits 0** |

Since [bug 0638](./fixed/0638-eess-ts-generate-baseline-drops-a-configuration-finding-without-a-word.md)
the finding is printed, and a script can test `refused`. One that does not, in a job whose output nobody
reads, reports success over a rule that enforces nothing, until the next check.

## Reproduction

```ts
const dead = classes(p).that().extend('NoSuchBase').should().notContain(call('eval'))
generateBaseline(collectViolations(dead), 'arch-baseline.json')
// prints "not baselined, …"; the script exits 0
```

## Root cause

eess-ts's `generateBaseline` (`packages/ts/src/helpers/baseline.ts`) returns the delta with `refused`;
the kernel's (`generate_baseline` in `native/crates/eess-kernel-native/src/baseline.rs`) gives an
`ArchRuleError` after the file is written, since
[bug 0595](./fixed/0595-generate-baseline-drops-a-configuration-finding-without-a-word.md).

## Fix

Throw an `ArchRuleError` that carries `refused`, after the file is written, as the kernel's does. The call
returned until now, so this is a break of `@nielspeter/eess-ts` and a `major` (`RELEASING.md`). It is not
worth a major of its own, because no check is green over the rule: take it into the next one, with its
line in that release's migration page.

## Verification

- [ ] Red test written first: eess-ts's `generateBaseline` over a configuration finding from a real rule
      throws, carrying it, and the file holds the rest.
- [ ] The changeset is marked **Breaking** and says how a script goes on: catch the error, or fix the rule.
