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

No command shows which files a rule judged, so ask the release you have. Put each such glob in the list as your rule has
it, with its `!` where it has one:

```ts
import { modules, project } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')
for (const written of ['src/core/*/**', '!src/core/*/**']) {
  const glob = written.replace(/^!(?!\()/, '')
  const paths = (files: readonly { getFilePath(): string }[]) =>
    files.map((file) => file.getFilePath())
  const today = paths(modules(p).that().resideInFolder(glob).subjects())
  const named = paths(modules(p).that().resideInFile(glob).subjects())
  console.log(written, { today, added: named.filter((file) => !today.includes(file)) })
}
```

Both lists are of the glob without its `!`: `today` is what it holds now, and `added` is what the upgrade adds to that. In
a selection the `added` files are judged from then on. In an exclusion, written with `!` or inside `not(…)`, they are
judged no longer.

**Two rules can turn red with a finding you may not expect.** `strictBoundaries({ folders: 'src/features/*/**' })` took
the folders inside each feature for its boundaries. It takes each feature as well now, as `'src/features/**'` always did,
and says that `assignedFrom(…)` "gives a file to more than one slice": write `'src/features/*'`, one boundary for each
feature, which reads the same on the release you have. And `should().resideInFolder('!src/core/*/**')` reports the files
directly in each folder too.

Some findings that were never true go away: `should().resideInFolder('src/core/*/**')` on a file directly in
`src/core/http`, and `restrictedPackages` of `layeredArchitecture` on the files of a layer it allows.

**Each glob of a selection is asked by itself.** One that is written like a folder of your project and does not match it,
`'src/app/(staff)/**'`, now fails its rule beside one that does, in `or(…)` and in repeated `inFolder(…)` calls of a
smells detector. The rule passed over that folder's files in silence. So does an import glob with a leading `./`, and
one over a folder `(.)[q]`.
