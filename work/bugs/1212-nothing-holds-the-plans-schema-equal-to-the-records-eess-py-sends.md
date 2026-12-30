# Bug 1212: nothing holds the plan's schema equal to the records that eess-py's engine sends

## Status

- **State:** Draft. Measured by the review of [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)'s second phase, 2026-12-30. Nothing is built.
- **Severity:** Low. The two agree today, for every field. A schema that comes to allow more than the engine sends is seen by nobody.
- **Origin:** self-found · the same review
- **Reported:** 2026-12-30

## Symptom

`eess-py-function` and `eess-py-call` (`native/conformance/eess-plan-1.schema.json`) say what a function of an author's is handed. The engine's own table
says it too (`ELEMENTS`, `native/crates/eess-py-native/src/elements.rs`, written to `steps.json`), and `check:api` holds that table equal to
the description, `native/api/eess-py.json`. The schema is held by what the seam's test sends through it alone
(`an_authors_function_is_called_back_as_the_schema_says`, `native/crates/eess-seam/tests/seam/py.rs`).

The review broke each field of the call's record in the schema in turn, 24 ways. The 20 that made the schema refuse what is sent were red. The 4 that
made it looser, a field no longer required, stayed green. The function's record has the same gap, and is older.

It has cost something once: the engine sent a call's record while the schema knew a function's only, and no test said so until the seam's test asked of
a call.

## Root cause

The schema's records are written by hand, a third copy beside the table and the description.

## Fix

Not built. The seam's test, or `check:api`, is to compare each record of the schema with the table: the same fields, each required, of the same
type, and the same kinds.

## Verification

- [ ] A field that the schema no longer requires is red, for each record.
- [ ] A record that the table has and the schema has not is red.

Deferred: none
