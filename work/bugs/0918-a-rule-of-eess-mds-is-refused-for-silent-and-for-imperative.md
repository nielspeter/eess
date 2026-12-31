# Bug 0918: a rule of eess-md's is refused for `silent()` and for `imperative`

## Status

- **State:** Draft, for `imperative` alone. The half about `silent()` is fixed since 2026-12-29, on `a-stale-exclusion-is-an-error`: an
  exclusion that matches nothing is an error ([bug 1124](./fixed/1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md)), and `silent()` with a reason is how a rule declares one that may, so eess-md had
  to read it.
- **Severity:** Low — both are refused by name, so no verdict is wrong, and a rule reads the same without them. An author who
  follows the reference (`docs/api-reference.md` lists `silent()` among what every builder takes) gets a rule that is not judged.
- **Origin:** self-found · the review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 82,
  its design of eess-md's rules in Python
- **Reported:** 2026-12-23

## Symptom

Both are of the kernel's `TerminalBuilder`, and typed on every builder of the family. On a rule of eess-md's, in TypeScript:

| written                                                                 | answer                                                                                                                   |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `links(c).should().resolve().excluding('x')`                            | judged                                                                                                                   |
| `links(c).should().resolve().excluding(silent('x'))`                    | `ArchConfigError`: declined (`rule-kind-not-ported`): `.excluding()` with an argument that is neither text nor a pattern |
| `links(c).should().resolve().rule({ id: 'a/b' })`                       | judged                                                                                                                   |
| `links(c).should().resolve().rule({ id: 'a/b', imperative: 'Fix it' })` | `ArchConfigError`: declined (`rule-kind-not-ported`): `.rule()` with `imperative`                                        |

`check()`, `warn()` and `violations()` answer alike. eess-md for Python exports `silent` too, and refuses it in the same words;
it has no `imperative`.

## Reproduction

```ts
import { silent } from '@nielspeter/eess'
import { corpusFromText, links } from '@nielspeter/eess-md'

const c = corpusFromText({ 'a.md': '# A\n\n[x](gone.md)\n' })
links(c).should().resolve().excluding(silent('gone.md')).violations()
links(c).should().resolve().rule({ id: 'a/b', imperative: 'Fix it' }).violations()
```

## Root cause

eess-md reads the shared rule steps by a reader of its own (`native/crates/eess-md-native/src/judge.rs`, the arms `"rule"` and
`"excluding"`), which has neither. The kernel's reader has both: `read_exclusion`, which eess-py, eess-gherkin and eess-mermaid
use since [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 112. This is one of the
differences [bug 0738](./0738-the-family-reads-the-shared-rule-steps-six-ways.md) lists, and the first that an author meets.

## Fix

Not built. eess-md reads the two steps by the kernel's reader, with
[bug 0738](./0738-the-family-reads-the-shared-rule-steps-six-ways.md) or before it. `imperative` is what `explain --format agent`
prints and changes no verdict, so the engine reads it and keeps it. Where the receipt goes to the kernel's `terminal` with its
rule, as in Python, the exclusion's silence goes with it.

## Verification

- [x] `silent()` waives the finding it matches, and says nothing where it matches none, on a rule of eess-md's, in TypeScript and
      in Python: `packages/md/tests/an-exclusion-that-excludes-nothing.test.ts` and
      `packages/md/python/tests/test_md_judged.py`. Red before the fix by this record's own reproduction, not by those tests.
- [ ] A rule with `imperative` is judged as the rule without it.
- [ ] eess-md's recorded cases unchanged.
