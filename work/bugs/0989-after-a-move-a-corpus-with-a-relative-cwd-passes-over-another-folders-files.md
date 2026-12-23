# Bug 0989: after the process moves, a corpus with a relative `cwd` passes over another folder's files

## Status

- **State:** Draft — reproduced on `eess-ts-bug-0971` (the fix of
  [bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md), which does not
  touch these reads), 2026-12-23; no red test, not fixed.
- **Severity:** High — **false green**, two cases: a rule made over a corpus in folder `a` passes after
  `process.chdir()` to `b`, because a waiver, or a pointed file, is read from `b`. It needs a corpus made with a
  relative `cwd`, a change of folder between making and judging, and a file of the same path in the other
  folder.
- **Origin:** the enforcement review of pull request #443
  ([bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)), its S2,
  which reported the path; the two false passes were found on that branch's build by the work on the Python
  host.
- **Reported:** 2026-12-23

## Symptom

A corpus made with a relative `cwd` keeps that root as given, so a finding's `file` is relative
(`docs/x.md`). After `process.chdir()` the documents the rule judges are still those the engine read in the
folder the corpus was made in. What is read **after** that, by the path, is read from where the process stands:

| made in `a`, corpus `{ roots, cwd: 'docs' }`             | judged in `a`                         | judged in `b`                     |
| -------------------------------------------------------- | ------------------------------------- | --------------------------------- |
| `links(c).should().resolve().rule({ id: 'docs/links' })` | 1 finding, `docs/x.md`: a broken link | **no finding, `.check()` passes** |
| `pointers(c).should().resolve().rule({ id: … })`         | 1 finding, `docs/p.md`: line past end | **no finding, `.check()` passes** |

- **The waiver.** `b/docs/x.md` holds `<!-- eess-exclude docs/links: … -->` above the same link; `a/docs/x.md`
  does not. The finding of `a`'s document is waived by `b`'s comment.
- **The pointed file.** `a/docs/p.md` points at line 9 of `src/long.ts`; `a/docs/src/long.ts` has 1 line, `b`'s has 20.
  The pointer is judged against `b`'s file.

Where the verdict is right, the path is still wrong for the reader: the terminal shows `docs/x.md`, which from
`b` is `b`'s file. The same for `cwd: '.'` (`./docs/x.md`), and for `adrCitationsResolve`, whose `file` is
relative (`docs/adr/001-x.md`) with no `cwd` too. A corpus made with no `cwd`, or an absolute one, reports
absolute paths and is right in all of this.

## Reproduction

The reporter's script, run on a build of `eess-ts-bug-0971`. Its output:

```
links
  judged in a: [
  'docs/x.md: broken link: "gone.md" does not resolve to a file in the rep'
]
  judged in b: []
  .check() in b: passes
pointers
  judged in a: [
  'docs/p.md: stale code pointer: src/long.ts has 1 lines; "src/long.ts:9"'
]
  judged in b: []
  .check() in b: passes
```

```js
// TREE=<a built worktree> node md-chdir-waiver.mjs
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
const M = await import(process.env.TREE + '/packages/md/dist/index.js')
const top = mkdtempSync(join(tmpdir(), 'md-chdir-'))
const put = (p, text) => {
  mkdirSync(join(top, p, '..'), { recursive: true })
  writeFileSync(join(top, p), text)
}
put('a/docs/x.md', '# X\n\n\n[c](gone.md)\n')
put(
  'b/docs/x.md',
  "# X\n\n<!-- eess-exclude docs/links: another folder's waiver -->\n[c](gone.md)\n",
)
put('a/docs/p.md', '# P\n\n`src/long.ts:9`\n')
put('a/docs/src/long.ts', 'one\n')
put('b/docs/p.md', '# P\n')
put('b/docs/src/long.ts', 'line\n'.repeat(20))
process.chdir(join(top, 'a'))
const links = M.links(M.corpus({ roots: ['x.md'], cwd: 'docs' }))
  .should()
  .resolve()
  .rule({ id: 'docs/links' })
const pointers = M.pointers(M.corpus({ roots: ['p.md'], cwd: 'docs' }))
  .should()
  .resolve()
  .rule({ id: 'docs/pointers' })
for (const [name, rule] of Object.entries({ links, pointers })) {
  process.chdir(join(top, 'a'))
  const own = rule.violations().map((v) => `${v.file}: ${v.message.slice(0, 60)}`)
  process.chdir(join(top, 'b'))
  const other = rule.violations().map((v) => `${v.file}: ${v.message.slice(0, 60)}`)
  let ended = 'passes'
  try {
    rule.check()
  } catch (e) {
    ended = e.name
  }
  console.log(name, '\n  judged in a:', own, '\n  judged in b:', other, '\n  .check() in b:', ended)
}
```

## Root cause

The corpus keeps its root as given (`packages/md/src/corpus.ts:89`), and two reads made at judging take a
relative path from the working directory of the process:

- **The waiver:** the kernel reads the waivers of a finding's `file` from the disk by that path
  (`native/crates/eess-kernel-native/src/filters.rs:207`). For `docs/x.md` that is the file under the folder
  the process stands in.
- **The pointed file:** the engine reads a pointer's target under the corpus's root
  (`native/crates/eess-md-native/src/pointers.rs:333`), which is `docs`, relative.

[Bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)'s rule for a
recorded call (its paths written from where the process stands, `packages/core/src/native-seam.ts:75`) is never
asked here: eess-md's own rules are judged over the corpus the engine holds, and no call is made again.

## Why it matters

The same class as [bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md),
which said eess-md was right after a move: it is right in which documents it judges, and not in what it reads
for them afterwards. A waiver in one folder silences a finding in another, and nothing in the output says so.

## Fix

Not built, not decided. Both reads are in the Rust kernel and engine: a pull request of its own. To settle:
whether a corpus's root is kept absolute in the engine while `file` stays as written in the making folder, or
whether the two reads are given the folder the corpus was made in; the kernel's waiver read is shared by every
dialect whose `file` can be relative, and is being changed for the Python host on the branch `eess-py`, so the
two are one design. Then what a relative `file` reads as after a move (the path from where the process stands,
as eess-gherkin's and eess-mermaid's since
[bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)), and
`adrCitationsResolve`'s relative `file` for a corpus made with no `cwd`.

## Verification

- [ ] Red test written first, through `.check()`: both rows of the table, red after the change of folder.
- [ ] The same for a waiver in the making folder's own file: still honoured after the change of folder.
- [ ] A relative `file` after a move leads to the file it names; unchanged in the making folder, or the change
      is a decided answer.

Deferred: none
