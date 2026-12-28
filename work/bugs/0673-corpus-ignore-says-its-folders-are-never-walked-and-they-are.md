# Bug 0673: `corpus()`'s `ignore` says its folders are never walked, and they are

## Status

- **State:** Draft — reproduced 2026-11-28 on main (8595143c, Node 24.22.0) in a scratch directory;
  no red test yet. The 404 the report describes is [bug 0446](./0446-a-link-to-an-untracked-file-resolves.md)'s
  defect; what is new here is the `ignore` option's contract.
- **Fixed in part, 2026-12-09, in the native release:** `CorpusOptions.ignore`'s comment says what
  it does: a matching path stays in `fileIndex`, a link into it resolves, and only the built-in folders are
  never walked (`packages/md/src/corpus.ts:39-45`), and the packages/md README's `ignore` example says
  the same; the engine is unchanged, its reading pinned by 11 recorded corpora with `ignore` (the
  native-engine work's findings 0007 and 6089). The record stays open: its Verification's two tests (the
  `corpus.d.ts` comment, the `corpus()` pin) are not written.
- **Severity:** Low — a link into an `ignore`d folder resolves, as [plan 0404](../plans/completed/0404-md-one-link-resolver-names-each-case.md)
  designed it to, and only a fragment on it is reported. The defect is the option's documentation,
  which promises the folder is never walked: a reader who adds `.claude/**` to `ignore` to keep
  links out of a local worktree gets no change, and no finding saying so.
- **Origin:** inbound · seen through an adopter's tooling (unnamed), handed over 2026-11-28 by the native-engine work in a separate clone.
- **Reported:** 2026-11-28

## Symptom

A scratch directory holding `docs/a.md`, `.claude/worktrees/x/notes.md` and `vendor/old.md`, where
`docs/a.md` is:

```markdown
# A

[notes](../.claude/worktrees/x/notes.md)

[old](../vendor/old.md)

[frag](../vendor/old.md#old)
```

`links(c).that().areInternal().should().resolve()` over `corpus({ cwd, roots: ['**/*.md'] })`:

```text
ignore = undefined
  documents: [ 'docs/a.md', 'vendor/old.md' ]
  fileIndex: [ '.claude/worktrees/x/notes.md', 'docs/a.md', 'vendor/old.md' ]
  violations: 0 []
ignore = ["vendor/**",".claude/**"]
  documents: [ 'docs/a.md' ]
  fileIndex: [ '.claude/worktrees/x/notes.md', 'docs/a.md', 'vendor/old.md' ]
  violations: 1 [
  '7 md/fragment-not-judged: the fragment of 1 link into vendor/old.md is not judged: the corpus ignores the file, so this rule cannot judge whether it names a place there (docs/a.md:7)'
]
```

The `ignore` globs leave `fileIndex` unchanged, and both plain links resolve either way. The same
link into a built-in ignore, `../node_modules/pkg/x.md` with the file present, is reported:
`broken link: "../node_modules/pkg/x.md" does not resolve to a file in the repo`.

The dot-directory asymmetry the report names is separate and is not a defect by itself: `roots` are
picomatch globs without `dot: true` (`packages/md/src/corpus.ts` line 119 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/corpus_load.rs`)), so `**/*.md` loads no
document under `.claude/`, while the walk indexes every file outside the built-in ignores, as it must
for a link to `.github/workflows/ci.yml` to resolve.

## Reproduction

With `MD` the absolute path of a main build's `packages/md/dist/index.js`, in an empty directory `dir`:

```js
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
const { corpus, links } = await import(MD)
const put = (p, t) => {
  mkdirSync(join(dir, p, '..'), { recursive: true })
  writeFileSync(join(dir, p), t)
}
put('docs/a.md', '# A\n\n[notes](../.claude/worktrees/x/notes.md)\n')
put('.claude/worktrees/x/notes.md', '# Notes\n')
const c = corpus({ cwd: dir, roots: ['docs/**'], ignore: ['.claude/**'] })
console.log(
  c.fileIndex.has('.claude/worktrees/x/notes.md'),
  links(c).should().resolve().violations().length,
)
```

Prints `true 0`. By the option's documentation it would print `false 1`.

## Root cause

The documentation and the code disagree. `CorpusOptions.ignore` says "Directories/globs never walked
(build output, deps, VCS). Merged with a built-in set" (`packages/md/src/corpus.ts` line 43 at 8595143), and its
example names 4 of the 7 built-in names (`node_modules`, `.git`, `dist`, `coverage`, `.output`, `.nuxt`,
`.vercel`). The walk is
given only the built-in names (`packages/md/src/corpus.ts` line 88 at 8595143, `BUILTIN_IGNORE` at line 79; the
kernel's walk skips a directory by name, `packages/core/src/file-walk.ts` line 45 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-kernel-native/src/file_walk.rs`)), and `fileIndex` is
every walked path (`packages/md/src/corpus.ts` line 124 at 8595143). The `ignore` matcher (line 121) filters only the
documents loaded (line 158). Link resolution then finds the file in the index
(`packages/md/src/model/resolve-link.ts` line 436 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/resolve.rs`)) and, for a fragment only, reports it as ignored (line 304).

The code is the designed side: [plan 0404](../plans/completed/0404-md-one-link-resolver-names-each-case.md)
made `ignored` a reason a file in the index is not a document, and contrasts it with the built-in
ignores, which are never walked, so a link into one is `missing`. [Bug 0575](./fixed/0575-a-fragment-the-link-check-cannot-judge-passes.md)
built the not-judged finding on it. `corpusFromText`'s `ignore` already says so: "matching paths
stay in the index and are not loaded" (`packages/md/src/corpus.ts:140`). Only `corpus()`'s sentence
is wrong. A glob such as `vendor/**` cannot be merged into a set of directory names in any case.

The local-pass, GitHub-404 effect is not this: `.claude/worktrees/` is not tracked by the
repository's git, and a link to a file git does not track resolving locally is
[bug 0446](./0446-a-link-to-an-untracked-file-resolves.md). Of the fixes it offers, resolving against
what git tracks would also close it for a worktree nested in the checkout; 0446 has not chosen. Removing a path from the index through
`ignore` would not fix that for anyone who did not think to ignore it.

**Added 2026-12-28: what the walk costs is [bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md).**
This record holds what the option says of itself; that one holds the cost of the mechanism it describes, measured on the
released packages (about a second and 50 MB for 200,000 files in a folder `ignore` names), and lists among its
directions the author's word for a folder the walk does not enter, which is the proposal the Fix below leaves open.

## Fix

The obvious candidate: correct `CorpusOptions.ignore`'s comment to say what it does, as
`TextCorpusOptions.ignore` does (an ignored path is not loaded and stays in the index; a link into it
resolves, and a fragment on it is reported as not judged), and say that the built-in ignores are the
only folders never walked. If an option that removes paths from the index is wanted, that is a
proposal, not this bug.

## Verification

- [ ] Red first: a test that reads the `ignore` comment of `CorpusOptions` from the built
      `packages/md/dist/corpus.d.ts` and fails while it says "never walked". It is red today.
- [ ] Beside it, the behaviour the corrected comment states, through `corpus()`: the
      Reproduction's ignored, present file stays in `fileIndex` and the link to it resolves (green
      today; it pins the side the comment now describes).
- [ ] The packages/md README's `ignore` example (`ignore: ['node_modules/**', '.git/**', '.nuxt/**']`)
      reads consistently with the corrected comment.
- [ ] `npm run validate` green.

Deferred: none
