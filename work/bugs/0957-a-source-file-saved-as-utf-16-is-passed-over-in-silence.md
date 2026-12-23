# Bug 0957: a source file saved as UTF-16 is passed over in silence

## Status

- **State:** Draft — reproduced on this branch's engine, 2026-12-23; no red test, not fixed.
- **Severity:** Medium — **false green**: `tsc` compiles the file, and every rule passes over its code and says
  nothing. The scale would make that High. Two things lower it: the engine before 1.0 passed over it too, and it
  is rare. Of 48,915 TypeScript files on one developer's machine (a search cut at 90 s), none starts with a
  UTF-16 mark.
- **Origin:** self-found · measured while fixing
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md), whose fix does not
  reach it: this file can be read.
- **Reported:** 2026-12-23

## Symptom

`src/bad.ts` calls `eval`, the tsconfig is `{ "include": ["src"] }`, and the rule is
`functions(p).should().notContain(call('eval'))`. The same text, saved in seven ways:

| encoding, and the bytes it starts with        | eess-ts                     | stock 8595143           | `tsc`               |
| --------------------------------------------- | --------------------------- | ----------------------- | ------------------- |
| UTF-8                                         | the finding, exit 1         | the finding, exit 1     | compiles it, exit 0 |
| UTF-8 with a mark (`EF BB BF`)                | the finding, exit 1         | the finding, exit 1     | compiles it, exit 0 |
| **UTF-16, little endian, a mark (`FF FE`)**   | **`✓ … 0 failing`, exit 0** | `✓ … 0 failing`, exit 0 | compiles it, exit 0 |
| **UTF-16, big endian, a mark (`FE FF`)**      | **`✓ … 0 failing`, exit 0** | `✓ … 0 failing`, exit 0 | compiles it, exit 0 |
| UTF-16 without a mark, either order           | `✓ … 0 failing`, exit 0     | `✓ … 0 failing`, exit 0 | `TS1127`, exit 2    |
| UTF-32, little endian, a mark (`FF FE 00 00`) | `✓ … 0 failing`, exit 0     | `✓ … 0 failing`, exit 0 | `TS1127`, exit 2    |

In the two bold rows nothing else says it: `tsc` accepts the file, and the JavaScript it writes calls `eval`.

## Reproduction

The project and the rule above, with the file written by
`printf '\xff\xfe' > src/bad.ts; printf 'export function bad() { return eval("1") }\n' | iconv -t UTF-16LE >> src/bad.ts`.

## Root cause

`lossy` (`native/crates/eess-ts-native/src/reader.rs`) decodes every source file as UTF-8, with a U+FFFD for
each sequence that is not, as Node's `readFileSync(path, 'utf-8')` does and stock did. A UTF-16 file so read is
noise: it holds no function, no call and no import. TypeScript's own `readFile` looks at the first two bytes and
decodes UTF-16 where they are its mark.

## Fix

Not decided. **The mark is enough to tell such a file.** It is all `tsc` goes by, and no file in UTF-8 starts
with it: the bytes `FE` and `FF` do not occur in UTF-8. So a file that starts with `FF FE` or `FE FF` is never
one eess-ts reads rightly today. Two ways:

- **refuse the project by name**, as
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) does for a file that
  cannot be read, with the remedy "save it as UTF-8". One place, `native/crates/eess-ts-native/src/project/unread.rs`.
  It refuses a project `tsc` accepts, and the remedy is quick. It covers UTF-32 with that mark as well.
- **decode it, as `tsc` does.** No false red, but everything that reads a source file has to do it, or
  places and waivers go wrong: the engine, the kernel's reader of waivers, and the host's.

The first closes the false green, and is the smaller. UTF-16 without a mark is left out of both: nothing tells it
for certain, and `tsc` fails on it.

To settle: a file with the mark in `node_modules`, which
[bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) leaves out. Not measured:
a `tsconfig.json` or a `package.json` in UTF-16, and the other dialects.

## Verification

- [ ] Red test written first, through the built CLI: the two bold rows.
- [ ] UTF-8 with and without a mark stays as it is, and so does a file that is not UTF-8 and has no such mark
      (`native/conformance/cases/ts-outside/not-utf8.json`).
