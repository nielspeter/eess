# Bug 0757: a refusal caught inside `identify` is no finding

## Status

- **State:** Draft — reproduced on the branch of
  [bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md) and on 1.0.3's source; no red test.
- **Severity:** Medium — a comparison can pass on an answer eess-ts refused to give. It takes an `identify` that catches every error.
- **Origin:** self-found · the enforcement review of
  [bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md)
- **Reported:** 2026-12-17

## Symptom

Where a function you write asks a node what eess-ts cannot answer, eess-ts throws, and the rule fails even when the function
catches that error ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6). That holds for predicates,
conditions and matchers. It does not hold for the `identify` function given to `select()`: a caught refusal there is
dropped, and the comparison is judged on whatever the function returned.

## Reproduction

A project with the classes `A` and `B`, compared with the names `A` and `B` by the kernel's `correspondence()`:

```ts
classes(p).select({
  label: 'classes',
  identify: (c) => {
    try {
      c.getStructure() // the view does not answer this
    } catch {}
    return { name: c.getName() ?? '', file: 'a.ts', line: 1, element: c.getName() ?? '' }
  },
})
```

`.should().beComplete().check()` passes. Without the `try` it throws `EessViewError: getStructure() on a ClassDeclaration`.

## Root cause

A rule's callbacks run inside a count of the refusals made (`refusals`, `packages/ts/src/native-collect.ts`). `identify` is called by the
kernel while it judges the comparison, outside that count.

## Fix

Not decided. `keyBy` and the other functions of a comparison are called the same way and were not tried.

## Verification

- [ ] Red test written first: the reproduction above, refused.
- [ ] Each other function a comparison takes, tried the same way.
- [ ] `npm run validate` green.

Deferred: none
