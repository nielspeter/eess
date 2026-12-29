# Bug 1168: a stylesheet or a text file imported with a query is judged as a source file of the project

## Status

- **State:** Draft. Reproduced through the public door on this tree and on 1.1.0; 0.16.0 says otherwise. No red test is written.
- **Severity:** Medium. A false red: a rule over `modules()` names files that are no code. No false green was found.
- **Origin:** self-found · the refusal of [bug 1163](./fixed/1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md), which named a stylesheet in one of 352 tsconfigs, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/uses.ts`, as a project built by Vite writes it:

```ts
import a from './a.css?raw'
import './b.css'
import c from './c.svg?url'
import t from './t.txt?raw'
```

`t.txt` holds `eval("1")`.

| asked                                                          | 0.16.0    | 1.1.0 and this tree                  |
| -------------------------------------------------------------- | --------- | ------------------------------------ |
| the files of `modules(p)`                                      | `uses.ts` | `uses.ts`, `a.css`, `c.svg`, `t.txt` |
| `modules(p).should().resideInFile('**/*.ts')`                  | green     | **red**, three findings              |
| `modules(p).should().notContain(call('eval'))` says of `t.txt` | nothing   | **a finding**                        |

`b.css`, imported with no query, is no file of the project.

## Root cause

Not looked up in full. The resolver answers `./a.css?raw` with the path of `a.css`, the query dropped, and the project takes in what an import resolves to without asking whether TypeScript reads such a file.
The refusal of [bug 1163](./fixed/1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md) asks that (`reader::json::is_source`), and so refuses nothing for a stylesheet.

## Fix

Not built. An import with a query leads to no file of the project where TypeScript finds none; an import of `./w?worker` is to be asked too.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
