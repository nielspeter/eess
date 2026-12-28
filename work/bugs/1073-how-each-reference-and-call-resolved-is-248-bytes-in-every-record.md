# Bug 1073: how each reference and call resolved is 248 bytes in every record

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low: memory, never a verdict. 141 MB of the 796 MB that Django's read holds, 522 MB of the 1,803 MB of the
  largest project of the corpus's.
- **Origin:** self-found. [Spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md) named it as
  the larger cut of memory; measured again with the third piece of
  [plan 1070](../plans/completed/1070-eess-py-does-its-work-once.md), which that plan asked for.
- **Reported:** 2026-12-28

## Symptom

The facts of a text hold a record for each reference and each call, and in each of them how its first name resolved
(`Resolution`, `scopes/names.rs`). Measured 2026-12-28 by counting the records as they are made, on CPython 3.12.15:

| project                   | references | calls   | their records | of that, how each resolved | the read holds |
| ------------------------- | ---------- | ------- | ------------- | -------------------------- | -------------- |
| Django                    | 377,942    | 190,534 | 208 MB        | 141 MB                     | 796 MB         |
| pydantic                  | 127,699    | 50,582  | 64 MB         | 44 MB                      | 202 MB         |
| the largest of the corpus | 1,570,487  | 533,967 | 750 MB        | 522 MB                     | 1,803 MB       |

A reference's record is 328 bytes and a call's 440, before any of their texts; 248 of each is the resolution. "The read
holds" is the process after its first rule, with the lists shrunk to what they hold.

## Root cause

The resolution is held by value in every record, and most of it says nothing for most records:

- Three lists of places in the text (`import_at`, `alias_at`, `held_at`, 72 bytes) are read once, at the end of
  `facts::read`, to work out the three lists of indexes beside them (`imports`, `aliases`, `held`), and nothing reads them
  after.
- Those three lists of indexes (72 bytes) are empty for a name that is no import's, no alias's and given no call's value.
- The scope's name is a text of its own in each record (24 bytes and the text), the same for every reference of a scope.

## Fix

Not built. A design to be measured before it is chosen: the three lists of places kept beside the records while a text is
read and let go with the reader; and what is left held once for the references that share it, or behind one reference
where it is empty. It changes a type every rule about names reads, and `Resolution` is written into the recorded facts
(`py-facts`), whose words must not move.

## Verification

- [ ] The table above measured again: the bytes of a record, and what the read holds.
- [ ] The recorded facts (`py-facts`) byte for byte, the rule sets and the random step as before.
