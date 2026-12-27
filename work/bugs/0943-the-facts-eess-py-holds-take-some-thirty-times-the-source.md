# Bug 0943: the facts eess-py holds take some thirty times the source

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low: a cost, never a verdict. It is in proportion to the source, so it shows on a large project alone: 2.2 GB over dify
  (70.9 MB of Python).
- **Origin:** self-found. [Bug 0934](./fixed/0934-an-eess-py-import-rules-cost-grows-with-the-imports-times-the-test-folders.md)'s
  measuring of dify.
- **Reported:** 2026-12-23

## Symptom

The peak of `functions(p)…should().not_have_type_hints()`, a rule that resolves nothing, so of the read alone, by the engine of
f1c5f919:

| project   | files | source  | peak     | bytes for each byte of source |
| --------- | ----- | ------- | -------- | ----------------------------- |
| dify      | 6,564 | 70.9 MB | 2,228 MB | 31                            |
| saleor    | 4,393 | 28.6 MB | 627 MB   | 22                            |
| freqtrade | 489   | 5.6 MB  | 145 MB   | 26                            |

An import rule adds what it keeps of its answers: 2,624 MB over dify.

## Root cause

Every read of a name, every call and every binding of every file is held for as long as the project is. Counted on dify, with what the lists
hold and what their texts and lists hold beside them (each block rounded up as glibc does):

| fact       | how many  | in the lists | texts and lists |
| ---------- | --------- | ------------ | --------------- |
| references | 1,547,068 | 589 MB       | 348 MB          |
| calls      | 534,085   | 227 MB       | 136 MB          |
| symbols    | 1,048,697 | 81 MB        | 119 MB          |
| defs       | 98,018    | 27 MB        | under 1 MB      |
| imports    | 125,384   | 17 MB        | under 1 MB      |

A `Reference` is 264 bytes and a `Call` 296, of which `Resolution`, what the name resolves to in its own file, is 200. The lists also hold
more room than they fill: 1,547,068 references of 264 bytes are 408 MB, and the lists hold 589; the calls 158 of 227.

## Fix

Not built, and none of it tried. In the order to try it:

1. The room the lists do not fill: `shrink_to_fit` as a file's facts are done. 180 MB of dify's references and 69 of
   its calls, by the count above.
2. The scope's path, a text of its own in every `Resolution`, as an index of the file's scopes.
3. The parts of a dotted name as places in the name, which is held beside them.

## Verification

- [ ] A test bounds what a file's facts weigh for each byte of its source, by a count of what is held and not by the process's peak.
- [ ] The recorded facts and the rule cases unchanged.
- [ ] The table above measured again.
