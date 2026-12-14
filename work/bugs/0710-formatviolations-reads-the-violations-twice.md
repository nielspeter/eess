# Bug 0710: formatViolations reads the violations twice

## Status

- **State:** Draft — measured by [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md), 2026-12-14.
- **Severity:** Low — answers are right; over 100 violations `formatViolationsPlain` costs 279 to
  342 µs (0.12.0: 17.5 to 18.7) and `formatViolationsJson` 534 to 581 µs (46.6 to 58.1).
- **Origin:** self-found · [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14

## Symptom

Inside the engine, per call over 100 violations (a 16.3 kB request): the request parsed into a `Value`
61 to 71 µs, that `Value` turned into `Violation`s 43 to 52 µs (25 to 28 µs read straight from the
text), the JSON formatter 139 to 178 µs, the answer escaped into the answer line 36 to 41 µs.

## Reproduction

```js
import { formatViolationsJson } from '@nielspeter/eess'
const v = Array.from({ length: 100 }, (_, i) => ({
  rule: 'r',
  element: 'e' + i,
  file: 'a.ts',
  line: i + 1,
  message: 'm',
}))
const t = process.hrtime.bigint()
for (let i = 0; i < 200; i++) formatViolationsJson(v)
console.log(Number(process.hrtime.bigint() - t) / 1e3 / 200, 'µs a call')
```

## Root cause

The kernel's formatter call (`native/crates/eess-seam/src/kernel.rs:273`) reads the violations twice,
builds the JSON report as a tree of values before writing it, and writes the report text into the
answer line escaped, which the host reads back.

## Fix

Read the violations once, straight from the request; write the JSON report directly; hand the report
text without escaping it into a second JSON string. Sending the violations to the engine and back stays,
so the call stays above twice 0.12.0's: what a report function may cost is the budget's decision
([spike 0702](../spikes/0702-what-a-function-called-outside-a-rule-costs.md)).

## Verification

- [ ] Every format's answer as before, compared whole, on the recorded cases.
- [ ] The time before and after.

Deferred: none
