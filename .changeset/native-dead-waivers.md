---
'@nielspeter/eess': none
'@nielspeter/eess-ts': none
---

Two waivers in the packages' source that suppressed nothing are removed (bug 0177's check,
`scripts/lib/waivers-load-bearing.test.mjs`): `resetStderrGuardForTests`'s `eess/no-unused-exports`
waiver in `packages/core/src/stderr.ts`, stale since bug 0168 was fixed, and the
`adr005/no-as-cast-module` id in `packages/ts/src/graphql/schema-loader.ts`'s waiver, a rule only a
retired eess-ts test ran. Comments only: nothing a consumer sees changes.
