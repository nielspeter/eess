# Bug 0704: isCI and detectFormat send the whole environment with each call

## Status

- **State:** Draft — reproduced 2026-12-14 on `perf/per-call-resend`.
- **Severity:** Low — answers are right; each call costs about 70 µs where eess 0.12.0 took under 1.
- **Origin:** self-found · [spike 0702](../spikes/0702-what-a-function-called-outside-a-rule-costs.md), corrected by its architect review.
- **Reported:** 2026-12-14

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
already carries only the variables the engine reads (`envOf`, `packages/core/src/native-seam.ts:643`,
finding 4545), each read as the request is made (finding 5958).

## Fix

Send only what the engine reads, read as each call is made, so a caller that sets `CI` between calls
gets the answer for its new value, as today.

## Verification

- [ ] Red first, on a count: a call's request does not grow with the environment (a variable the
      engine does not read set to 64 kB).
- [ ] Live: setting `process.env.CI` between two calls changes the answer.
- [ ] The time per call measured before and after.

Deferred: none
