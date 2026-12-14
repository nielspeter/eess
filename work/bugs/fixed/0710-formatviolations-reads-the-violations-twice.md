# Bug 0710: formatViolations reads the violations twice

## Status

- **State:** Fixed — 2026-12-14, on `bugs/after-1.0.1`: the findings are read once, straight from the
  request; the JSON report is written as it is made; the report is handed beside the answer line.
- **Severity:** Low — answers are right; over 100 violations `formatViolationsPlain` costs 279 to
  342 µs (0.12.0: 17.5 to 18.7) and `formatViolationsJson` 534 to 581 µs (46.6 to 58.1).
- **Origin:** self-found · [spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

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

The three parts the record named, each where the cost was:

- **The findings read once, straight from the request.** A formatter's call whose findings are plain is
  read with them deserialized straight into findings and every other member as before
  (`in_formatter_call`, `native/crates/eess-kernel-native/src/collect_result.rs`;
  `plain_formatter_call`, `native/crates/eess-seam/src/kernel.rs`), under the guards a large
  terminal's receipt is read straight under (finding 6184: no member the host holds, nothing that
  bypasses the filters, no deep nesting, no stand-in for half a surrogate pair; one shared guard,
  `plainly_read`). A receipt's other members stay values, so `evidence` is read as before. Anything
  else, and any finding that does not read, is read as a value as before, and refused as before. The
  list the value path reads is no longer copied into a receipt first.
- **The JSON report written as it is made.** A finding whose members the host did not write is
  written as a row from columns is (`Row`, `native/crates/eess-kernel-native/src/format_json.rs`), not
  made into a value first.
- **The report handed beside the answer line.** The host asks for it (`beside`, named in
  `native/conformance/eess-plan-1.schema.json`); the engine answers `{"value": {"beside": n}}`, its line
  break, then the report, as a terminal's writes are handed (finding 6184), and the host reads it out
  (`besideRead`, `packages/core/src/native-seam.ts`). A request without `beside` is answered as before.

The two readers of one typed member share one reader (`WithOne`), and the two straight readings one
guard. Sending the findings to the engine and back stays; what a report function may cost is the
budget's ([spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md)).

**After review** (2026-12-14). The host reads a value handed beside only where its request asked for
one (`besideRead`, a formatter's call); the answer schema says what the beside form is
(`eess-call-said`'s `value`). One refusal's detail is shorter than 1.0.1's: a list argument that does
not read as findings is refused with `not a list of violations: <why>`, without 1.0.1's `a receipt that
is not one:` between them; it is refused as before, by the same reason.

## Verification

- [x] The same answer whole, read straight and read as a value: `native/crates/eess-seam/src/lib.rs`
      `a_formatter_call_read_straight_answers_as_read_as_a_value` (each formatter, a list and a
      receipt, each argument, beside or not, framed or not: 120 requests, each asserted read straight;
      and 5 that are refused); red with a receipt's evidence dropped, and red with the trailing
      arguments dropped.
- [x] A request that is no list of findings is refused, read as a value, by its reason, and findings
      a host holds a member of or that bypass the filters are never read straight: the same test's
      refused and `as_before` rows assert it (red with a list reader that skips what it cannot read,
      which formatted an empty list).
- [x] A report with astral characters and a line break is read back whole through the host:
      `packages/core/tests/format-beside.test.ts` (the texts eess 1.0.1 answered; red with the host's
      slice one unit short).
- [x] A plain finding's JSON is its value's, whole: `native/crates/eess-kernel-native/src/format_json.rs`
      `a_plain_finding_is_written_as_its_value_is` (seven shapes of finding); red with `Row`'s `kind`
      misspelt.
- [x] The recorded kernel cases and eess-seam's and the kernel's tests, with stock eess present; eess's
      (367) and eess-ts's (3,583) suites, which print through these formatters.
- [x] The time, over 100 findings, in all (the binding's share; Linux x64, Node 24, the same build
      profile throughout): `formatViolationsPlain` 236 µs on 1.0.1 to 128 µs (99 µs);
      `formatViolationsJson` 509 µs to 118 µs (93 µs). 0.12.0: 17.5 to 18.7 µs and 46.6 to 58.1 µs.
- [x] The code-quality ratchet: eess-kernel-native's and eess-seam's duplication below their
      baselines, which are lowered (202 to 201, 21 to 17).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
