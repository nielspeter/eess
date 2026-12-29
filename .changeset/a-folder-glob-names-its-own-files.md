---
'@nielspeter/eess-binding': minor
'@nielspeter/eess-ts': minor
---

**A file that your exclusion names, but that was judged, no longer is: a finding can go quiet.** `resideInFolder` with
a glob whose last level before `/**` ends in a star, `'src/core/*/**'` or `'src/core/h*/**'`, left out the files
directly in each folder it names. In an exclusion, `not(resideInFolder('src/core/*/**'))` or
`resideInFolder('!src/core/*/**')`, those files were judged although the text excludes them, and now they are not. Look
at each rule that holds such a glob before you upgrade.

**A check that was green can turn red, though you changed nothing.** In a selection the same files were passed over, and
are judged now: `modules(p).that().resideInFolder('src/features/*/**')` selects the files directly in each feature, and
not only those a level deeper. So are the layers of `layeredArchitecture({ strict: true })` written so.

No command shows which files a rule judged, so ask the release you have. This prints, for each such glob, what it
selects today and what is added by the upgrade; for an exclusion, what is added is what is judged no longer:

```ts
import { modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
for (const glob of ['src/core/*/**']) {
  const paths = (files: readonly { getFilePath(): string }[]) =>
    files.map((file) => file.getFilePath())
  const today = paths(modules(p).that().resideInFolder(glob).subjects())
  const named = paths(modules(p).that().resideInFile(glob).subjects())
  console.log(glob, { today, added: named.filter((file) => !today.includes(file)) })
}
```

Some findings that were never true go away: `should().resideInFolder('src/core/*/**')` on a file directly in
`src/core/http`, and `restrictedPackages` of `layeredArchitecture` on the files of a layer it allows.

**Each glob of a selection is asked by itself.** One that is written like a folder of your project and does not match it,
`'src/app/(staff)/**'`, now fails its rule beside one that does, in `or(…)` and in repeated `inFolder(…)` calls of a
smells detector. The rule passed over that folder's files in silence. So does an import glob with a leading `./`, and
one over a folder `(.)[q]`.
