# Bug 0758: one shape file must fit every ts-morph version

## Status

- **State:** Draft — shown with a changed ts-morph 28; no released ts-morph does it yet.
- **Severity:** Medium — no wrong answer today. The first ts-morph 28.x that differs turns a required check red on every pull
  request, with no quick way to make it green.
- **Origin:** self-found · the architecture review of
  [bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md)
- **Reported:** 2026-12-17

## Symptom

`packages/ts/src/ts-morph-shape.ts` is generated from ts-morph. It says which members each kind of node has, and which class it is of.
`packages/ts/tests/core/ts-morph-shape.test.ts` requires that ts-morph 27.0.2, 28.0.0 and the installed one all give that same shape.
They do today.

The CI job `ts-morph-28` installs the newest 28, and `main` requires it. When a 28.1 adds a method to a node, or gives a kind of node a class of
its own, that job fails on every pull request, whatever the pull request changes. The test's message says to regenerate the file. That cannot help: a file generated
from 28.1 no longer fits 27.0.2 and 28.0.0, and the job `test` fails instead.

## Reproduction

Give `AwaitExpression` a class of its own in a copy of ts-morph 28.0.0, install it as `ts-morph`, and run the test: red. Regenerate the
file from that copy: red against the other two.

## Root cause

One file describes every version of the peer range (`^27.0.2 || ^28.0.0`). It dates from
[bug 0725](./fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) and
[bug 0743](./fixed/0743-a-types-compilertype-answers-undefined-for-its-flags.md), while the versions agreed.

## Fix

Not decided. One way is a table for each version that differs, chosen by the version of the ts-morph the project resolves, with the newest
known one for a version eess-ts does not know. It is best decided before a 28.1 exists.

## Verification

- [ ] Red test written first: a ts-morph whose shape differs is answered by its own shape, beside one that is not.
- [ ] The two CI jobs stay green when the newest 28 differs from 28.0.0.
- [ ] `npm run validate` green.

Deferred: none
