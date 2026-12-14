# Bug 0704: isCI and detectFormat send the whole environment with each call

## Status

- **State:** Fixed — 2026-12-14, on `perf/per-call-resend`: both hand the engine only the variables it
  reads, read as each call is made.
- **Severity:** Low — answers are right; each call costs about 70 µs where eess 0.12.0 took under 1.
- **Origin:** self-found · [spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md), corrected by its architect review.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

2,000 calls each, with a 4,045-character environment: `isCI()` 72.7 µs a call and `detectFormat()`
70.6 µs on this branch; 0.4 and 0.2 µs on eess-ts 0.16.0 (eess 0.12.0).

## Reproduction

```js
import { isCI } from '@nielspeter/eess'
const t = process.hrtime.bigint()
for (let i = 0; i < 2000; i++) isCI()
console.log(Number(process.hrtime.bigint() - t) / 1e3 / 2000, 'µs a call')
```

## Root cause

Both pass the whole process environment as the call's own argument:
`kernelCall('isCI', [environmentVariables()])` and the same for `detectFormat`
(`packages/core/src/environment.ts:14`, `:26`). The engine reads two variables of it, `CI` and
`GITHUB_ACTIONS` (`native/crates/eess-kernel-native/src/report.rs:65`). The request's own envelope
already carries only the variables the engine reads (`envOf`, `packages/core/src/native-seam.ts:653`,
finding 4545), each read as the request is made (finding 5958).

## Fix

`engineEnvironment()` (`packages/core/src/native-seam.ts`) hands what of the process's environment the
library's engines read, read now, as each request's envelope already carries it (the binding's
`environment()`, the names `version()` gives); `isCI` and `detectFormat` pass that
(`packages/core/src/environment.ts`). The names stay the engine's: nothing in the host lists them.
Measured after, same machine and environment: `isCI()` 12.7 µs a call (72.7 before), `detectFormat()`
13.3 µs (70.6). What is left is one request's cost, which
[bug 0698](../fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)'s
budget holds.

## Verification

- [x] Red first, through `@nielspeter/eess`'s entry, every request handed the library seen:
      `packages/ts/tests/core/environment.test.ts` · `it('a variable the engine does not read is not sent, however large')`
      (one request a call, and it held the 64 kB value before the fix).
- [x] Live: `it('reads CI as each call is made')` in the same file.
- [x] The time per call measured before and after (above).

Deferred: none
