# Proposal 041 — md: the author names folders the corpus does not enter

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed in the engine's load, both hosts and the guide; the cost and every alternative measured in [spike 1109](../spikes/1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md); the option itself not spiked.
**Priority:** Medium — a cost, never a verdict: a corpus beside a large folder that is not the project's documents takes seconds to a minute for a rule file, and nothing its author writes avoids it. It widens adoption (a Python or a data project is not shaped like a Node one) and closes no false green.
**Origin:** inbound · a second Python adopter's run of eess-md 1.0.6 over its documents, 2026-12-28 (54 s for two rules over 91 documents beside four million files that its `.gitignore` leaves out: its figures), measured here on a generated tree; and the reporter of [bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md), 2026-11-28, whose record ends "If an option that removes paths from the index is wanted, that is a proposal, not this bug."
**Affects:** eess-md's `corpus()` in every host (`packages/md/src/corpus.ts`, `packages/md/python`, `native/api/eess-md.json`), the engine's load (`native/crates/eess-md-native/src/cmd/loaded.rs`), and the words of a broken link and a broken pointer whose target lies in a folder not entered.

## Problem

`corpus()` lists every file under its root before it reads its roots, so that a link or a `path:line` pointer to any
file resolves. It leaves a folder out by its name alone, and there are seven names, a Node project's: `node_modules`,
`.git`, `dist`, `coverage`, `.output`, `.nuxt`, `.vercel`. An author has no word for "do not enter this folder":

- `roots` say which documents load, after the walk;
- `ignore` says which Markdown files are not documents, after the walk, and by design keeps them in the index, so that
  a link into an ignored folder resolves ([bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md));
- the seven names are not the author's to add to.

So a project with a folder of data, a virtual environment, a build's output or a vendored tree pays for every file in
it, once for each rule file, and holds every path in memory ([bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)).

## Evidence

From [spike 1109](../spikes/1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md), on a generated tree of
the adopter's shape (91 documents; 4,116,000 files in one folder that `.gitignore` names), released eess-md 1.0.6, on a
disk that had read the names before. Every row is the cost **before** the per-path fix named under the table:

| what bounds the walk                               | Python         | Node           | paths in the index |
| -------------------------------------------------- | -------------- | -------------- | ------------------ |
| nothing (today)                                    | 10.4 s, 963 MB | 12 s, 1,698 MB | 4,127,094          |
| the folder not entered (this proposal)             | 0.11 s, 38 MB  | 0.10 s, 77 MB  | 11,094             |
| the index made of what git sees (a later proposal) | 0.09 s, 34 MB  | 0.07 s, 73 MB  | 94                 |

The adopter's own figure was 54 s: the same walk on a disk that had not read the names, which nothing but not entering
the folder spares.

The walk's own work for each path is being cut under [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)
(pull request 511), and that weakens this case without closing it. Measured there on 91 documents beside 1,000,000
files, processor time in Node: 6.8 to 7.0 s before, 2.3 to 2.8 s after, with memory unchanged at 445 MB. The table's
tree was not measured again after the fix. What this option would still save is the remaining third, the memory, and
the listing of a cold folder.

The survey:

- **The engine's half exists.** The load request takes the names of the folders a walk does not enter
  (`native/crates/eess-md-native/src/cmd/loaded.rs:505`); Node sends the seven (`packages/md/src/corpus.ts:90`), Python
  sends `true` and the engine uses its own seven (`packages/md/python/src/eess_md/_runtime.py:324`). It takes names at
  any depth, not paths.
- **A link into a folder not entered says nothing of why.** Measured: a link into `node_modules` is reported as
  `broken link: "../node_modules/p/i.js" does not resolve to a file in the repo`, the words of any broken link. The
  file is on the disk; the reader is told it is not in the repository.
- **The family's other words for leaving something out**, none of which is this: eess-md's `ignore` (globs of Markdown
  files that are not loaded as documents and stay in the index); eess-py's `project(ignore=…)` (globs of files that are
  not the project's, which the rules do not judge and which a rule that names one is told of); eess-ts has none of its
  own (the project is what its `tsconfig.json` includes); eess-gherkin leaves out three names
  (`native/crates/eess-gherkin-native/src/load.rs:123`) and eess-crossvalidate the same seven. "Ignore" already means
  two things in two dialects, and in both it is about what is judged, not what is listed.
- **A text corpus has said why such a folder matters**: a key under one of the seven names is refused, for "a test
  over it would pass on a file CI cannot see" (`native/crates/eess-md-native/src/corpus_load.rs:379`).

## Proposed API

A shape to argue with.

```ts
corpus({ roots: ['docs/**', '*.md'], notEntered: ['data', 'backend/.venv'] })
```

```python
corpus(roots=["docs/**", "*.md"], not_entered=["data", "backend/.venv"])
```

- Each entry is **a folder's path from the corpus's root** (`cwd`), not a glob and not a bare name: `data` is the
  folder `data` at the root and no other, so `docs/data/` is still read.
- The walk does not enter it. Nothing under it is in `fileIndex`, is loaded as a document, gives a folder term, or is
  found by a pointer's bare name. The seven built-in names stay as they are, at any depth.
- **A link or a pointer whose target lies under such a folder is broken, and the finding says so**: that the corpus was
  told not to enter the folder, by name, and that the target is therefore not looked for. Whether a target under one of
  the seven names, which today reads as any broken link, gets the same words is an open question below.
- **It is not `ignore` and changes nothing `ignore` does.** `ignore` still keeps its files in the index and its links
  resolving. A corpus may write both.
- Refused, as a dead root is: an entry that names no folder on the disk; an entry that is not a path under the root (a
  leading `/`, a `..`, a glob's characters); a root that can only match files under an entry.
- A text corpus (`corpusFromText`) has no walk and does not take the option.

The name is the engine's own word for it ("the folders a walk does not enter"). `skip`, `exclude` and `ignoreDirs` were
considered: the first says nothing of what is skipped, the second is `tsconfig.json`'s word for something else, and a
third meaning of "ignore" beside the two above is one too many.

## What it is not, and what comes after

- **Not a default.** No corpus that does not write the option is read differently, so it is a `minor`.
- **Not git's listing.** The spike's other design, the index made of what git sees, needs no list at all and makes a
  local green mean what a clean checkout's does; it also changes what a rule says where a link reaches an ignored file
  that CI builds, and it needs a decision record for a host starting `git`. It is its own proposal. If it comes, this
  option stays: for a project that is not a git repository, and for a large folder that git tracks (a vendored tree,
  committed data). Whether the two may be written together is that proposal's question.
- **Not more built-in names.** A list of what ecosystems build into is never complete, each new name turns a link into
  a folder so named red for everyone, and it would not have helped: the adopter's folder was called what its data is.

## Alternatives considered

Each measured or read in the spike.

- **`ignore` applied to the walk.** What the first reporter expected. It turns a link into an ignored folder from
  resolved to broken for every corpus that has one: a designed and documented green turned red.
- **The roots bound the walk.** Fast, and wrong for the purpose: with the corpus's `cwd` at the documents' folder,
  the generated tree gives 180 findings on correct documents, every link and pointer that leaves the folder.
- **Ask the disk for each target and list only the roots.** Four readers of the index ask about one path; eight need
  the whole list, one of them the public `fileIndex`. It is a redesign of those, and a bare-name pointer would pay for
  the whole walk again.
- **A text corpus of what git sees, written by the rule file.** It works today (0.1 s, the same verdict) and is what
  the adopter now does; a finding's location is then printed under the text corpus's own root, and every text file is
  read by the rule file. A workaround, not the product.

## Size

About three tasks: the engine's load (paths and not names, the refusals, the finding's words, recorded cases; and, if
the open question on the seven names is answered yes, a decided answer for their changed words); the option in the API description and
both hosts; the pages (the guide's paragraph on `ignore`, the Python page, the two READMEs) and the close of
[bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)'s open lines. No
decision record and no new crate.

## Acceptance criteria

- A corpus that names a folder lists nothing under it: `fileIndex` holds no path of it, and the load's work does not
  grow with what the folder holds. Break class: the folder is listed and filtered after. The test counts listings, not
  seconds.
- A link and a pointer into a named folder are findings that name the folder and say it was not entered (and those into
  one of the seven names too, if that open question is answered yes). Break class: the old words, which say the file is not in the repository.
- An entry that names no folder is refused; so is a glob, an absolute path, and a root under an entry. Break class: a
  misspelt entry is passed over in silence and the walk is as slow as before, with nothing said.
- `data` leaves out `data/` and not `docs/data/`. Break class: matching by name at any depth, as the seven are.
- A corpus without the option gives the answers it gave: every recorded corpus unchanged. A corpus with `ignore` and
  no `notEntered` still resolves a link into the ignored folder.
- Both hosts take the option and send the same request; the Python host needs no Node.

## Open questions

- The name, and whether Python's is `not_entered` by the builders' usual spelling.
- Whether the changed words for a link into one of the seven names belong here or in a bug of their own: they change
  a message of an existing finding, which the recorded answers hold.
- Whether eess-crossvalidate's and eess-gherkin's walks take the same option, or this is eess-md's alone until asked.
- Whether an entry may be a glob after all (`**/.venv`), for a monorepo with one environment in each package.

## Scope

One option of `corpus()` and the words of the findings it causes. Not: what `ignore` does; the built-in names; git's
listing; the walk's speed for each path it does list.
