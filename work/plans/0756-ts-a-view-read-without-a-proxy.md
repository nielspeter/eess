# Plan 0756: ts: a view read without a proxy

## Status

- **State:** Draft — measured as a throwaway in
  [spike 0755](../spikes/0755-can-a-view-be-an-instance-of-ts-morphs-class.md); nothing decided.
- **Priority:** Low — a green run means the same. No adopter has reported a custom rule as slow.
- **Effort:** Medium, about three hours.
- **Created:** 2026-12-17

## Problem

Every node a custom rule is handed stands behind a JavaScript proxy
(`packages/ts/src/native-guard.ts`), which is what refuses a member the view lacks. Every member a rule reads goes
through it, and so does every field the view's own methods read.

Measured over 214,087 nodes, the median of seven runs, with ts-morph 27. The ordinary object is the spike's prototype:

|                             | behind the proxy | an ordinary object |
| --------------------------- | ---------------- | ------------------ |
| eleven members of each node | 846 ms           | 85 ms              |
| making each node's view     | 66 ms            | 60 ms              |
| `node instanceof C`         | 30 ms            | 36 ms              |

How much of a real check this is was not measured, and it decides whether the plan is worth building.
`npm run check:arch` in this repository takes 1.9 s in all, and no rule of it reads many members in JavaScript.

## Approach

One ordinary class for each kind of node, its prototype holding every member of ts-morph's that kind has: the view's
own answer, or a function or getter that refuses by name. A comment range is built so today. One small proxy
below it in the prototype chain answers `instanceof`.

In the spike's prototype the 47,529 members of 296 kinds read as they do now, `instanceof` was right for every kind and class, a
copied or frozen view kept working, and eess-ts's suite failed only the test that a node stands behind a proxy.

## To decide before it is Ready

- `Object.getPrototypeOf(node) === ClassDeclaration.prototype` is true today and would be false, in silence. That is the
  defect [bug 0748](../bugs/fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md) closed, in a rarer spelling.
- `console.log(node)` would be refused where two ts-morphs are loaded: Node's printer looks past a proxy, but not
  past a link in the prototype chain.
- Whether types, symbols and projects follow.

## Test inventory

- `packages/ts/tests/core/view-members.test.ts` and `packages/ts/tests/cli/class-of-a-view.test.ts`, as they are, but for
  the one test that names the proxy.
- A measured check over an adopter-sized project, before and after.

## Out of scope

- What the view answers or refuses. It stays as it is.
