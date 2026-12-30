# Bug 1244: in eess-ts an author's function that throws is told without the rule, the function or the element

## Status

- **State:** Draft. Reproduced through `eess-ts check` on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24), for `definePredicate` and `defineCondition`. No red test is written.
- **Severity:** Medium. Loud, never a pass: the run is red. What it says names nothing the author can look for.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

```ts
const strange = definePredicate('are strange', (f) => {
  throw new TypeError('no such field')
})
export default [
  functions(p).should().notExist().rule({ id: 'one/other', because: 'x' }),
  functions(p).that().satisfy(strange).should().notExist().rule({ id: 'two/throws', because: 'x' }),
]
```

```
  Rule: eess-ts: rule file

  This rule file could not be evaluated, so its rules enforced nothing in this run: no such field.
  r5.rules.ts:1 — r5.rules.ts
  Fix: Fix the error named above in this rule file. If it names a builder method — for example a crossProject() …
```

Not said: the rule (`two/throws`), the function (`are strange`), its line, the kind of the error (`TypeError`), and the element it was
asked of. The first rule was judged and its four findings are in the same report, so "its rules enforced nothing" is not true either.

The same in eess-py:

```
  two/throws is refused in this rule file, so it enforced nothing in this run: the predicate "are strange" (`boom`) raised
  ValueError: no such field (at r7.py:3), asked of `read` (app/domain/a.py:4), so the rule judged nothing. Have it answer
  True or False of every element, or raise CannotJudge("why") for one it cannot judge.
```

Outside the command line the author has more: `.check()` in a test throws the author's own error, with its stack.

## Root cause

The host keeps the error the function threw and answers the engine with its message alone
(`withHost`, `packages/core/src/native-seam.ts:648`); the error is thrown again as it was, and `eess-ts check` reports whatever a rule file
throws as the rule file's own failure (`native/crates/eess-kernel-native/src/rule_file.rs:274`, `packages/ts/src/cli/rule-file-findings.ts:42`).
The call that names the function and the element is known where the error is caught, and is not kept.

eess-py's runtime does keep them (`_refused`, `packages/core/python/src/eess/_functions.py:363`).

## Fix

Not designed; eess-py's sentence is the pattern: the refusal is the rule's, and says the function's description, the error's kind and
message, the element and its place. In a test, `.check()` ought to go on throwing the author's own error, or one with it as its `cause`,
so that no stack is lost.

It is asked of all of the family's Node hosts, for `withHost` is the kernel's; what eess-md, eess-gherkin and eess-mermaid say was not run.

## Verification

- [ ] Red test written first, through `eess-ts check`: a predicate, a condition and a function inside `and()`/`not()` that throw; each finding names the rule, the function, the error's kind and the element.
- [ ] A rule beside it that was judged is not said to have enforced nothing.
- [ ] `.check()` in a test still gives the author's stack.

Deferred: none
