---
'@nielspeter/eess-binding': minor
'@nielspeter/eess-ts': minor
'@nielspeter/eess-crossvalidate': minor
---

**A check that was green can turn red, though you changed nothing.** A path glob with braces finds what each of its halves finds by itself (bug 1225). `{src/infra/**,src/old/**}` is `src/infra/**` and `src/old/**`. It was read as one text, and passed over files and imports that each half names:

| in braces                       | what was passed over                                                                                                 |
| ------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `'{/work/p/a/**,/work/p/b/**}'` | everything: a glob that begins with `{` was asked of paths from the tsconfig's folder                                |
| `'{**/infra/**,**/old/**}'`     | a folder `infra/` or `old/` directly beside the tsconfig                                                             |
| `'{src/infra/**,src/old/**}'`   | in `resideInFolder()`, the files directly in the two folders; of packages, `'{zod/**,pg/**}'`, `import 'zod'` itself |
| `'{src/infra/**,../old/**}'`    | everything: `..` was read as a range of letters                                                                      |

So a ban finds more imports, a selection more files, and `scope` of `diagramMatchesCode()` and `embeddedDiagramsMatchCode()` more classes.

**A finding can go quiet**, by the same: `onlyImportFrom('{zod/**,pg/**}')` was red for `import 'zod'`, and allows it now. So do `dependOn()`, `shared` of `layeredArchitecture()`, and `should().resideInFolder()`, which held a file directly in the folder to be outside it, and a glob with a `!` before its braces.

- **A half that can find nothing is told.** In a selection, in `inFolder()` of `smells` and in `strictBoundaries()` that is one that begins with `./`, `../` or `*/`, as `'./src/old/**'` in `'{src/infra/**,./src/old/**}'`. In an import condition or filter it is one written as the import is, `'{../infra/*,zod}'`, or a folder without its stars, `'{src/infra,zod}'`. Each fails the rule, as it does by itself, and the finding names the half and what to write.
- **A `!` that takes nothing out is told beside braces too.** `onlyImportFrom('{src/**,lib/**}', '!src/infra/**')` can find nothing, for `'src/**'` allows all that the `!` names, and so of `onlyBeImportedVia()`, `dependOn()` and a selection by `notImportFrom()`. The finding says what to write.
- **One glob may make 256 so.** One that makes more is refused with their number: write two rules, or braces with fewer halves.
- What a glob with braces found before, it finds still. Braces in the middle, `'src/{infra,old}/**'`, `{a}`, `{1..3}` and a glob without braces are as they were.

If a rule turns red, each finding is a file or an import that one of the halves names, or a half that can find nothing. To forbid what is below a package and let its own name through, write `'{zod/**/*,pg/**/*}'`.

Not yet: `resolvers()` and `schema()`, and the other dialects, read braces as before (bug 1283).
