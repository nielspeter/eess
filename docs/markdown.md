# Markdown dialect — `eess-md`

Architecture testing for a **Markdown corpus** — the Markdown dialect of the [eess](/) family. Same kernel, same fluent DSL, applied to your docs instead of your code.

A repo's markdown — docs, ADRs, plans — should stay honest: cross-links resolve, code pointers point at real lines, and (if you use them) ADRs declare how they're enforced. `eess-md` validates all of that declaratively, so you write a rules file instead of a bespoke validator script.

## Install

```bash
npm install -D @nielspeter/eess-md
```

## Example

```typescript
import { corpus, links, pointers } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })

// markdown-to-markdown links resolve
links(c).that().areInternal().should().resolve().check()

// `path:line` code pointers ground against real files
pointers(c).that().areLive().should().resolve().check()
```

A folder that holds history is named in `frozen`, and nothing is frozen unless named:
`corpus({ roots: ['docs/**'], frozen: ['**/completed/**'] })`. Its links are still checked, its pointers
are not. A name that marks no document is refused, so name the folders that you have.

## What did the corpus actually load?

A green rule over an empty corpus is the failure mode this project exists to catch, so
`corpus()` will tell you what it found. The returned `Corpus` is inspectable, not just
something you pass to a builder:

```typescript
import { corpus } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })

// Every document the globs matched, parsed — the denominator behind your rules.
for (const d of c.documents()) {
  console.log(d.relPath, d.frozen ? '(frozen)' : '', `${d.sections.length} sections`)
}

console.log(c.documents().length) // 0 here means the globs matched nothing, not that all is well
console.log(c.root) // repo root the globs, links and `path:line` pointers resolve against
console.log(c.fileIndex.size) // every file under that root — what link/pointer resolution searches
```

Each `MdDocument` carries `relPath`, `file`, `frozen`, `text`, `sections`, `tables`,
`codeBlocks` and the raw mdast `root`, so a one-off question about the corpus is a loop,
not a new rule. The `root` is read-only: it is deep-frozen, so a write to it, or an mdast utility that
transforms a tree in place, throws `TypeError`. Copy it first to transform it:
`structuredClone(doc.root)`. Documents of the same text may share one `root` object, or may not,
so key a per-document cache by the document, never by its `root`.

`corpus()`'s argument is `CorpusOptions`: `roots` (required), `frozen` (as
above), and two more worth knowing about — `ignore` and `cwd` (the repo root
`roots`/`frozen`/`ignore` resolve against — the same thing `c.root` reports
back, and defaults to `process.cwd()` as the second bullet below explains).

A root that matches no file, or only ignored files, while another root loads is refused with an
`ArchConfigError` that names it: a mistyped root would otherwise drop its documents without a word
([bug 0465](../work/bugs/fixed/0465-a-corpus-root-that-matches-no-file-is-dropped-silently.md)). A root that matches files but no Markdown document, such as a code glob (`src/**`) listed beside the
documents, is refused the same way ([bug 0478](../work/bugs/fixed/0478-a-root-with-files-but-no-markdown-contributes-nothing-silently.md)). A root that loads no Markdown on purpose, such as a lane with no records yet, a code glob
a rule reads through the index, or a test fixture that writes only the folder its rule reads, is named in `expectEmptyRoots`. That declaration expires: once
the root loads a document, it is refused until you remove the name ([bug 0475](../work/bugs/fixed/0475-a-corpus-root-cannot-be-declared-empty-and-a-non-markdown-root-is-silent.md)). A test fixture that
builds a shared multi-root corpus can pass `ROOTS.filter((r) => r !== populatedRoot)`.

A `frozen` glob you pass is judged the same way ([bug 0499](../work/bugs/fixed/0499-corpus-does-not-check-its-frozen-globs.md)): one that can never match (a leading `/`,
a `../`) is refused with its correction, and one that marks none of the loaded documents is refused
unless it is named in `expectEmptyFrozen`, the declaration for a lifecycle folder with no record yet.
That declaration expires too: once the glob marks a document, it is refused until you drop the name.
Do not remove a dead frozen glob instead: a record filed there later is read as live, and an absence
rule over the frozen documents never sees it. A corpus that names no `frozen` glob freezes nothing
([bug 0497](../work/bugs/fixed/0497-corpus-freezes-two-folder-names-by-default.md)): which folders hold history is yours to say.

`ignore` is narrower than it sounds, in three ways worth knowing before you rely
on it. It is a **glob over repo-relative file paths**, so a bare directory name
(`ignore: ['drafts']`) matches nothing and reports nothing — write
`'**/drafts/**'`. It is applied **after** the filesystem walk and only decides
which `.md` files become documents, so ignored files still appear in `fileIndex`:
links and `path:line` pointers still resolve into that folder, and
`vocabulary({ fromFolders })` still derives terms from it. And it is **not**
merged with the built-in walk exclusions (`node_modules`, `.git`, `dist`,
`coverage`, `.output`, `.nuxt`, `.vercel`, and the rest of `BUILTIN_IGNORE`) —
those two are separate mechanisms that never see each other.

`sections`, `tables`, and `codeBlocks` are themselves typed: `MdSection`
(`name`, `depth`, `line`), `MdTable` (`header`, `rows`, `rowLines` — one real
source line per body row, parallel to `rows`, so a table finding cites the
exact row — `line`, and `sectionPath`, the enclosing heading names outermost
first; every table, one in a list item or a blockquote included, under the headings open where its
container is, the top-level tables first so a first-match reader takes one of them where one matches,
[bug 0292](../work/bugs/fixed/0292-a-table-nested-in-a-list-never-reaches-the-model.md)), and `MdCodeBlock` (`lang`, `value`, `line`; every code block at any depth, one in a list item or a
blockquote included, in document order). Every `line` is 1-based
and comes from the real mdast position, not a derived offset.

Two things worth knowing:

- **`frozen` documents are loaded, not skipped.** They appear in `documents()` with
  `frozen: true`; it is the rules that treat them as history. So `documents().length` is
  the total, and `documents().filter((d) => !d.frozen).length` is what a gate will fail on.
- **`root` defaults to `process.cwd()`**, which is why a gate run from a subdirectory
  silently resolves a different set. If a corpus comes back smaller than you expect, print
  `c.root` first.

`@nielspeter/eess-gherkin`'s `features()` returns the same shape of answer — `root`,
`features()` and `scenarios()` — for the same reason.

## A corpus from text, for tests

To test a rule without a directory on disk, or to read records you hold as text, build the corpus from text. `corpusFromText(files)`
takes a map of repo-relative POSIX path → text: the documents, and any other file a link or
pointer names. It returns an ordinary `Corpus`, so every builder, condition and preset takes it.

```typescript
import { corpusFromText, links, pointers } from '@nielspeter/eess-md'

const c = corpusFromText({
  'docs/guide.md': '# Guide\n\nSee [setup](./setup.md) and `src/app.ts:2`.\n',
  'docs/setup.md': '# Setup\n',
  'src/app.ts': 'export const a = 1\nexport const b = 2\n',
})
links(c).should().resolve().check()
pointers(c).that().areLive().should().resolve().check()
```

It is `corpus()` with the walk swapped out, so links and pointers resolve as they would over the
same files on disk; a parity test over this package's own fixture trees holds that ([plan 0455](../work/plans/completed/0455-a-corpus-built-from-text.md)). The
options, `TextCorpusOptions`, are `corpus()`'s, with two differences: `roots` defaults to every `.md` key in the map, and
there is no `cwd`. `frozen` keeps its default, so a document under `completed/` is frozen here too.
A pointer's target is in the map or it is not there: the text corpus never reads your real code.
`root` (what each document reports in `file`) defaults to `/__eess_text_corpus__/<hash>`, named by
the map's content, so equal maps share a root and different maps never collide. So a test asserts on
a finding's `element` or a document's `relPath`, or sets `root` itself, rather than on `file`, which
carries that placeholder. Leave `root` unset otherwise: a root names one text per path for the realm (the process, or one worker thread), so a fixed `root` reused with other texts is refused.

A waiver directive (`<!-- eess-exclude … -->`) in a text corpus applies exactly as it would on disk:
the corpus registers its texts with the kernel, which reads a violating document's waivers from them
and never from the disk ([ADR-024](../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)). A waiver with no reason, and one that waives nothing, is a finding
of the rule it names, and a directive shown in backticks or in a fenced block is text, all as on disk
([where a fence is not enough](#showing-a-directive-without-meaning-it)). A rule that
reports a document by its `relPath` instead of its `file` is not covered: the kernel reads that
relative path from the working directory ([bug 0633](../work/bugs/0633-a-correspondence-reports-a-document-by-its-relative-path.md)).

What cannot behave as on disk is refused with an `ArchConfigError`, never silently different:

- **a key that is not one repo-relative path**: absolute, with `..`, `./` or `\`, or not
  normalised (`a//b.md`);
- **a key that is also the directory of another** (`a` beside `a/b.md`);
- **two keys that differ only in letter case** (`docs/a.md` beside `docs/A.md`, or `Docs/` beside
  `docs/`): a case-insensitive disk, the macOS and Windows default, cannot hold both;
- **a key under a directory `corpus()` never walks** (`node_modules/`, `.git/`, `dist/`, …);
- **a `root` that exists on disk, is relative, overlaps another text corpus's root, is already used
  for other texts, or lies under or above `/__eess_text_corpus__`**;
- **`pointers(c).should().resolve({ externalRoots })` over it**: external roots are read from the
  real disk, so the test would ground on one checkout and skip on another. Test them with
  `corpus()` over a fixture.

An empty map loads no documents, as `corpus()` over an empty tree does, and a rule over it gets the
empty-source configuration finding, which outranks `.expectEmpty()`. A rule meant to pass on "no
matching documents" needs at least one document in the map, so that the source is not empty and
the selection is.

### Reading one record's field from text

A board or a report that holds records as text (read from another branch, say) reads a field the
way `haveField` decides it with `corpusFromText` and `resolveFieldValue`
([proposal 028](../work/proposals/promoted/028-md-one-documents-field-read-as-the-gate-reads-it.md), ask 2):

```typescript
import { corpusFromText, resolveFieldValue } from '@nielspeter/eess-md'

const c = corpusFromText(records) // { 'work/plans/0009-x.md': text, … }
for (const doc of c.documents()) {
  const r = resolveFieldValue(doc, { label: 'Status', forms: ['bold', 'plain'], region: 'header' })
  // r.kind is 'value', 'absent' or 'unreadable', as haveField decides it
}
```

Leave `root` unset. A record that holds a waiver directive reads like any other: the reader is not a
rule, and the corpus no longer refuses the directive.

The cost depends on whether the texts are new to the process. eess-md keeps a per-process memo of
parsed texts, and a board that reads another branch reads texts it has not seen. Measured 2026-12-11
on eess's native engine (the library `npm run build` makes), Node 24.22, over the 652 `.md` files git
lists under this repository's `work/` (records, boards and indexes), with the options in the example
above, by [plan 0632](../work/plans/completed/0632-a-text-corpus-honours-its-waivers.md)'s method:
the files read into memory before timing, three runs, a new process each:

| what                                   | first read (texts new to the process) | repeat read (texts seen before)     |
| -------------------------------------- | ------------------------------------- | ----------------------------------- |
| one corpus over all 652                | 0.69–0.72 s to build                  | about 0.28 s to build               |
| reading every document's field         | 0.28–0.32 s                           | the same: the memo does not help it |
| a corpus per record, reading one field | about 2.5 ms a record                 | about 1.25 ms a record              |

So the first read of a large board costs most of a second; the parse is most of it.

## What it checks

- **Links** — internal cross-links between markdown files resolve to real targets. Static-site conventions are supported (extensionless links, `index.md` directories, a site root) via options on `.resolve()`.
- **Pointers** — inline `path:line` references (the code pointers you scatter through plans and ADRs) point at files that exist, at lines that exist. Liveness is fence-aware, so example pointers inside code blocks aren't treated as live claims. A pointer resolves by path suffix by default, so `admin/index.vue:2` finds the one file whose path ends that way; a **bare name matching several files is a violation** naming the candidates, because it does not say which one you meant. Pass `{ paths: 'exact' }` to require full repo-relative paths instead.
- **Frozen roots** — completed/archived docs describe the world as it was. Their links are still gated; their pointers are not examined at all, so pointer drift in them is neither reported nor fatal. To get a report, select them explicitly: `pointers(c).that().areFrozen().should().resolve().warn()`.

### Sanctioning a finding, and why a table cell cannot

A finding you mean to keep is waived with an exclusion comment — the family
mechanism, documented in [Violation reporting](./violation-reporting.md):

```markdown
<!-- eess-exclude corpus/pointers-resolve: illustrative, not a live claim -->

An example pointer: `src/example.ts:12`
```

**Two things bite here specifically, and eess tells you about both.**

A directive covers only the **next line**. A GFM table puts every cell on one
physical line, so a directive written inside a cell covers the next _row_ — never
the finding beside it. It is well-formed, correctly spelled, and does nothing,
which is an error of the rule it names, at the comment's line: so is a waiver left
over a line that has since been mended, in any document of the corpus. Take it out
with the fix ([Violation reporting](./violation-reporting.md) says when, and what
two rules of one id do).

The region form works around a table:

```markdown
<!-- eess-exclude-start corpus/pointers-resolve: dated citations, not live -->

| Rule | Pointer           |
| ---- | ----------------- |
| a    | `src/moved.ts:12` |

<!-- eess-exclude-end -->
```

Note the cost: wrapping a whole table waives that rule for **every row in it**,
which is coarser than the one row you meant. There is no finer instrument today.

The second: an exclusion matches a finding **by rule id**, so a chain that never
calls `.rule({ id })` has nothing to match and no directive can apply to it. eess
says so, and names the file and lines it found directives on.

### Showing a directive without meaning it

A page that teaches the syntax holds directives that are examples. In backticks, in a fenced block and in
an indented one they are text. In three places the kernel does not see that they are
([bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md)): a fence inside a blockquote or an alert (`> [!NOTE]`), a value in
front matter, and `// eess-exclude …` written in a sentence. There an example with the id of a rule you
have is read as a waiver: it is an error where it waives nothing, and it waives a finding on the line
under it. Write it in backticks, which holds in all three, or with an id no rule holds, such as
`your/rule`.

## Documents, links, pointers, and task items

`docs()`, `links()`, `pointers()`, and `taskItems()` are peer entry points — each
returns its own rule builder (`DocsRuleBuilder`, `LinkRuleBuilder`,
`PointerRuleBuilder`, `TaskItemRuleBuilder`), all on the same
`.that().should().check()` chain:

```typescript
import { corpus, docs, links, pointers } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })

// DocsRuleBuilder — .that() predicates filter documents (resideInFolder,
// resideInFile, haveNameMatching); haveSection is dual-use, a predicate
// before .should() and a condition after it.
docs(c).that().resideInFolder('docs/adr/**').should().haveSection('Context').check()

// LinkRuleBuilder — element type MdLink (url, text, line, external, doc).
// .resolve() takes LinkResolveOptions for static-site conventions.
links(c)
  .that()
  .areInternal()
  .should()
  .resolve({ tryExtensions: ['.md'], tryIndex: 'index.md' })
  .check()

// PointerRuleBuilder — element type MdPointer (path, startLine, endLine,
// raw, line, doc). .resolve() takes PointerResolveOptions.
pointers(c)
  .that()
  .areLive()
  .should()
  .resolve({ paths: 'suffix', externalRoots: ['../legacy-repo'] })
  .check()
```

`links()`'s elements are `MdLink` — every `[text](url)` occurrence, and every
reference-style link (`[text][label]`, `[label][]`, `[label]`) whose label has a
definition (`[label]: url`), with `.doc` pointing back to its `MdDocument`. A
reference-style link carries its definition's URL and, as `.definition`, the
definition's label and line: `.resolve()` reports a broken one once, at the
definition, however many references use it, with at most one fix over the
definition's URL. A label matches its definition as the CommonMark spec says,
by Unicode case fold (`[ẞ]` finds `[SS]`), the first matching definition used.
`.beLinkedBack()` reports a reference-style link once, at its definition, too, and an
exclusion comment for such a finding goes above the definition, not the reference.
A reference whose label has no definition (`[text][gone]`, `[gone][]`) is not a link
but text, so `links()` does not read it; find it as text of a shape you name, with
`mentions()` and an absence rule, as
`examples/md/a-reference-with-no-definition-is-reported.test.ts` does.

An HTML link in raw HTML is a link too: every `<a>` and `<area>` with an `href`,
in any letter case and any quoting, in an HTML block or inline, at the line the
`href` sits on, its value decoded (`./R&amp;D.md` is `./R&D.md`). It is read as
GitHub renders it: inside an HTML block, as a browser reads the tags, so a fence
or a code span there, and the content of `<script>`, `<style>`, `<textarea>`,
`<title>` and `<pre>`, can hold one; a comment, CDATA, and a tag inside another
tag's quoted value hold none. Its `.text` is the text a reader sees in the element, tags cut
(empty for `<a><img></a>`), it gets no autofix, and it is declared by `areLabelled()` and
`areInSection()` as an inline link in the same block is, except in an HTML block
of its own (a `<ul>` under `**Links:**` declares nothing). Not read: `:href`,
`v-bind:href`, `data-href`, `xlink:href` and a component's `href` prop, which
are not HTML's `href`. GitHub removes `<area>`; eess-md reads it, since HTML
defines it as a link. An HTML link eess-md cannot read is reported as
`md/unread-link`, which nothing can suppress (`.excluding()`, `.warn()`, a
baseline), wherever the rule's predicates reach it: a tag a blank line cuts
inside its block (`split-tag`: remove the blank lines), a tag that never closes
in its block (`unterminated`: close it), and an `<a>` the Markdown parser reads
as text because an unquoted value holds a `/` (`unquoted-slash`: quote it). A
fourth cause, `refused-tag` (write the link in Markdown), reports a refusal no
measurement explains; no input reaches it today. It
is not counted in `examined`, and `.select()` refuses rather than drop it. Where
an unread link is another subject's evidence, that subject is undecided, not
"has none": a section whose only link is unread is `md/unread-link` under
`.should().haveLink()` (not "holds no link"), is reported and never selected under
`.that().haveLink()` (as the rule's own undecided finding, under its rule id, with the
remedy in its message; its `.select()` refuses), and a target whose only link
back may be an unread one is `md/unread-link` under `.beLinkedBack()` (not "does
not link back"), each site once per rule (two sites on one line with the same remedy are
one finding). A label whose list holds only an
unread link is not an empty declaration. `.areInternal()`/`.areExternal()` split on
whether the URL carries a scheme; `LinkResolveOptions` (`tryExtensions`,
`tryIndex`, `rootDir`, `resolveDirectories`, `anchorRule`) is what makes `.resolve()`
understand a static site's routing instead of only a repo-hosted one.

**A link's `#fragment` is checked.** On a loaded corpus document, or on the linking
document itself (`#section`, `./this.md#section`), `.resolve()` reports a fragment that
names no anchor, and one whose percent-encoding does not decode: `broken fragment:
"./b.md#gone" — "#gone" is no heading or anchor in docs/b.md under the GitHub anchor
rule`, with the nearest anchors (`#going`) on its `Fix:` line, so a baseline entry for it holds
when the target's other headings change. Every link form is checked, an `<a href="#…">` in raw
HTML included. A fragment that names the `id` of an element the rule does not count (a `<span>`
under GitHub's) is reported as that, not as a missing anchor. A line fragment (`#L5`, `#L5-L9`,
`#L5C3`) names a line, not an anchor, on a file that is not Markdown and after `?plain=1`
(GitHub's source view of a Markdown file): each line must be within the file and each column
within its line (`broken fragment: "./a.ts#L40" — "#L40" is past the end of src/a.ts, which has
31 lines`). A document's anchors are every heading at any depth (in a
blockquote or a list item too) plus the HTML anchors its renderer keeps. They come from
the **anchor rule** of the renderer that publishes the linking document, passed as
`LinkResolveOptions.anchorRule`; the default, `githubAnchors`, is github.com's: heading ids
as `github-slugger` makes them (lowercased, punctuation removed, a repeated heading numbered
`-1`, `-2`), each also reached as `user-content-…`, and `id` or `name` on an `<a>`. A
heading's text is its text and inline code, without raw HTML, an image's alt or a break.
The comparison is exact after percent-decoding, letter case included, and the finding
names an anchor that differs only in case. `#top` in any case and an empty `#` name
the top of the page. A site published by another renderer passes its own rule, an
`AnchorRule`: a `name`, `ids(headings)` (every heading's text in document order, in;
their ids, one each, out), optional `aliases(id)`, and `keepsHtmlAnchor(element,
attribute)`, and optional `directoryPages`. One corpus checked under two rules gives each its own
answer. A Markdown file the corpus did not load is read for its anchors alone, and a fragment on
a directory link is judged against the page the rule names for a directory (GitHub's:
`README.md`), loaded or not. Anything else — a fragment on a file the corpus ignores, on a file that is not text (a PDF, an
image: a file holding a NUL byte or bytes UTF-8 does not decode, or opening `%PDF-`, has neither
anchors nor lines), an anchor on a text file that is
not Markdown, a directory with no such page, a file that cannot be read, or a hand-built link from
a document the corpus did not load — is not judged, and says so: one `md/fragment-not-judged` finding (`FRAGMENT_NOT_JUDGED`)
per target file and cause, naming the links it covers, which `.excluding()`, `.warn()`, an
exclusion comment and a baseline cannot hide. Of the steps here only `.resolve()`
reads the fragment: `haveLiveTargets()`, `beLinkedBack()` and `mentions()`' own steps ask about
the target and ignore it. A function of your own over a mention is handed the verdict, as
`link.target.fragment`, under the anchor rule you give `mentions(c, { pattern, resolve })`.

`pointers()`'s elements are `MdPointer` — every `path.ext:line[-end]` citation
in prose (fenced/indented code is excluded, per "What it checks" above).
Besides `paths` (`'suffix'` vs `'exact'`), `PointerResolveOptions.externalRoots`
lets a pointer ground against a directory outside this repo (a legacy codebase
a traceability matrix cites) instead of only the corpus's own file index;
`presentExternalRoots(roots)` — the subset of those roots that actually exist
on disk — is what a caller uses to report that scope honestly in a gate's
summary line rather than silently skipping unreachable pointers.

`taskItems(c)` — a peer of `docs()`/`links()`/`pointers()` — builds a
`TaskItemRuleBuilder` over the corpus's GFM task-list items (`- [ ]` /
`- [x]`), and any extra mark you declare (see "Box marks" below). Its elements
are `MdTaskItem` (`mark`, `state`, `checked`, `text`, `line`, `doc`), with a
`state` of `'open'`, `'done'` or `'unjudged'`; `.areOpen()` selects
`state === 'open'` and `.areChecked()` `state === 'done'`. A box's `text` is all of its own content:
every paragraph of the item and every sub-item that is not itself a box, joined
by single spaces. The underlying extraction,
`collectTaskItems(root, { marks, source })`, takes the document's text as
`source` (mdast resolves an escaped `\[` away, and only the text tells it
apart) and returns the doc-less `MdTaskItemRef`. It returns every box, including
the ones a rule cannot read, so its `state` can also be `'undeclared'` or
`'malformed'`, with `checked: false`. Pass your shared marks (see "Box marks"
below), report a box you cannot read, and only then filter on `state`, never on
`!checked`. A filter to `'open'` alone drops an undeclared mark without a word:

```ts
import { collectTaskItems, corpus } from '@nielspeter/eess-md'

const BOX_MARKS = { '~': 'open', '→': 'unjudged' } as const

for (const doc of corpus({ roots: ['work/**'] }).documents()) {
  const boxes = collectTaskItems(doc.root, { marks: BOX_MARKS, source: doc.text })
  const unread = boxes.filter((b) => b.state === 'undeclared' || b.state === 'malformed')
  if (unread.length > 0) {
    throw new Error(`${doc.relPath}: ${String(unread.length)} box(es) this caller cannot read`)
  }
  const open = boxes.filter((b) => b.state === 'open')
  console.log(doc.relPath, open.length)
}
```

A task item inside fenced code or a blockquote is excluded for free — but by two different
mechanisms, worth knowing if you ever debug a box that vanished. Fenced code is
never a `listItem` in mdast at all, so it costs nothing. A blockquote **does**
produce a `listItem`, and `collectTaskItems` skips it deliberately with an
`inBlockquote` flag — a guard that exists, not an absence. It's the primitive `honestyAtClose`'s
ledger reconciliation is built from (see "Ledger reconciliation" below), and
is exported for a caller who wants task items without going through the
corpus builder chain.

### Box marks

GFM reads `[ ]` as open and `[x]` (or `[X]`) as done. A corpus that writes other
marks, such as `[~]` for partly done or `[→]` for moved to another record,
declares what each one means, as `'open'`, `'done'` or `'unjudged'`:

```ts
import { corpus, taskItems } from '@nielspeter/eess-md'
import { honestyAtClose } from '@nielspeter/eess-md/rules/ledger'

// One constant, passed to every call that reads boxes. [→] is a box moved to another record:
// it neither blocks a close nor is verified done, so it is unjudged, never done.
export const BOX_MARKS = { '~': 'open', '→': 'unjudged' } as const

const c = corpus({ roots: ['work/**'] })

taskItems(c, { marks: BOX_MARKS }).that().areOpen().should().notExist().check()
honestyAtClose(c, { marks: BOX_MARKS })
```

A declared open mark is an open box, and needs a disposition in a closed record
just as `[ ]` does. A declared done mark is a closed box, so declare `'done'`
only for a mark that means the work is finished. A declaration that is not one
grapheme, that is GFM's own space, `x` or `X`, that is a bracket or whitespace,
or whose state is not one of the three (`undefined` included), is refused with
an `ArchConfigError`, by `taskItems()`, `honestyAtClose()` and
`collectTaskItems()` alike.

A mark nobody declared is `md/undeclared-box-mark`, reported once per document
and mark. A near-GFM box (`[ x ]`, `[x]done`, an empty `- [ ]` or `- [x]`) is
`md/malformed-box`, reported once per box. Both are configuration findings: a
`.warn()` rule that carries one fails, and `.excluding()` does not hide them. A
rule reports such a box only when its predicates could have reached it. To clear
one, declare the mark, rewrite the box as `[ ]` or `[x]`, or escape (`\[`) or
code-span a bracket that is not a box.

**Declare the marks once, in one shared constant.** `taskItems()`,
`honestyAtClose()` and `collectTaskItems()` each take `marks`, and a call that
was not given the constant reports every extra mark as undeclared. Two copies of
the declaration drift.

**A mark for a box nobody should judge, such as `[?]`, is `'unjudged'`.**
Declaring such a mark `'open'` asks for a disposition on every box, and
declaring it `'done'` claims work that was never done. An unjudged box is neither:
`.areOpen()` and `.areChecked()` do not select it, so `honestyAtClose` neither
asks it for a disposition nor counts it as finished, and a `deferred→` written on
it is not a deferral.

**Declare `'unjudged'` only if the box never blocks a close in any record:** it
leaves every close rule for good, in live and closed records alike. `[~]` is the
wrong use: it marks unfinished work, which is `'open'`.

An unjudged box is still a `taskItems()` element, with `checked: false`, so a
rule selects it by its mark or by its state. If your records stopped writing a
mark, guard that it does not come back in a live record. Select the retired mark
itself, not the state: `[→]` is unjudged too, and moving a box out of a live record
is normal:

```ts
import { areLive, corpus, inDocuments, taskItems } from '@nielspeter/eess-md'

export const BOX_MARKS = { '~': 'open', '→': 'unjudged', '?': 'unjudged' } as const

const c = corpus({ roots: ['work/**'] })
taskItems(c, { marks: BOX_MARKS })
  .that()
  .satisfy({ description: 'a [?] box', test: (t) => t.mark === '?' })
  .satisfy(inDocuments(areLive()))
  .should()
  .notExist()
  .check()
```

Only a declaration makes a mark unjudged. A mark nobody declared is still
`md/undeclared-box-mark`, and its remedy names `'unjudged'` beside `'open'` and
`'done'`. A rule whose predicate selects the unjudged state also reaches an
undeclared box, so it reports the mark rather than missing it.

### Selecting the links a block declares: `areLabelled` and `areInSection`

A record often declares a relation in one place — a `**Related to:**` line, a
`## See also` section — and the rule is about those links only, not every link
in the document. Two selectors on `links()` pick them out:

```typescript
// Every link a "Related to" label declares must resolve.
links(c).that().areLabelled('Related to').should().resolve().check()

// Every link under a "See also" heading (and its sub-headings) must resolve.
links(c).that().areInSection('See also').should().resolve().check()
```

**`areLabelled(label)`** matches the label exactly, case included, in any of
four forms: `**Label:**`, `**Label**:`, `__Label__:` and plain `Label:`. The
colon is required in every form, so prose that merely begins with the word is
not a declaration. The label is read at the start of a block's content, so it
may follow a list marker (`-`, `1.`), a task box (`[ ]`) or a blockquote `>`.

A link is declared under the label when it sits in the label's **block** or
below it: the paragraph or list item the label opens (a wrapped second line
included), that item's nested lists, and — when the label stands alone on its
line — every list directly after it. A list after an intervening paragraph is
not under the label, and a label with a link of its own does not take the list
that follows it.

The nearest label decides. Walking outwards from the link, the first block that
is the declared label, or that opens with a wrapped label of its own, settles
it. A plain line that is not the label — `Fixes: [b](b.md)`, `Notes:`, a URL
— settles nothing, so an annotated item stays in its declaration and a
`**Related to:**` item under an intro such as `Metadata:` is still read. A
different wrapped label inside the declaration (`- **Supersedes:** [s](s.md)`)
takes its links out of it, and is reported.

**`areInSection(name)`** selects the links under a heading named `name` — a
string matched exactly, or a `RegExp` — at any depth beneath it, until the next
heading of the same or a shallower depth. It reads the sections `sections()`,
tables and `haveSection` read: a heading inside a list item or a blockquote does
not start a section, so it scopes no link, inside its container or after it.

A declaration the selector cannot read selects nothing, and a rule over an empty
selection would otherwise be quiet about it. So a rule built with either
selector also reports what it cannot read, as findings on the rule:

- a wrapped label (`**Related To:**`, `**Related  to:**`) that differs from the
  declared one only in case or inner spacing. The plain `Label:` form is never
  reported this way — prose beginning "related to:" is common — so a plain
  `Related To:` is the one misspelling the rule does not catch;
- a different wrapped label inside the declaration, which takes the links under
  it out of the declaration;
- the label, exact or near, where no block starts — later in a paragraph,
  mid-line, in a table cell or in a heading — where it declares nothing; or at
  a block's start in a form it does not read (`**_Related to:_**`, a whole line
  in bold);
- a wrapped label spelt exactly right with nothing under it: either it names no
  record (`**Related to:** the parser bug`), or it stands alone with no list directly
  under it. A template that writes `**Related to:** none` gets this finding;
  leave the label out instead;
- a heading that misses a **string** `areInSection` declaration by case or
  spacing. A `RegExp` states its own tolerance, so none is reported for it;
- a heading of the declared name inside a list item or a blockquote, which does
  not start a section, in the documents the rule's `inDocuments` scopes admit.

The label scan covers the whole corpus, not only the rule's selection — a misspelt
declaration is, by definition, not selected — so a rule narrowed with other
selectors, and every rule declaring the same label, reports the same findings.
A section's near miss is read only in the documents the rule's `inDocuments`
scopes admit, as for every corpus builder (`sections()` below).
They are ordinary findings, each with its remedy as the suggestion, and each
names its kind at the end of its element — `(near miss)`, `(inside "…")`,
`(not at a block start)`, `(formatting)`, `(empty)` — so
one `.excluding()` sanctions one kind: `.excluding(/→ label "Supersedes" \(empty\)$/)`
accepts a template's `**Supersedes:** none` and still reports everything else
about that label.

Each `MdLink` carries what the selector reads: `block`, the innermost paragraph
or list item holding it, and `blockPath`, every block enclosing it, outermost
first. A label alone on its line counts as enclosing the lists directly after
it, though Markdown does not nest them under it.

These findings come from the rule — `.check()`, `.warn()`, `.violations()`. A
`.select()` over the same chain returns the selected links and carries **no**
such check, so a correspondence side built this way states nothing about a
misspelt declaration.

### A declared link is answered: `beLinkedBack` and `haveLiveTargets`

A declaration is half of a relation. `beLinkedBack()` checks the other half:
each selected link's target links back to the record that declared it.

```typescript
const resolveOptions = { tryExtensions: ['.md'] }
links(c)
  .that()
  .areLabelled('Related to')
  .and()
  .haveLiveTargets(resolveOptions)
  .should()
  .beLinkedBack(resolveOptions)
  .check()
```

**Any link back answers.** Several links back are one answer, a fragment
(`a.md#why`) is still a link to `a.md`, and the back-link may sit anywhere in
the target — which means an incidental mention counts too. A link inside a code
fence or an HTML comment is not a link and does not answer. Both ends resolve
the way `resolve()` does: `beLinkedBack()` takes the same options, so a corpus of
extensionless links passes them once and both directions agree.

**A frozen record cannot answer** — it is history, held to its own time. Add
`haveLiveTargets()`, with the same options, to leave links into frozen folders
out of the selection; it is an ordinary `.that()` filter, so it shows in the
rule's own text and is not counted. Forgetting it fails closed: the link is
examined, and if the frozen record does not link back the finding says so and
names the selector.

The selection is what is examined. A rule whose labels match nothing, or whose
every target is frozen, fails with the zero-examined finding rather than
passing. `haveLiveTargets()` filters on the **target**; a declaration made
_inside_ a frozen record is still examined, and its live target must link back.
That is answerable, so it is checked; to leave history's declarations out, filter
on the source as well — `.and().satisfy({ description: 'are in live records',
test: (l) => !l.doc.frozen })` — the way `pointers().areLive()` filters on the
document a pointer sits in.

A target that cannot answer is one finding, on the declaring link's line, named
`source → target`, with its remedy as the suggestion. The target is the resolved
repo path, except for a missing or external one, which has none and is named by
its URL — write an exclusion against what the finding shows. A file the corpus
did not load for several reasons is reported for the one whose remedy comes
first: not Markdown, then ignored, then outside the roots.

| The target                   | The finding                                             | The remedy                                                |
| ---------------------------- | ------------------------------------------------------- | --------------------------------------------------------- |
| a live record, no link back  | `a.md declares b.md, and b.md does not link back`       | add a link to `a.md` in `b.md`, or remove `b.md`          |
| a frozen record, no selector | `b.md is frozen and cannot answer`                      | add `.haveLiveTargets()`, or remove `b.md`                |
| outside the corpus roots     | `b.md is outside the corpus, so its links are not read` | add its folder to the corpus `roots`, or correct the link |
| ignored by the corpus        | `b.md matches the corpus ignore option, …`              | correct the link, or stop ignoring the path               |
| not a Markdown file          | `b.png is not a Markdown record`                        | declare a record, not a file — a `.png` cannot link back  |
| nothing                      | `b.md does not exist`                                   | correct the link — the same fix clears `resolve()`        |
| a directory                  | `the link names a directory, … not a record`            | link the record's file                                    |
| the record itself            | `the link points at this record`                        | remove it                                                 |
| an external URL              | `the declaration links outside the repository, to …`    | declare a record in the corpus                            |

### Front matter

A document may open with YAML front matter between `---` lines. It is read as front matter — a
`yaml` node in `MdDocument.root`, not a section — only when it is a YAML mapping that parses without
error and holds no task box and no link into the repository in its own lines, as the whole
document parses them: a reference-style link there counts when its definition, in the block or in
the body, names a file in the repository, so `tags: [adr]` beside an `[adr]: ./adr.md` definition is
read as Markdown. Anything else between a first-line `---` and a later one is read as Markdown, so
a document that opens with a horizontal rule keeps its boxes, links and headings checked, and front
matter with a YAML error still appears as a section. When the heading a `haveTitle()` finding
names starts inside that block, the finding says why: "it is in the line-1 `---` block, read as
Markdown, not as front matter, because" its YAML does not parse (the error and its line), it is not
a YAML mapping, it holds no key, or it holds a task box or a link into the repository (its line).
That decides the document's structure, and the links `links()` examines. A renderer such as
GitHub or VitePress drops the block, while a reader of the whole document as Markdown does not
([spike 0613](../work/spikes/0613-which-readers-the-front-matter-guard-answers-to.md)), and a link
only one of them sees cannot be judged: the body reference a definition in the block resolves, or a
body link a fence opened in a YAML value would swallow. Each such internal link a rule reaches is an
unsuppressable `md/link-one-reading-holds` finding (`ONE_READING_LINK`) naming the link and which
reading holds it, and `links().select()` refuses on it; an HTML link either reading cannot read is
`md/unread-link`. Each finding names its remedy: move the link or its definition out of the block, remove one of two
definitions of a label, or close in the block what it opens.
`terms()`, `pointers()` and the ledger read front-matter lines in both cases. TOML (`+++`) front
matter is not recognised and is read as Markdown.

### Resolving a link yourself: `resolveLink`

A condition over links usually needs to know where a link points. Don't
re-implement that: `resolveLink(link, corpus, options?)` is the resolver
`.resolve()` itself uses, so a custom rule and `.resolve()` cannot disagree. It
takes the same `LinkResolveOptions` and returns one named case. No URL makes it throw; an
`anchorRule` that breaks its contract (not one id per heading) is an `ArchConfigError`:

| `kind`          | meaning                                                                                                           |
| --------------- | ----------------------------------------------------------------------------------------------------------------- |
| `document`      | an existing, loaded corpus document (`path`, `doc`, and `fragment` when the URL has one)                          |
| `not-in-corpus` | an existing file the corpus did not load; `reasons` lists every one of `not-markdown`, `ignored`, `outside-roots` |
| `directory`     | no candidate is a file, but one names a real directory                                                            |
| `missing`       | nothing exists; `tried` lists every candidate, in order                                                           |
| `self`          | a pure `#anchor` or `?query`, an empty link, or a path back to the linking document (`fragment` as above)         |
| `external`      | a URL with a scheme                                                                                               |

A URL's path ends at its first `?` or `#`: `./logo.png?raw=true` and `./a.md?plain=1` resolve to
`logo.png` and `a.md`, as GitHub reads them. A moved target's fix carries the query over, and the
fragment only when the new target holds it; it is offered only when the new URL resolves to the
moved file; it writes the new destination in `<…>` when a space
or a parenthesis needs it, and offers no fix when the document, read again with it applied, would
not hold a link to the new URL (a `|` in a table row splits the cell). A `?` that is part of a
file name is written `%3F`. On `document`, `self`, `not-in-corpus` and `directory`,
`fragment` is the `FragmentVerdict` of the link's `#fragment` under `options.anchorRule`:
`found`, `absent` (with the rule's `name` and up to three `nearest` anchors), `malformed`,
`out-of-range` (a line or a column) or `not-judged` (with its `reason`).

Candidates are tried in a fixed order: the repo-root target, then the
content-root one when `rootDir` is set, each as written, then with
`tryExtensions`, then `tryIndex`. The first existing file wins; a directory is
reported only when no candidate is a file. A link into a built-in ignored folder
(`node_modules`, `dist`, …) is `missing`, because the corpus never walks those.
The `not-in-corpus` reasons come from the corpus `corpus()` built; a `Corpus`
you assemble yourself (or copy with a spread) carries no record of its `roots`
and `ignore`, so its unloaded files are all reported `outside-roots`.

```typescript
import { corpus, links, resolveLink } from '@nielspeter/eess-md'
import type { Condition, MdLink } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })

const intoTheCorpus: Condition<MdLink> = {
  description: 'point at a loaded corpus document',
  evaluate: (found) =>
    found.flatMap((link) => {
      const target = resolveLink(link, c)
      if (target.kind !== 'not-in-corpus') return []
      return [
        {
          rule: 'docs/links-stay-in-the-corpus',
          element: `${link.doc.relPath} → ${link.url}`,
          file: link.doc.file,
          line: link.line,
          message: `"${link.url}" is outside the corpus: ${target.reasons.join(', ')}`,
        },
      ]
    }),
}

links(c).that().areInternal().should().satisfy(intoTheCorpus).check()
```

### Writing a condition for task items

`TaskItemRuleBuilder` ships the two predicates above and **no conditions** — so
`taskItems(c).that().areOpen().should().check()` type-checks and then fails closed
at runtime, correctly: _"selects subjects but asserts nothing about them, so it
cannot fail and certifies nothing."_ The assertion is yours to write.

`Condition`, `Predicate`, `ConditionContext` and `ArchViolation` are re-exported
from `@nielspeter/eess-md`, so a plain object literal is enough and no second
install is needed. (`defineCondition`/`definePredicate` are kernel helpers and are
**not** on eess-md's barrel — reach for the literal, not the helper.)

```typescript
import { corpus, taskItems } from '@nielspeter/eess-md'
import type { Condition, MdTaskItem } from '@nielspeter/eess-md'

const c = corpus({ roots: ['work/**'] })

const carriesAnOwner: Condition<MdTaskItem> = {
  description: 'names who owns it',
  evaluate: (items) =>
    items
      .filter((item) => !/@[a-z0-9-]+/i.test(item.text))
      .map((item) => ({
        rule: 'ledger/unowned-open-box',
        element: item.text,
        file: item.doc.file,
        line: item.line,
        message: `open box has no owner: "${item.text}"`,
      })),
}

taskItems(c).that().areOpen().should().satisfy(carriesAnOwner).check()
```

`evaluate` receives the filtered items and returns one `ArchViolation` per
failure — an empty array means every item passed.

## A record named by a link: `mentions()`

A record named as text is checked by nothing; named by a link, a reader can follow it, and
`links().should().resolve()` reports it when its path does not exist. `mentions()` finds every match of
**your** pattern in a document's text, and `beLinked()` says each one sits in a link. eess-md fixes
no pattern, no folder and no key: one project writes `bug` and four digits, another `BUG-081`, a third
`ADR-0018`, and each states its own.

```ts
import {
  areSelfMentions,
  corpus,
  mentions,
  not,
  type MdDocument,
  type MdMention,
} from '@nielspeter/eess-md'

const c = corpus({ roots: ['work/**'] })

// Your spelling: here bugs and plans with four digits. `\s+` also finds `bug` at a line's end
// with its number on the next.
const RECORD = /\b(?<kind>bug|plan)s?\s+(?<n>\d{4})\b/gi

// Your keys. A record naming itself (its own title) is not a mention of another record.
const mentionKey = (m: MdMention): string | undefined =>
  m.groups.kind === undefined || m.groups.n === undefined
    ? undefined
    : `${m.groups.kind.toLowerCase()}:${String(Number(m.groups.n))}`
const documentKey = (d: MdDocument): string | undefined => {
  const m = /^work\/(bug|plan)s\/(?:[a-z-]+\/)?(\d{4})-[^/]+\.md$/.exec(d.relPath)
  return m?.[1] === undefined || m[2] === undefined ? undefined : `${m[1]}:${String(Number(m[2]))}`
}

mentions(c, { pattern: RECORD })
  .that()
  .satisfy(not(areSelfMentions({ mention: mentionKey, document: documentKey })))
  .should()
  .beLinked()
  .check()
```

What a mention is, read with the pattern above. The forms are quoted in a fenced block, which is
not read, so this page's own mention gate passes over them:

```text
**bug** 0338        a mention, matched across emphasis
`bug 0338`          a mention in inline code: "is in inline code, not a link"
[bug 0338](…)       linked
[`bug 0338`](…)     linked: a link around inline code
bug [0338](…)       linked: the number alone in a link
[bug 0338]()        not a link: a link with no target
[bug 0338](#)       not a link: a link with no target
```

- **Text in paragraphs, headings and table cells**, matched across emphasis and across a line break
  when your pattern allows it.
- **Inline code is read**: backticks do not hide a mention. To quote an example, put it in a fenced
  block, which is not read, or waive the line with a reason,
  `<!-- eess-exclude <rule-id>: <reason> -->`, which needs the rule to carry an id
  (`.rule({ id: 'records/mention-is-a-link' })`).
- **Linked** when the match's last character sits in a link that points somewhere, a link's own
  title included. A link written in HTML counts: a mention inside an `<a href>…</a>` its paragraph
  closes is linked to that `href`, as one in a Markdown link is.
- **Not read, and never an element:** fenced and indented code, front matter, and a block that is
  only HTML comments (`<!-- … -->`, and the `<!…>` and `<?…>` forms HTML treats as comments).
- **Reported as unread** (`md/unread-mention`, which nothing can suppress): a mention in a raw HTML
  block, in an HTML `<a>` its paragraph never closes or that another link opens inside, in a
  reference-style link's text, in a link definition's title, or in an image's alt text or title. A mention in a reference-style link's
  text is not read, because its target is a definition elsewhere, which `mentions()` does not
  join to it (`links()` reads the link itself). A mention in an HTML `<a>` whose text holds another link is reported too: a browser ends
  the first `<a>` at the second, and which link the mention sits in is not `mentions()`' to guess
  ([bug 0601](../work/bugs/fixed/0601-a-mention-inside-an-html-link-is-reported-unread-though-the-link-is-read.md)). Your rule's
  predicates are asked about it as far as it is known (its document, line, text and captures): one
  that decides it out without its link, such as a path or section scope or
  `not(areSelfMentions(…))`, leaves it out; one that needs its link or whether it is in code cannot
  judge it, so it is reported. `mentions().select()` carries no findings, so a selection that
  reaches an unread mention refuses, naming it, rather than return the others without it
  ([bug 0600](../work/bugs/fixed/0600-select-drops-an-unread-mention-without-a-word.md)).

Each element carries `doc`, `line`, `text`, `groups` (your pattern's named captures), `inCode`, and
`link` when it has one. `collectMentions(root, pattern)` returns each match (`MdMentionMatch`, with
the link's `url` only) and each `UnreadMentionRef` for one parsed document, for a condition of your
own.

### Where a mention's link points: the target

A mention's `link` says where it points, so a rule can check that a link names the record it opens,
not another one:

- **`link.text`**: the link's whole text, joined as a heading's is, so it compares with a title:
  inline code keeps its backticks and an image adds nothing. It is not `links()`'s `text`, which
  drops the backticks.
- **`link.target`**: where the link resolves, as `links()` resolves it (`resolveLink`): `external`,
  `self` (a `#fragment`, or a path back to its own document, whose document is the mention's `doc`),
  `document` with its `path` and `doc`, `not-in-corpus` or `directory` with its `path`, or `missing`
  with every path tried. Pass `mentions(c, { pattern, resolve })` the options a `links().resolve()`
  rule takes, so extensionless links are not all `missing`.
- **`link.offset`**: where the mention starts in `link.text`. It is absent in three cases: the
  mention starts before the link (`plan [0070](…)`), it sits in the link's title, or the link holds
  inline HTML or a hard line break, where no place in `link.text` is known. Read an absent offset
  as "not known to start in the text", never as one of the three.

`areLinked()` selects the mentions that sit in a link, as `beLinked()` reads one. eess-md does not
decide which record a link should open: that is a join between your linked mentions and your
records, the kernel's `correspondence()`. Each linked mention is keyed by the source its link
points at and the record it names; each record by its source and number. `beComplete` reds a mention
that names no record in that source, and `preserveRelations` reds one whose link opens another
record. The worked example,
[`examples/md/a-link-names-the-record-it-mentions.test.ts`](https://github.com/nielspeter/eess/blob/main/examples/md/a-link-names-the-record-it-mentions.test.ts),
is the whole rule: two sources (a corpus's bugs and an upstream project's closed list), a project's
own GitHub URL read as a path, and every row it judges.

```ts
correspondence({
  left: linkedMentions,
  right: records,
  keyBy: { left: keyOf, right: (r) => r.key },
})
  .should()
  .beComplete({ direction: 'left-to-right' })
  .andShould()
  .preserveRelations({
    left: (m) => [pointsAt(m)],
    right: (r) => [r.at],
    direction: 'left-to-right',
  })
  .expectNonEmpty()
  .check()
```

Three things a join needs that are easy to miss:

- **The relation never returns `[]`.** `preserveRelations` skips an element with no relation, so a
  mention whose link resolved to nothing would pass. Return the path or the URL for every kind: a
  `missing` target's first path tried, a `self` target's own document.
- **`.expectNonEmpty()`** reds a join over no linked mention. Without it, a pattern that matches
  nothing, or a filter that drops every mention, passes. A corpus that has not linked any mention yet
  reds too, as "examined zero units": the cause is that nothing is linked, not that the pattern is
  broken.
- **Pair it with `beLinked()`.** The join's selection refuses when it reaches a mention no rule can
  read, naming it ([bug 0600](../work/bugs/fixed/0600-select-drops-an-unread-mention-without-a-word.md)); `beLinked()` reports that mention as a finding (`md/unread-mention`), as it does a
  mention outside any link.

**A title link is not judged.** A board row quotes another record because the record it links to
says so in its title:

```md
[0448 — a Bun load guard, and bug 0439's fix](./0448-a-bun-load-guard.md)
```

`areInTitleLinks({ linkPrefix, titlePrefix })` holds for such a mention, and
`.that().satisfy(not(areInTitleLinks(…)))` takes it out of the join. It holds only when all four are true:

1. the link resolves to a corpus document, never to its own;
2. the link's text says more than the mention: a letter or digit outside it, so a link whose text is the mention and a full stop
   is a mention that is the whole text;
3. the link's text less `linkPrefix` equals the target's title less `titlePrefix`, whitespace
   collapsed and ASCII letter case ignored (the title is the document's first heading, at depth 1, as
   `haveTitle()` reads it);
4. the mention starts in the link's text (`link.offset`), and not in the stripped prefix.

The prefixes are yours, such as `/^\d{4} — /` for a board row and `/^(Bug|Plan) \d{4}: /` for a
title; each strips once, at the start. It is equality, not containment: a link text that only had to
occur in the title could be the mention and the title's next word, linked to any record whose title
starts with that mention. Equality also puts the mention's own text at its place in the title.

### Fixing a plain mention: `beLinked({ fix })`

`beLinked({ fix })` gives a plain mention a fix when exactly one record, in every source your corpus
names, holds its key. `eess-ts check rules.ts --fix` lists the fixes without writing anything, and
`--fix --apply` writes them. The records, the keys and where a record lives are yours:

```ts
mentions(c, { pattern: RECORD })
  .that()
  .satisfy(not(areSelfMentions({ mention: mentionKey, document: documentKey })))
  .should()
  .beLinked({
    fix: {
      records, // a Selection of every record a mention could name, from every source
      key: { mention: mentionKey, record: (r) => r.key }, // keep the digits as written
      target: (r) => r.target, // a repository path, written relative to the mention, or a URL
      foreign: /\bupstream\b/i, // how this corpus names another project
    },
  })
  .check()
```

The worked example,
[`examples/md/a-plain-mention-is-fixed.test.ts`](https://github.com/nielspeter/eess/blob/main/examples/md/a-plain-mention-is-fixed.test.ts),
shows every row below.

**What is not fixed, and says why.** A finding with no fix ends `— not fixed: <why>`:

- no record holds the key, or two or more do (each target is named), or `key.mention` returns
  `undefined`;
- the mention is in inline code, follows `!`, `]` or an odd run of backslashes, touches `*`, `_` or
  `~` (a link beside them would change their emphasis), holds a bracket, or
  its text in the source is not the mention as written: an entity, emphasis or a line break inside
  it, or a literal `&` that looks like an entity (`&amp;` included) earlier in the same stretch of
  text, up to the nearest emphasis, code or link, where the fix does not guess where the text sits;
  or its text starts or ends with `*`, `_`, `~` or `\`;
- **writing it would change the document around it.** Each fix is checked by parsing, and kept
  only when the document reads the same with exactly its new link added: the same blocks, visible
  text, emphasis and links. A `)` closing a `(` that a link definition left open, or a `[` ending
  an e-mail address, would otherwise change what a reader sees. Each fix is checked alone, since
  `.excluding()` or a reader may apply it without the others, over the top-level block it sits in
  and one on each side (a table row as a table of that one row); the fixes kept are then checked
  together over the whole document, and when that fails each is added in turn, at one more parse
  of the document per fix. The cost grows with the number of fixes, not with the corpus: over
  eess's 580 documents, 4,427 fixes took 12 s against 0.45 s for `beLinked()` alone (measured on the
  TypeScript engine before 1.0), and a corpus with no plain mention left pays nothing;
- its target cannot be written: a `|` when the mention sits in a table cell, a `<`, `>`, `\` or
  line break, a `#` or `?` in a path, or a path that is absolute or climbs out of the repository. A
  space or a parenthesis is kept by writing the destination in `<…>`;
- **`foreign` matches in the text around it**: its own paragraph; in a table, its own row and the
  header row; in a list, its own item and the paragraphs of every item it is nested under; a whole
  blockquote; the paragraph directly before a top-level list or table; and the heading of every
  section that contains it, the title included. A project's name is often only in a heading or a
  list's lead-in. A match too wide costs one link by hand; one too narrow writes a wrong link. Not
  read: an image's alt text, a link's URL, and a heading inside a list item, which starts no
  section.

`foreign` is required: a missing or non-`RegExp` one, or one that matches the empty string, is an
`ArchConfigError`. A corpus that names no other project passes `/(?!)/`, which matches nothing.

Two configuration findings (`md/mention-fix-config`), which `.warn()` and `.excluding()` cannot
hide, each meaning that nothing is fixed: `records` holds no record; or no selected mention's key
meets a record's key, linked mentions included, which is how a key that is spelled differently on
the two sides shows. A record listed twice under one target is one record. `records`, `key`,
`target` and `foreign` are checked when `beLinked()` is called, since a rule file is not
type-checked: a missing or wrong one is an `ArchConfigError`.

**Read the dry run before `--apply`.** Group it by where the fixes point, largest first; many
mentions sent to one wrong record is the error a reader can catch. Each fix reads
`<file>:<line> link "<mention>" → <target>`, the target last, as the link it writes: relative to
the mentioning document, so one record cited from two folders is written two ways. Group by the
target's file name instead, its anchor and query dropped:

```sh
eess-ts check rules.ts --fix | grep 'would fix' \
  | sed 's/.* → //; s/[<>]//g; s/[#?].*//; s#/$##; s#.*/##' | sort | uniq -c | sort -rn
```

Each group is one record only where your records' file names are unique, as numbered ones usually
are; two records sharing a file name share a group. A grouping by record, from the fix itself, is
[proposal 020](../work/proposals/020-a-fix-dry-run-a-reader-can-review.md).

### What this cannot see

- **A mention your pattern misses**: `bug number 338`, a bare `0338`, the second number when one
  word names two (only the first is matched), or a different letter case if your pattern lacks `i`. A year can look like
  a number your pattern accepts.
- **A mention hidden by an invisible character.** A zero-width space, zero-width joiner or soft
  hyphen anywhere inside the mention, written as the character or as an entity (`&#8203;`), reads
  as the mention and is not matched
  ([bug 0543](../work/bugs/0543-an-invisible-character-hides-a-mention.md)).
- **The target, from `beLinked()` alone.** `beLinked()` decides that a link points somewhere, not
  where: a link to the wrong record, a named `#anchor`, `about:blank` or any external URL is linked.
  The join above judges the target; `links().should().resolve()` beside it reports a repository path
  that does not exist, and a fragment that names no anchor in a loaded document, but not external URLs.
- **A title link to the wrong record whose text is that record's title.** It is exempt by
  construction: its text names what it opens. So is a board row whose number is not its target's,
  when two records share one title: `areInTitleLinks` compares the text less your prefix, and
  never reads the number the prefix stripped. A second mention in the link counts as text beyond the
  first, so a title naming two records exempts both.
- **A record's mention of its own number in a reference-style link.** The join cannot read a
  reference-style link, and `not(areSelfMentions(…))` takes the mention out of `beLinked()` without
  reading its link, so neither reports it, wherever the link points.
- **What the fix cannot read.** A fix is right relative to the records you declare, and nothing
  more:
  - a project's name further away than the text it reads (two paragraphs up, in another section,
    in a sentence that only implies it) is not read;
  - a record from a project you did not declare is fixed to yours when yours holds its number;
  - a number from another numbering (a branch's, an older one, a record copied in from elsewhere)
    is fixed to the record that holds that number now, even when the text says the numbers
    predate a renumbering;
  - a mention written before the record it would name existed (it named something else then) is
    fixed like any other: eess-md cannot read history.

  A link the fix wrote is green under the target check above by construction when the two read the
  same records with the same keys; give them one list of records.
  A file that starts with a byte-order mark gets no fix at all: its offsets do not line up, so
  every mention is refused. eess's own corpus measured no wrong fix in 150 sampled, and seven in one record
  copied in verbatim; that measures this corpus, not yours. The dry run is the guard.

- **What a waiver hid**, unless you run the rule through eess-ts's runner, which names every
  suppression on a green run; a rule run from your own script is not told
  ([bug 0537](../work/bugs/0537-eess-md-alone-has-no-run-level-services.md)).

### Reading inline code with its backticks: `keepBackticks`

By default a mention's text drops inline code's backticks, so a pattern cannot tell a name written
as code from the same word in prose. `mentions(c, { pattern, keepBackticks: true })` runs your
pattern over the text with the backticks kept, as a link's `text` already keeps them, and gives each
mention `codeGroups`: the names of your pattern's groups whose whole capture lies inside one
inline-code span, between its backticks.

```ts
import { corpus, mentions } from '@nielspeter/eess-md'

// A name, then its pointer, each in its own code span.
const NAMED =
  /`(?<name>[A-Za-z_$][\w$.]*)`[^`\n]{0,12}`(?<path>[\w./@-]+\.[A-Za-z]+):(?<line>\d+)`/g

const named = mentions(corpus({ roots: ['docs/**'] }), { pattern: NAMED, keepBackticks: true })
```

A group missing from `codeGroups` is not code where it was matched. The pattern still matches: a
backtick escaped in the prose (`` \` ``), or a backslash that ends a code span early, can make a
pattern written with backticks match a word that is not in a code span, and only `codeGroups` tells
you. Check it before you trust a group as code. A group that spans two code spans, or code and prose,
is left out too, and so is a group that did not capture, or one whose capture includes its own
backticks. A match that runs across a code span's edge has no `span` for a fix; a backtick that is
prose does not cost a match its span. Text this reading cannot see (a reference-style link's text,
an HTML link it cannot follow) is searched with the backticks kept too, so a mention there is still
reported as unread. Without the opt-in `codeGroups` is absent, and every existing rule reads as
before. `collectMentions(root, pattern, { keepBackticks: true })` reads the same way.

### A named code reference's name is in the cited file: `appearInTheCitedFile()`

<!-- eess-exclude-start corpus/pointers-resolve: illustrative, not a live claim (the file it names went with the TypeScript engine at the native cutover) -->

A sentence that names code and points at a file, `` `pathSuffixIndex` (`packages/core/src/path-suffix.ts:48`) ``, keeps
passing `pointers().resolve()` after the function is renamed: the file and the line still exist.
`appearInTheCitedFile()` reds such a reference when the cited file no longer holds the name at all.
It needs no code facts, so it serves any language whose names are ASCII identifiers.

<!-- eess-exclude-end -->

```ts
import { areLive, corpus, inDocuments, mentions } from '@nielspeter/eess-md'

// A name, then its pointer, each in its own code span.
const NAMED =
  /`(?<name>[A-Za-z_$][\w$.]*)(?:\([^`)]*\))?`(?<gap>[^`\n]{0,12})`(?<path>[\w./@-]+\.[A-Za-z]+):(?<line>\d+)(?:-(?<end>\d+))?`/g

mentions(corpus({ roots: ['docs/**'] }), { pattern: NAMED, keepBackticks: true })
  .that()
  .satisfy(inDocuments(areLive()))
  .should()
  .appearInTheCitedFile()
  .rule({ id: 'docs/code-names-appear' })
  .warn()
```

**The contract.** The mentions are read with `keepBackticks: true`, and the pattern has a `name`
and a `path` group; a rule built otherwise is refused, naming what is missing. The name and the path
must each sit inside a code span: a quoted example inside one double-backtick span is judged too. A
link into code (`[x](src/a.ts)`) is not read.

**What it claims.** The cited file holds the name as a whole token, in code or in text. Not that a
cited line holds it, and not that the name is code there: a name left only in a comment holds. The
line is `pointers().resolve()`'s to check. Its limits:

- A dotted name `a.b.c` is judged by its last segment, `c`. So a file name the pattern captures as a
  name (`` `config.ts` ``, which the pattern above does capture) is judged as `ts`, which holds in
  most files.
- A token is a run of ASCII letters, digits, `_` and `$`: `foo` holds in a file that has `fooébar` or
  `foo-bar`, and a keyword (`function`) holds almost anywhere.
- A reference that cites the document it sits in cannot be judged, since its own text holds the
  name; it is reported as such.

**What it reports.**

- **A name the file does not hold**, with four remedies: write the new name; cite the file it moved
  to; reword when the name belongs to another pointer in the sentence; or waive a reference that
  cites old code on purpose. Over eess's own records the reds were mostly the last three kinds: of
  27 judged, 7 were renames (2 of 9 in live documents), 9 cited old code, 6 paired a name with
  another name's pointer, and 5 were sentences saying the name was gone. That is why the snippet
  runs it at `.warn()` over live documents.
- **A path the corpus does not hold.** A `pointers().resolve()` rule over the same corpus, if you
  run one, reports the same pointer under its own id, and its waivers do not cover this rule.
- **What it cannot judge**: a group that did not capture, a name or path outside a code span (a
  prose word dressed in escaped backticks), a name that is not an identifier of two or more
  characters, a path that matches several files, and a reference to its own document. Each fails
  even under `.warn()`, and no exclusion drops it: a rule that judged nothing must not read as clean.
  Over eess's own live documents the snippet above fails `.warn()` on three such findings: two
  one-letter names and one name a backslash pushed out of its code span.

## The shape of a document, built from blocks

A rule about what a kind of document must hold is written with the blocks above, in your own words.
eess-md defines no plan, bug or page shape for you. For example, every page under `guides/` has a
`Prerequisites` section:

```ts
import { corpus, docs } from '@nielspeter/eess-md'

const pages = corpus({ cwd: 'site', roots: ['**/*.md'] })

docs(pages)
  .that()
  .resideInFolder('guides/**')
  .should()
  .haveSection('Prerequisites')
  .because('a guide states what it assumes')
  .check()
```

Worked examples, each using only eess-md's public exports and each with a passing fixture and a
failing one, are in [`examples/md/`](https://github.com/nielspeter/eess/tree/main/examples/md).

### Inside each section: `sections()`

A requirement that holds per section, not per document, is a rule over `sections(c)`. Each heading not inside a list
item, blockquote or footnote, at any depth, is an element (`MdSectionElement`): its `name`, `depth` and `line`, the headings
that enclose it (`sectionPath`), and `endLine`, the line before the next heading at its depth or
shallower (else the document's last line). A section holds its heading line and every line to
`endLine`, its subsections included; a depth skip nests (`#### B` under `## A` is in `A`).

```ts
import { corpus, docs, inDocuments, resideInFolder, sections } from '@nielspeter/eess-md'

const c = corpus({ cwd: process.cwd(), roots: ['**/*.md'] })

// Every phase of a plan has a `Files changed` subsection.
sections(c)
  .that()
  .areNamed(/^Phase \d+/)
  .and()
  .satisfy(inDocuments(resideInFolder('plans/**')))
  .should()
  .haveSubsection('Files changed')
  .check()

// A plan with no phase at all is not a finding of a section rule: it is a second rule.
docs(c)
  .that()
  .resideInFolder('plans/**')
  .should()
  .haveSection(/^Phase \d+/)
  .check()
```

| method                             | phase    | meaning                                                                           |
| ---------------------------------- | -------- | --------------------------------------------------------------------------------- |
| `areNamed(name)`                   | selector | the heading text matches: a string exactly, or a `RegExp`, as `haveSection`       |
| `areAtDepth(depth)`                | selector | the heading level is `depth` (1 to 6)                                             |
| `areInSection(name)`               | selector | some enclosing heading matches, at any depth: what `links().areInSection()` reads |
| `haveSubsection(name, { depth? })` | both     | after `.that()`, sections holding one; after `.should()`, every section holds one |
| `haveTable({ columns })`           | assert   | every selected section holds a table with the columns                             |
| `haveContent()`                    | both     | the section holds a block after its heading (not a heading, a rule or a comment)  |
| `haveCodeBlock({ lang? })`         | both     | it holds a code block, tagged `lang` in any letter case when given                |
| `haveListItem()`                   | both     | it holds a list item, at any depth                                                |
| `haveLink()`                       | both     | it holds a link: inline, reference-style or an HTML `href`                        |
| `haveCodePointer()`                | both     | it holds a code pointer (that it is live is a `pointers()` rule)                  |
| `notExist()`                       | assert   | each selected section reported at its heading                                     |

Each `both` method's selector is also a predicate on the root, for `inSections()` and `satisfy()`:
`haveSubsection` is `sectionsWithSubsection`, `haveContent` is `sectionsWithContent`,
`haveCodeBlock` is `sectionsWithCodeBlock`, `haveListItem` is `sectionsWithListItem`, `haveLink` is
`sectionsWithLink` and `haveCodePointer` is `sectionsWithCodePointer`.

`docs().haveTable({ section, columns })` passes when any table under a heading of the name has the
columns; `sections().haveTable({ columns })` asserts it of every selected section, and refuses a
`section` option. `haveSection(name, { depth })` (the condition, `docs().haveSection()` and
`predicateHaveSection`) counts only a heading at that level. A depth that is not 1 to 6 is refused.

A heading answers to a name as written and as a reader sees it: `` ## `Context` ``,
`## <a id="ctx"></a>Context` and `## Context <!-- note -->` are each the section `Context` (inline
code read by its value; raw HTML, images, breaks and footnote references left out, as link
fragments read a heading). That holds wherever a section is named: `haveSection`, `areNamed`,
`areInSection`, `haveSubsection`, `inSections`, a table's or a field's `section`. A section's `name`
and `sectionPath` are the heading as written.

What a section holds is read from its heading through its last line, subsections included, so a
block in the next section never counts, and a link or pointer in the heading's own text is the
section's, as `inSections` places it. A document's title is `docs().haveTitle(name?)`: its first
heading not inside a list item, blockquote or footnote, which must be at depth 1, and match `name`
when given (a string exactly, or a `RegExp`); a document with no heading, or whose first heading is at
depth 2, is a finding saying which, and a depth-1 heading written inside a container is named. A
front-matter `title:` is not read: a site whose pages keep their title there has no title to this
condition. A live code pointer under a named section is three rules reading one `const`:

```ts
import { corpus, docs, inSections, pointers, sections, sectionsNamed } from '@nielspeter/eess-md'

const c = corpus({ cwd: process.cwd(), roots: ['adr/**/*.md'] })
const ENFORCEMENT = 'Enforcement'

// The document holds the section: the two rules below see nothing of a document that lacks it.
docs(c).should().haveSection(ENFORCEMENT).check()
// The section holds a pointer: a pointer rule alone is green on a section that has none.
sections(c).that().areNamed(ENFORCEMENT).should().haveCodePointer().check()
// Each pointer in it is live.
pointers(c)
  .that()
  .satisfy(inSections(sectionsNamed(ENFORCEMENT)))
  .should()
  .resolve()
  .check()
```

The second rule says **every** section of the name holds a pointer. When a document may hold several
and one may only link elsewhere, say **at least one** with `haveSection`'s `satisfying` option, which
takes any section predicate, such as the root's `sectionsWithCodePointer()`:

```ts
import { corpus, docs, sectionsWithCodePointer } from '@nielspeter/eess-md'

const c = corpus({ cwd: process.cwd(), roots: ['records/**/*.md'] })
const RELATIONS = 'Relations'
const CITES_CODE = { satisfying: sectionsWithCodePointer() }

// Conditional: a record that has the section has one that cites code. Its selection is its guard: a
// misspelt const selects nothing, and the rule reds with the zero-examined finding.
docs(c).that().haveSection(RELATIONS).should().haveSection(RELATIONS, CITES_CODE).check()
// Strict: every record has one, so a record with none is "missing section".
docs(c).should().haveSection(RELATIONS, CITES_CODE).check()
```

A record whose sections of the name all fail the predicate gets one finding, at the first of them,
naming each: `no section "Relations" satisfies "hold a code pointer" (the sections at lines 3, 7)`.
Fixing any one of them clears it; renaming the heading only takes the record out of the conditional
rule. A pointer under another heading does not count. Present is not live: pair the rule with the
`pointers(c)…resolve()` rule above. A section the predicate cannot judge (for `sectionsWithLink()`, one whose only
links are HTML links eess-md cannot read) leaves the record undecided: the cause is reported at its
own line, unsuppressably, and only where no other section of the name decides the record. The
predicate form, `predicateHaveSection(name, { satisfying })`, goes inside `satisfy()`, `not()` and
`inDocuments()`; an absence rule built on it, `satisfy(not(…)).should().notExist()`, is green over
nothing, so it needs a guard rule, and its `examined` counts only the offenders. Prefer the condition.

**What is not a section.** A heading inside a list item, a blockquote or a footnote definition does
not start one: it cannot govern anything after its container closes. Neither does an `<h2>` in an HTML
block, nor a `#` line in a fence. A rule does not read past such a heading silently: a condition's
finding names it (`section "Phase 1" has no subsection "Files changed"; the heading "Files changed" at
line 15 is inside a list item, which does not start a section`), and so does the section-name scan.

**The section-name scan.** Every section name a rule reads (`areNamed`, `areInSection`,
`haveSubsection`, `haveSection` with a `depth`, and the section predicate `haveSection`'s
`satisfying` option takes) is scanned whatever the rule examined: a heading
that misses a string name only by case or spacing, a heading of the name inside a container, and, for a
name read at a depth, a document that has it only at other depths, each in the documents the rule can
see: those its `inDocuments` scopes admit (for `docs()`, those its own predicates select). A heading in
a document the rule's scope excludes is never its to correct. A `notExist()` rule over a section hidden in a
blockquote is therefore red, not green. What the scan does not see: a predicate you build by hand; a name with no near miss
(`'Acceptence'`) on an absence rule; a name given as a `RegExp`, which states its own tolerance and
turns the near-miss note off (so each user picks their own case); the `haveSection(name)` condition without a `depth`, which records nothing (it names a near miss in its own
finding instead), so a released rule gains no finding of the scan's; a `## Status` inside a fence or an
`<h2>` in an HTML block, which is not a heading to the parser and gets no note. `haveContent()` counts
any block that is not a heading, a thematic break or a block of only HTML comments (a doctype counts
as one; text between two comments does not), so a link-reference definition or
a lone `<br>` is content. A section name's `RegExp` may carry `g`
or `y`; it is read without them.

**Do not join sections to other elements by hand.** A predicate testing `s.doc` and a line range, fed
from `sections().select()`, is green under `notExist()` when the section name is misspelt, and the scan
never sees it. Limit a rule over boxes or links to matching sections with `inSections`.

### Inside matching sections: `inSections`

`inSections(p)` lifts a section predicate onto any element on a line of its document (a box, a link,
a pointer, a row, a term, a field), through `satisfy()`, the way `inDocuments` lifts a document
predicate. An element is under every section that contains its line, so a box under `### Detail`
inside `## Acceptance criteria` is under both. The section predicates for it are on the root:
`sectionsNamed(name)`, `sectionsAtDepth(depth)`, `sectionsInSection(name)` and
`sectionsWithSubsection(name, { depth? })`, the `sections()` methods of the same meaning. So are
the predicates behind the methods for what a section holds: `sectionsWithContent()`,
`sectionsWithCodeBlock({ lang? })`, `sectionsWithListItem()`, `sectionsWithLink()` and
`sectionsWithCodePointer()`, which compose with `and()`, `or()` and `not()`, as in
`inSections(and(sectionsAtDepth(2), sectionsWithCodePointer()))`: the elements in a level-2 section
that cites code.

**Narrow a holding predicate by depth.** A section's lines include its subsections', so a document's
title section holds whatever any section in it holds. Without `sectionsAtDepth()`, the negative
form `taskItems(c).that().satisfy(not(inSections(sectionsWithCodePointer()))).should().notExist()`
("every box sits in a section that cites code") passes every box of a document that cites code once,
anywhere.
`predicateHaveTextMatching(re)` selects the elements whose `text` matches your pattern; on `taskItems()`,
`haveTextMatching(re)` is the method, and it is
also a condition, every selected box's text must match. A box's text is all of its own content, its
second paragraph and plain sub-bullets included, its nested boxes excepted. eess-md fixes no words:
you pass your own.

```ts
import {
  corpus,
  docs,
  predicateHaveTextMatching,
  inDocuments,
  inSections,
  not,
  predicateHaveField,
  sectionsNamed,
  taskItems,
} from '@nielspeter/eess-md'

const c = corpus({ cwd: process.cwd(), roots: ['plans/**/*.md'] })

// Each name and pattern is bound once, and the rule and its guard both read it.
const CLOSED = predicateHaveField({ label: 'Status', forms: ['bold'], oneOf: /^(done|closed)$/i })
const ACCEPTANCE = /^Acceptance criteria$/i
const VALIDATION_OWED = /\bvalidation-owed\b/

// In a closed record, an open box under the acceptance criteria may carry only validation-owed.
taskItems(c)
  .that()
  .areOpen()
  .and()
  .satisfy(inDocuments(CLOSED))
  .and()
  .satisfy(inSections(sectionsNamed(ACCEPTANCE)))
  .and()
  .satisfy(not(predicateHaveTextMatching(VALIDATION_OWED)))
  .should()
  .notExist()
  .check()

// The guard: some closed record has the section. The condition repeats the selection on purpose.
docs(c).that().satisfy(CLOSED).haveSection(ACCEPTANCE).should().haveSection(ACCEPTANCE).check()
```

A finding names the section it was attributed to, the innermost selected one, in its message:
`plans/1.md:12 should not exist (under "Acceptance criteria", line 5)`. Not in its element, so
`.excluding()` and a baseline keep their keys when a rule gains a section scope.

**The guard reads the same `const`.** On a positive rule a section scope that selects nothing is
named (`inSections(are named "…") selected none of the corpus's N sections in M documents`), and a
live one that holds none of the selected elements gives its three counts. On `notExist()` an empty
scope is green, as an absence rule over nothing is ([ADR-010](../adr/010-a-pass-is-constructed-from-evidence.md) §3). Two things stand in front of that: the
section-name scan reports a heading that misses a string name by case or spacing, and the guard reds
when no document has the section. A guard works only when it reads the rule's own `const`: a typo in
the `const` reaches both, and the guard reds; a literal copied into each can be misspelt in one.

**What stays silent, plainly.** Under `notExist()`, a section name with no near miss by case or spacing
(`'Acceptence'`) and no guard beside it is green; so is a pattern that selects (`haveTextMatching` in
front of `notExist()`) when it is misspelt, or the notation drifts from it, since no scan exists for
text. A pattern used to exclude (`not(predicateHaveTextMatching(…))`) fails closed. A guard on a selecting
pattern is a rule of the same tautology shape over the same elements. A section predicate wrapped in
`not()`, `and()` or `or()` inside `inSections` is not seen by the section-name scan.

**One document drifting is a second guard's.** The existence guard reds when no document has the
section; it stays green when one record writes `## Acceptence criteria` and another the right
spelling, and the drifted record's boxes are never judged. Where every selected document carries the
section, add the per-document guard, reading the same `const`:
`docs(c).that().satisfy(CLOSED).should().haveSection(ACCEPTANCE)`. Where the convention does not hold
(some documents legitimately lack the section), nothing catches a drifted heading in one of them
unless it misses the name only by case or spacing.

## Scoping a rule to documents: `inDocuments`

Every element that belongs to a document (a box, a link, a pointer, a row, a term, a code block)
carries it, and `inDocuments(p)` lifts a document predicate onto them, through `satisfy()`. `areLive()`
and `areFrozen()` read the `frozen` globs you pass `corpus()`, or, when you pass none, its default
(`**/completed/**`, `**/archived/**`), so a page under `completed/` is not live
unless you pass `frozen` yourself; `predicateHaveSection(name)` is the
predicate form of `haveSection` (the bare name is the condition). A rule over boxes in the live pages that have a `Verification` section, and its
guard:

```ts
import {
  areLive,
  corpus,
  docs,
  predicateHaveSection,
  inDocuments,
  taskItems,
} from '@nielspeter/eess-md'

const SECTION = 'Verification'
// your archive folder; while it holds no page, also pass expectEmptyFrozen: ['archive/**']
const c = corpus({ cwd: process.cwd(), roots: ['**/*.md'], frozen: ['archive/**'] })

// The ratchet: no open box in a live document that has the section.
taskItems(c)
  .that()
  .areOpen()
  .satisfy(inDocuments(areLive()))
  .satisfy(inDocuments(predicateHaveSection(SECTION)))
  .should()
  .notExist()
  .check()

// The guard: its scope is not empty. notExist() does not check a section name; this does.
// The condition repeats the selection on purpose: the rule fails only when nothing is selected.
docs(c)
  .that()
  .satisfy(areLive())
  .haveSection(SECTION)
  .should()
  .haveSection(SECTION)
  .rule({ id: 'in-documents/verification-guard' })
  .check()
```

**A `notExist()` rule does not check that its scope matches anything.** If the heading is renamed in
the documents, or the name misspelt, the ratchet's scope matches no document and the rule stays
green: an absence rule over nothing is satisfied ([ADR-010](../adr/010-a-pass-is-constructed-from-evidence.md) §3, [ADR-018](../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) C3). The guard is what catches
it. Its condition repeats its selection, so it fails only when nothing is selected; the apparent
simplification `.that().satisfy(areLive()).should().haveSection(SECTION)` is a different, stronger
claim (every live document has the section). `.expectNonEmpty()` on the ratchet does not do this
job: in eess-md a `notExist()` rule that declares it can never be green, since it reds on every
element it examines and on examining none. (eess-ts reports that combination as a finding of its
own.) A scope built from `resideInFolder` or `resideInFile` is different: a broken glob
(`inDocuments(resideInFolder('/work/**'))`) is reported on an absence rule exactly as the bare
predicate is on `docs()`. `areFrozen()` and `areLive()` carry no glob; `corpus()` judges the
`frozen` globs it is given instead, and refuses one that can never match (`frozen: ['/archive/**']`)
or that marks none of the documents it loaded ([bug 0499](../work/bugs/fixed/0499-corpus-does-not-check-its-frozen-globs.md)), unless it is named in `expectEmptyFrozen`.
Writing the default list out makes it yours, and it is judged; the omitted default is not.

**On a positive rule a scope that matched nothing is named.** `links(c).that().satisfy(inDocuments(
predicateHaveSection('Verificaton'))).should().resolve()` reds with `inDocuments(have section
"Verificaton") matched none of the corpus's N documents`, and a live scope whose documents hold none
of the elements the rest of the rule selects says `the scopes matched K of N documents, and they hold
none of the M links the rest of this rule selects`. Declare `.expectEmpty()` if that is expected; the
declaration lapses the first time the rule examines an element.

**Compose inside the scope.** `inDocuments(or(p, q))` and `inDocuments(not(p))` keep the scope one
of the rule's own predicates, so a dead one is named; `or(inDocuments(p), inDocuments(q))` still
reds, with the generic zero-examined finding. A scoped side of `correspondence()` built with
`.select()` holds only the scoped documents' elements; when the scope matches nothing, the
correspondence's own empty-side finding speaks, with no scope named.

A document the predicate cannot judge (`predicateHaveField` over a Status given twice) leaves its elements
undecided: each cause is reported once, and the elements are neither kept nor dropped. The one
asymmetry: `pointers(c).that().areFrozen()` is a method; everywhere else it is
`.satisfy(inDocuments(areFrozen()))`.

## Binding a table to code

A markdown table is a spec — a package list, an ADR index. `rows()` turns its body rows into first-class elements, and `.select()` (inherited from the kernel on every eess builder) makes any selection one side of a [`correspondence()`](/crossvalidate). Bind the table to what it describes, and drift either way fails the build:

```typescript
import { corpus, rows, correspondence } from '@nielspeter/eess-md'

const c = corpus({ roots: ['README.md'] })

const packageRows = rows(c, {
  section: /^Packages$/,
  columns: { pkg: /^Package$/, status: /^Status$/ },
}).select({
  label: 'README package row',
  identify: (r) => ({ name: r.get('pkg'), file: r.doc.relPath, line: r.line }),
})

// workspacePackages is a plain Selection you build from the filesystem —
// keyBy omitted: it defaults to each side's own identify().name
const workspacePackages = {
  elements: [] as { name: string }[],
  label: 'workspace package',
  identify: (p: { name: string }) => ({ name: p.name }),
}

correspondence({ left: packageRows, right: workspacePackages })
  .should()
  .beComplete({ direction: 'both' })
  .check()
```

Each row carries `get(role)` (located cell text), its real source `line`, and its `doc`/`table`. Rows come from every table matching the section and columns.

`rows(corpus, opts)` returns a `RowsRuleBuilder` — like every entry point, a
`RuleBuilder` you can also `.that().satisfy(…)`/`.should().satisfy(…)`
directly, not just `.select()` into a correspondence. `opts` is
`RowMatchOptions`: `section` (optional heading scope) plus `columns`, a
`ColumnSpec` — `Readonly<Record<string, RegExp>>` mapping a role name to the
header pattern that locates its column. Each element is an `MdRow` — `cells`
(the row, trimmed), `get(role)`, `rowIndex`, `line`, and the `doc`/`table` back
references named above.

Row extraction itself — shared by `rows()` and `haveTableRowsSatisfying`
(below) — is the exported `matchTableRows(doc, opts, mode?)` function. `mode`
is a `RowMatchMode`: `'all'` (the default, and what `rows()` uses — every
matching table across the document contributes rows, so a correspondence
source never silently drops a second matching table) or `'first'` (what
`haveTableRowsSatisfying` uses, preserving its older single-table behavior: the first matching
table, a top-level one where one matches, a table in a list item or a blockquote only where none does).

`docs().should().haveTable(opts)`, and the standalone `haveTable(opts)`
condition for composing a custom preset, both take `HaveTableOptions`: an
optional `section` to scope to a heading, and `columns` — one regex per
required header, ANDed (the table must have all of them, in any order).
`haveSection`/`haveTable` are the two building blocks `adrEnforcement`'s own
"has an Enforcement table" check is made from — reach for them directly when
your ADRs don't fit the tier model (see "ADR enforcement tables" below).

`haveTableRowsSatisfying(opts)` is the per-row sibling: it takes
`HaveTableRowsOptions` (`section`, the same `columns: ColumnSpec` `rows()`
takes, and `row` — a callback returning violation messages for a row, `[]`
meaning the row is fine) and runs `row` once per body row of the _first_
matching table. The callback's argument is an `MdRow`, the element type of
`rows()`. This is the primitive `adrEnforcement`'s own tier
and citation checks are written against.

## Code blocks that parse

`parseCodeBlocks` checks every fenced block of one language with a parser **you** name, and
`codeBlocks()` turns the result into an ordinary rule. eess-md owns the loop and the evidence. It
never loads a parser itself, so it carries no dependency on any language's grammar.

This parser is real and needs nothing installed: it checks every ` ```json ` block with
`JSON.parse`.

```ts
import {
  corpus,
  parseCodeBlocks,
  codeBlocks,
  type CodeBlockParser,
  type CodeBlockVerdict,
} from '@nielspeter/eess-md'

const json: CodeBlockParser = {
  name: 'JSON.parse',
  version: process.version, // a built-in parser is versioned by its runtime
  // Blocks the parser must reject. If it ever accepts one, nothing it says can be trusted.
  canaries: [{ text: '{ "unclosed": ', expect: 'invalid' }],
  parse: (texts) =>
    texts.map((text): CodeBlockVerdict => {
      try {
        JSON.parse(text)
        return { outcome: 'valid' }
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error)
        return { outcome: 'invalid', message, line: null, remedy: 'Fix the JSON in this block.' }
      }
    }),
}

const parsed = await parseCodeBlocks(corpus({ roots: ['docs/**'] }), {
  language: 'json',
  parser: json,
})
codeBlocks(parsed).should().parse().check()
console.error(parsed.summary()) // "N json blocks parsed with JSON.parse v24…"
```

**Facts first, then a synchronous rule.** `parseCodeBlocks` is the only async call. It parses the
whole batch once and returns a frozen fact object, and `codeBlocks()` reads it synchronously. Its
elements are the parsed blocks, so `.that().resideInFile()` or `.resideInFolder()` can only narrow
what was parsed. No rule surface becomes async; an async `check()` would need an ADR.
`codeBlocks()` refuses an object this copy of eess-md's `parseCodeBlocks` did not build.

**The port.** A parser is `{ name, version, canaries, parse(texts, { signal, budgetMs }) }`.

- **What `parse` is handed.** `texts` holds the canaries first, in declared order, then the blocks
  in document order. It returns one verdict per text, in that order, synchronously or as a promise:
  - `{ outcome: 'valid' }`;
  - `{ outcome: 'invalid', message, line, remedy }`, where `line` counts from the block's first
    body line, or is `null`;
  - `{ outcome: 'unrecognised', message, remedy }`, for a block the parser cannot classify. It is
    never worded as the author's syntax error.
- **A verdict is checked, not trusted.** Annotating your parser's results as `CodeBlockVerdict`, as
  the example does, is the only check at compile time, since `parse` may return any values. Each is
  read once. Anything that is not one of the three
  shapes, or has an empty message or remedy, is reported as the instrument, never read as `valid`.
- **A parser names itself, and declares canaries:** blocks it must reject, each with the outcome it
  must give, `invalid` or `unrecognised`.
  - eess-md parses them in the same batch, and a canary answered with any other outcome is the
    instrument.
  - A parser with no name, no version or no canaries, or a canary with empty text or an `expect`
    that allows a pass, makes `parseCodeBlocks` throw `ArchConfigError` before anything is
    selected. So do an empty `language` and a budget a timer cannot hold.
  - **What this cannot stop:** a caller who writes a parser that accepts everything except its own
    canaries can still lie to themselves. The canaries make a forged pass deliberate, not
    impossible.
- **A parser that knows why it failed** rejects with an error carrying `remedy` and `blockIndex`
  (an index into `texts`). The remedy becomes the finding's `Fix:` line, and the block its file and
  line.
- **A parser that holds a resource** (a worker, a process) releases it itself once it has answered.
  eess-md aborts the `signal` only when the budget runs out.

**What each failure reports.**

| what happened                                    | reported as                                                    |
| ------------------------------------------------ | -------------------------------------------------------------- |
| no Markdown file loaded                          | a finding, even with `.expectEmpty()`                          |
| files loaded, no block of the language           | the zero-examined finding, unless `.expectEmpty()`             |
| `invalid`                                        | a finding at the block's Markdown line plus the verdict's line |
| `invalid` with no line, or one outside the body  | a finding at the fence line, saying so                         |
| `unrecognised`                                   | a finding with the parser's remedy                             |
| `parse` throws or rejects                        | the instrument                                                 |
| `parse` runs past its budget                     | the instrument, naming the budget                              |
| the wrong number of verdicts, or a malformed one | the instrument                                                 |
| a canary answered wrongly                        | the instrument                                                 |

**The instrument** is one unsuppressable finding per rule. Its rule id is
`eess-md: code-block parser` (exported as `CODE_BLOCK_PARSER_INSTRUMENT`), and its element
`name@version`. While it stands, `examined` still counts the blocks of the language, none of which
has a verdict, so the rule cannot pass. Several rules over one failed parse each carry it, and
`eess-ts check` lists them once, for they say the same. A script gate that collects findings itself sees one per rule.

**`summary()`** is the line a gate prints: "N json blocks parsed with JSON.parse v24…". When the
parser failed it says "0 of N … checked" and gives the cause, never "parsed".

**The budget** is a start-up allowance plus one per text: by default 10 s plus 250 ms a text. Pass
`budget: { startUpMs, perBlockMs }` to change either. When it runs out, eess-md aborts the `signal`
it passed, and stopping is the parser's job. **A synchronous parser cannot be interrupted.** Its
overrun is reported after it returns, and one that never returns is never reported.

**Which blocks.** The language tag is matched in any letter case, and nothing else is normalised
([ADR-019](../adr/019-a-code-blocks-language-tag-is-read-in-any-letter-case.md)): ` ```JSON ` is
read as `json`, and so is `language: 'JSON'`, but ` ```json5 ` is not, and ` ```mmd ` is not
`mermaid`. A corpus whose every block carries such a tag gets the zero-examined finding, which
does not name the tag.

A block that is broken on purpose, such as an example of an error, is kept out by its tag: write it
` ```text `. Narrowing the corpus globs also works. There is no skip comment.

## Controlled vocabulary

Two composable primitives bind free-text references in your prose to a closed
set of names — a bounded-context list, a package list, a set of canonical
folder names — and fail when the prose drifts from it.

`vocabulary(corpus, options)` derives the term set. `VocabularyOptions` has
three sources, unioned: `fromFolders` (ONE glob string, not an array; each matched
directory **that contains at least one file** contributes its basename as a term —
terms are derived by splitting file paths out of `fileIndex`, so a freshly-created
empty folder contributes nothing and the resulting violation will blame your prose
rather than the empty folder), `fromHeadings` (`{ files, depth?
}` — every heading at that depth in the matched files becomes a term), and
explicit `terms`. `normalize` (default: trim) is applied to both the derived
terms and the references checked against them. It returns a `Vocabulary`:
`terms` (the normalized `ReadonlySet<string>`) and the `normalize` function in
force — pass this straight to `.resolveAgainst()`.

`terms(corpus, options)` finds the references. `TermsOptions.label` is a
regex locating a labeled reference on a line (e.g. `/Bounded Context:/`);
`value` (default: strip markdown emphasis characters and trim) extracts the
referenced value from the text following the label match. It returns a
`TermRuleBuilder`, whose elements are `MdTerm` (`value`, `raw` — the line's
text after the label, before cleanup — `doc`, `line`, and since [plan 0468](../work/plans/completed/0468-fields-read-a-labelled-value-in-the-callers-forms.md) `label` and
`form: 'pattern'`). `.resideInFile(glob)`
scopes to a file pattern; `.resolveAgainst(vocab)` is the condition — every
reference's `value` must be a term of the given `Vocabulary`.

```typescript
import { corpus, vocabulary, terms } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/**'] })

// `fromFolders` is ONE glob (a string, not an array). Each matched directory
// that contains at least one file contributes its basename as a term.
const contexts = vocabulary(c, { fromFolders: 'src/contexts/*' })

// `label` locates the reference; `value` (optional) extracts it from the rest
// of the line. The default strips markdown emphasis, trims, AND truncates at
// the first ` · `, ` — `, ` – ` or ` | ` — so "**Billing** — the money one"
// yields `Billing`, not the whole tail. A fenced block that closes is set aside
// before scanning, with fences paired as CommonMark pairs them, so an example
// in one never becomes a reference. A fence that never closes is read past,
// so a malformed document reports too much rather than nothing.
terms(c, { label: /Bounded Context:/ })
  .that()
  .resideInFile('docs/**')
  .should()
  .resolveAgainst(contexts)
  .check()
```

## A labelled value: `fields()`

`fields(corpus, options)` reads a labelled value (`Status`, `Severity`, `Owner`) in the forms your
corpus writes, which you name: eess-md has no default form.

| form        | reads                              |
| ----------- | ---------------------------------- |
| `bold`      | `**X:** v`, `**X**: v`, `__X__: v` |
| `heading`   | `## X: v`, at any heading depth    |
| `bold-line` | `**X: v**`, a whole line in bold   |
| `plain`     | `X: v`                             |

Each form may sit behind up to three spaces, and every form but `heading` after a list marker. The
label is compared ignoring ASCII case and runs of whitespace; `aliases` adds other spellings, each
reported under its own name. `region: 'header'` reads only the record's header: lines before the
first heading of depth 2 or more that is not itself a `## Label: value` heading, so `## Status:
open` followed by `## Severity: High` stays one header. `region: { section: 'Status', depth?: 2 }`
reads only inside the sections of that name (matched as `haveSection` matches, `depth` optional),
from the line after the heading to the section's last line, subsections included; two such sections
are two places the value may be. The unnamed-form scan reads the same region, so a label outside it
is neither read nor reported by `fields()`. Fenced code is not read. A value continues
over lines until a blank line, a heading, another label, or the end of its list item; a `heading`
or `bold-line` value is one line.

The elements are `MdTerm`s, as `terms()` gives, with the `label` as written and the `form` it was
read in. The value is `cleanValue` of the text after the label by default: paired emphasis and a
leading or trailing pictograph removed, whitespace collapsed, nothing cut. Pass `value` to cut it,
composing the exported helpers: `untilDelimiter(['—'])` cuts at the first delimiter, and
`longestOf(words)` takes the longest of your words the text starts with as a whole word, or the
whole text when none matches, so the check reports it. `split` turns one value into several.

```typescript
import { corpus, fields, longestOf, vocabulary } from '@nielspeter/eess-md'

const c = corpus({ roots: ['work/bugs/**'] })
const states = ['Draft', 'Ready', 'Fixed', 'Rejected']

fields(c, { label: 'State', forms: ['bold', 'heading'], value: longestOf(states) })
  .should()
  .resolveAgainst(vocabulary(c, { terms: states }))
  .check()
```

`resolveAgainst` takes a `Vocabulary` or a `RegExp`, which must match the whole value. A field's
finding names the value, the label and the line, never the whole set: `'Shipped' (Status, line 3)
does not resolve against the vocabulary (4 terms)`. A value that is empty after cutting (an
emoji-only `✅`, a `### Status:` with the value on the next line) is a finding too: `(Status, line 3)
has no value this rule can read`.

A line in your rule's selection that names the label with markup before its colon, and that the
rule did not read, is a finding. When a form you did not name reads it: ``found `## Status: open`
at line 3, in a form this rule does not read (heading); add 'heading' to forms, or rewrite the
line``. When no form reads its shape (a blockquote, a task box, `__Status:__`, `## **Status:**`):
``… in a shape no form reads; rewrite it as `**Status:** v`, `## Status: v` or `**Status: v**` ``.
Plain prose is never taken for a label: `Status: see the note` with no markup before the colon is
neither read (unless you name `plain`) nor reported. With `region: 'header'`, a label below the
header is neither read nor reported; [plan 0469](../work/plans/completed/0469-havefield-a-document-has-a-value.md)'s `haveField` reports a value outside the region.
`fields()` reads the same label grammar as `honestyAtClose` (any indent, a bullet or a numbered
marker), and a CRLF file reads as an LF one. This repository's own `check:corpus` reads every live
plan's and bug's State this way.

### A document has a value: `haveField`

`docs(c).haveField(options)` is dual-use, like `haveSection`. After `.that()` it selects the documents
whose labelled value resolves and, with `oneOf` (a `Vocabulary` or a `RegExp`), is allowed; after
`.should()` it asserts every selected document has one. It reads the value as `fields()` does and
resolves one per document: a structured form (`bold`, `heading`, `bold-line`) beats `plain` prose;
one structured value resolves it, and prose that disagrees is reported at its own line; two
structured values are a conflict; plain values alone resolve only when they agree.

```typescript
import { corpus, docs, untilDelimiter } from '@nielspeter/eess-md'

const c = corpus({ roots: ['bugs/**'] })

docs(c)
  .that()
  .haveField({
    label: 'Status',
    forms: ['bold', 'heading'],
    value: untilDelimiter(['—']),
    oneOf: /fixed/i,
  })
  .should()
  .haveSection('Verification')
  .check()
```

Every cause that makes a value unreadable is reported in either position, for the documents the
rule's other predicates keep: `Status is given twice (line 3 'open', line 9 'fixed'); keep one`,
`found … in a form this rule does not read`, `Status at line 14 is outside the header (region:
'header'); …` (with a section region, `State at line 9 is outside the "Status" section (region); …`),
`Status at line 3 has no value this rule can read`, and `prose says Status 'open',
but the field at line 3 says 'fixed'`. As a condition it also reports `no Status field (read as
bold, heading); its labels: Severity, State`, `no section "Status" to read State from (region)`
for a section region the document does not have (a heading of the name at another depth, or inside a
list item, is named), and a value outside `oneOf`. As a selector, a readable
value outside `oneOf` is the filter doing its job and is not reported: a misspelt `Fxed` is a
different value, so pair the rule with `fields(...).resolveAgainst(...)`. So is a document with no
field at all, or a misspelt label (`**Satus:**`): pair the selector with a
`.should().haveField({ label, forms })` rule over the same documents, which reports it. A value
after a code fence that never closes is reported (`Status at line 9 follows a code fence that never
closes; close the fence`), and a plain line the rule does not read is named in the no-field finding.
This repository's `check:corpus` requires one State in every live plan and bug this way, as a
condition.

**As a predicate.** `predicateHaveField(options)` is exported on its own, for `satisfy()` and the
combinators. `inDocuments(predicateHaveField(…))` lifts it onto a document's boxes or links (see
[Scoping a rule to documents](#scoping-a-rule-to-documents-indocuments)); a hand-written lift must
forward `undecided`, or the predicate's `test` refuses. A document whose value cannot be read is **undecided**
([ADR-021](../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)): it is not selected, not
dropped, and each cause is one finding that cannot be suppressed, reported wherever the rule's
verdict depends on it. Combined with a predicate that decides the document anyway (a folder that
excludes it, an `or` branch that holds), it is not reported. A value that resolved, allowed or not, is
decided, even beside prose that disagrees: the condition form reports that. `.select()` over an undecided document
throws, naming the cause.

```typescript
import {
  and,
  corpus,
  docs,
  predicateHaveField,
  longestOf,
  type MdDocument,
  type Predicate,
} from '@nielspeter/eess-md'

const c = corpus({ roots: ['work/**'] })
const closed = predicateHaveField({
  label: 'State',
  forms: ['bold'],
  value: longestOf(['Done', 'Draft']),
  oneOf: /^Done$/,
})
const live: Predicate<MdDocument> = {
  description: 'are live plans',
  test: (d) => !d.relPath.includes('/completed/'),
}

// No closed plan sits in a live folder; a plan whose State cannot be read is reported, not skipped.
docs(c).that().satisfy(and(live, closed)).should().notExist().check()
```

This repository's `check:corpus` states a version of the same rule over its plans and bugs
(`corpus/closed-records-sit-in-done-folders`).

### Reading a field yourself: `resolveFieldValue`

A rule judges a value; a tool that shows one record's value (a board, a report) needs the value
itself. Don't re-read it with `fields()`: `resolveFieldValue(doc, options)` returns what `haveField`
decides for that document, through the same resolver, so a view and the gate cannot disagree about a
record. "Resolve" here means "decide the value", not `fields().should().resolveAgainst()`'s "is in
the vocabulary".

```ts
import { corpus, resolveFieldValue } from '@nielspeter/eess-md'

const c = corpus({ cwd: process.cwd(), roots: ['work/**/*.md'] })
const doc = c.documents().find((d) => d.relPath === 'work/bugs/0001-crash.md')
if (doc !== undefined) {
  const r = resolveFieldValue(doc, { label: 'Status', forms: ['bold', 'plain'], region: 'header' })
  if (r.kind === 'value') console.log(r.values.join(', '))
  else if (r.kind === 'absent') console.log('—', r.message)
  else console.log('?', r.causes.map((cause) => cause.message).join('; '))
}
```

It returns one of three cases, and only `value` carries a value, so a reader cannot take one from a
document whose value cannot be read:

| `kind`       | meaning                                                                                                                                                                                                |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `value`      | the one occurrence `haveField` resolves: its split `values`, `line`, `label` as written (or the alias that matched), `form`, and `notes` (prose that disagrees, a label in a form not read)            |
| `absent`     | no field, or a section region whose section the document lacks; `message` is `haveField`'s (the labels the document does carry, or the missing section), with no line: the whole document is the cause |
| `unreadable` | `causes`, each with its line and message: a conflict (two structured occurrences, agreeing or not), an empty value, a label only in a form not read, code, a value outside the region                  |

It is not a rule: nothing is reported, and an exclusion comment does not apply. Its `values` are the
value as `haveField` reads it (after `value` and `split`), before any `oneOf`; the options type
refuses a `oneOf` (`FieldReadingOptions`), so a `haveField` spec that carries one does not compile as
the reader's options: drop it (`const { oneOf: _, ...spec } = gate`). A misconfiguration that gets
past the types is an `ArchConfigError`: an empty label or alias, `forms: []`, a malformed region, or a
`oneOf`.

Which reader to use:

| reader                     | use it for                              | returns                                                 | differs from `haveField`                                                                                                                                            |
| -------------------------- | --------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `resolveFieldValue`        | a board, a report: one record's value   | one document's value, absent, or unreadable with causes | none, apart from `oneOf` (not read), exclusion comments (a reader applies none), and an empty label or alias or `forms: []` (refused here, accepted by `haveField`) |
| `predicateHaveField`       | selecting documents in a rule           | has / has not (`test`), and the causes (`undecided`)    | none, but no value; `test` refuses a document it cannot judge                                                                                                       |
| `fields()` + `.select()`   | a custom rule over every occurrence     | every occurrence, for a rule's selection                | reads indented and unclosed-fence code (a rule errs toward red); no single value                                                                                    |
| `findState` (rules/ledger) | matching `honestyAtClose`'s own reading | the ledger's state: the first state line, or `null`     | first wins on two lines, the ledger's larger region, `null` with no cause after an unclosed fence                                                                   |

### A value agrees with its folder: `agreeWithFolder`

`docs(c).should().agreeWithFolder({ field, groups, direction, normalize? })` says that a document's
labelled value and the folder it sits in agree: a closed bug is in `fixed/`, and nothing in `fixed/`
is open. `field` is read as `fields()` reads it and resolved as `haveField` resolves it, one value per
document (`split` is not taken). Each group binds its `values` to its `folders`, globs relative to the
corpus's `cwd` as `resideInFolder` takes them; one group may say `folders: 'rest'`, every selected
document no other group's folders hold. Every group, folder and label is yours: there is no default.

```typescript
import { corpus, docs, longestOf } from '@nielspeter/eess-md'

const c = corpus({ roots: ['work/bugs/**'], frozen: [] })
const words = ['Draft', 'Ready', 'Parked', 'Fixed', 'Rejected']

docs(c)
  .that()
  .resideInFolder('work/bugs/**')
  .should()
  .agreeWithFolder({
    field: { label: 'State', forms: ['bold'], value: longestOf(words) },
    groups: [
      { values: ['Draft', 'Ready', 'Parked'], folders: 'rest' },
      { values: ['Fixed'], folders: ['work/bugs/fixed/**'] },
      { values: ['Rejected'], folders: ['work/bugs/rejected/**'] },
    ],
    direction: 'both', // value → folder and folder → value
  })
  .rule({ id: 'bugs/state-agrees-with-folder' })
  .check()
```

**`direction` is required.** It is the kernel's `Direction`, as `correspondence()` reads it, with the
value on the left and the folder on the right; write the arrow beside it, as above, and every
finding's rule text prints it (`agree with their folder (State, value → folder)`). Adopters split on
it, one way or both, so it has no default:

| the document                            | `left-to-right` (value → folder) | `right-to-left` (folder → value) | `both`        |
| --------------------------------------- | -------------------------------- | -------------------------------- | ------------- |
| in K's folders, value in K              | —                                | —                                | —             |
| in K's folders, value in another J      | wrong folder                     | wrong folder                     | one finding   |
| in no group's folders, value in K       | belongs in K's folders           | —                                | belongs in    |
| in K's folders, value in no group       | unknown value                    | unknown value                    | unknown value |
| in no group's folders, no group's value | —                                | —                                | —             |
| in K's folders, no value                | —                                | no value                         | no value      |
| a value that cannot be read             | reported                         | reported in a bound folder       | reported      |

With a `'rest'` group every selected document is bound, so direction changes only the no-value and
unreadable rows. A one-way rule, such as "a closed folder holds no live value", is then made by the
selection: select the closed folders and read `right-to-left`.

**The findings,** each at the value's line:

- `` `Fixed` (State, line 3) belongs in work/bugs/fixed/**; work/other/9.md is in none of its folders. Move it or change the value. ``
- ``wrong folder: `Draft` (State, line 3) belongs outside work/bugs/fixed/**, work/bugs/rejected/**; work/bugs/fixed/10.md is in Fixed's folders. Move it or change the value.``
- `` `Shipped` at line 3 is none of the declared values (Draft, Ready, Parked, Fixed, Rejected); fix the spelling, or add it to a group ``: the values are a closed set within the bound folders. A
  document in no group's folders whose value is in no group is not judged; add a `'rest'` group to
  close the set everywhere.
- `work/bugs/fixed/14.md is in Fixed's folders and has no State field (read as bold); its labels: Status`.
- A value that cannot be read is reported with `haveField`'s message (given twice, empty, in a form
  the rule does not read, outside the header) and never judged by its first occurrence. A value that
  resolved still carries `haveField`'s other findings (prose that disagrees, a label in a form the
  rule does not read): every rule that reads the field reports them, under its own id.

**Not this rule's:** a document in no group's folders whose value is in no group. No group claims it
and no folder binds it. To judge it, bind its folder, add a `'rest'` group, or pair the rule with
`fields(...).resolveAgainst(vocabulary(...))`.

**The declaration's own findings,** once per rule, which no `.excluding()`, comment or baseline
removes: two groups whose folders both hold a selected document (bind each folder to one group, or
make one `'rest'`); a folder glob that matches no path in the corpus, or one that can never match
(a leading `/`), one finding per glob instead of one per record; and, reading folder → value, a group
whose folders hold no document in the corpus. Malformed groups are refused when the rule runs, naming
the option: no groups, a group with no values or no folders, an empty value, a value (after
`normalize`) in two groups, one glob in two groups, two `'rest'` groups.

`normalize` is applied to the value read and to every declared value; it defaults to none, so values
compare exactly. `examined` is the kernel's, the documents the rule selected. An agreement that
selected documents and judged none, because a misspelt label, the wrong `forms` or a `region` the
value is not in reads no value, is its own finding (`selected 3 documents, judged none: the field read
no value (check its label, forms or region)`), which no suppression removes and which fires whatever
other conditions sit beside it. When the values were read but every selected document sits in no
group's folders and carries a value no group names, the finding says so instead (`2 selected
documents carry values no group names (Draft, Open) and sit in no group's folders: declare them in a
'rest' group, or select a folder a group binds`). Frozen documents are judged like any other: a done
folder is usually frozen, and it is the folder this rule most needs to read; select with `areLive()`
to leave them out. [`examples/md/a-record-sits-in-its-states-folder.test.ts`](../examples/md/a-record-sits-in-its-states-folder.test.ts)
shows three shapes, each reading its value with `region: 'header'` so a status further down the
record is not read. This repository's `check:corpus` holds each lane's done folders to its done
values this way (`corpus/done-folders-hold-done-values-*`).

### A value agrees with the document's own path: `agreeWithPath`

`docs(c).should().agreeWithPath({ path, title, normalize? })` says that a value read out of a
document's own path and the same value read out of its title agree: a decision record named
`0003-use-a-message-queue.md` is titled `3. Use a message queue`, not `4. …`. Folder agreement
(`agreeWithFolder`) asks which glob holds a file; path agreement reads a value out of the path itself.
Both patterns are yours: there is no default.

```typescript
import { corpus, docs } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/decisions/**'] })

docs(c)
  .should()
  .agreeWithPath({
    path: /(?:^|\/)(?<value>\d{4})-[^/]*\.md$/, // the number in the file name
    title: /^(?:(?<value>\d+)\. |ADR-(?<value>\d+): )/, // the number in either title form
    normalize: (v) => v.replace(/^0+(?=\d)/, ''), // the file pads the number, the title does not
  })
  .rule({ id: 'decisions/number-agrees' })
  .check()
```

**The value is the pattern's named group `value`,** as `mentions()` reads its pattern's named groups.
An alternation names `value` in each branch, and the branch that matched gives it. A pattern without
a `value` group is refused when `agreeWithPath` is called, naming the option. The title is read as
`haveTitle()` reads it: the document's first heading, at depth 1. The match is the leftmost, so anchor
a title pattern, or it may read another record the title names first. A caller's `g` or `y` flag is
dropped, so no `lastIndex` carries from one document to the next.

**A value that is not there is never a value:** a pattern that does not match, a `value` group that
took no part in the match, an empty capture, and a value `normalize` makes empty each read as no value,
so two sides that read nothing never agree. `normalize` applies to both sides and defaults to none
(exact strings); a `normalize` that throws stops the rule. Choose one that keeps distinct values
distinct: `(v) => String(Number(v))` turns every value that is not a number into `NaN`, so two
different ones would agree, and loses digits past 2^53; stripping leading zeros, as above, does
neither. When the compared values differ from the written ones, the finding names both.

**The findings,** each at the document's line (the title's; line 1 for the path):

- `notes/x.md holds no value the path pattern reads (/…/): name the file as the pattern expects, or widen the pattern`
- `no title: the document has no heading`, and `haveTitle()`'s other causes, word for word.
- `its title "Use a message queue" holds no value the title pattern reads (/…/)`
- `the path says 0003 and the title says 4 (compared as 3 and 4 after normalize): correct the one that is wrong, by renaming the file or editing the title`

A document whose path and title both fail reports both. **One mistake, one finding:** when the
selection holds documents and none was judged (both values read), the agreement reports it once, at
the first selected document, naming each cause (a pattern that read none of the paths or titles, no
document with a title, or both sides reading but never on the same document), and a side that read
nothing reports no finding per document beside it. That finding is the rule's, not a document's, so
no `.excluding()`, comment or baseline removes it. The rule's `examined` is the documents selected, as
every rule's is, so a rule declared `.expectEmpty()` that selected documents expires.

### Unique values: `beUniqueBy`

`beUniqueBy(key, what)` says that no two selected elements share `key`'s value. Every member of a
group is a finding at its own line, naming the others (ten at most, then "and N more"), so an
exclusion or a baseline entry for one member cannot hide the group. Values compare exactly: `key` is
where you normalise. `what` names the value in the message. It has two forms:

- **Keyed by the value under a label**, on `fields()` (and `terms()`): each occurrence is an element,
  reported at its own line. A value the rule cannot read (empty after cutting) is reported as
  `resolveAgainst` reports it, never grouped with another.
- **Keyed by the document**, on `docs()`: each document is an element, reported at its line 1. Use it
  when the key comes from the document itself, such as a slug or a number in its file name.

```typescript
import { corpus, docs, fields, type MdDocument, type MdTerm } from '@nielspeter/eess-md'

const c = corpus({ roots: ['work/**', 'guides/**'] })

// No two records carry the same Id. Leading zeros carry no meaning here, so `066` and `0066` collide.
const id = (f: MdTerm): string => f.value.replace(/^0+(?=\d)/, '')
fields(c, { label: 'Id', forms: ['bold'] })
  .should()
  .beUniqueBy(id, 'Id')
  .check()

// No two guides publish at one slug.
const slug = (d: MdDocument): string => d.relPath.replace(/^.*\/|\.md$/g, '')
docs(c).that().resideInFolder('guides/**').should().beUniqueBy(slug, 'slug').check()
```

A finding reads `records/b.md:3 has the same Id as 1 other: records/a.md:3`. A selection with no
element is red, as for any rule; one element is green. [`examples/md/unique-ids.test.ts`](../examples/md/unique-ids.test.ts)
and [`examples/md/unique-slugs.test.ts`](../examples/md/unique-slugs.test.ts) show both forms. This
repository's `check:corpus` keeps record numbers unique this way (`corpus/record-number-unique`).

## ADR enforcement tables

`eess-md` ships an `adrEnforcement()` preset that validates the `## Enforcement` table convention: every ADR ends with a **Clause | Tier | Mechanism | Status** table, tiers are valid, and cited file paths resolve. It does **not** check that a cited `it('…')` title names a real test: that is `eess-crossvalidate`'s `adrCitationsResolve`, which reads the test AST — see [`eess-crossvalidate`](/crossvalidate). If your ADRs cite test titles, run it too; with `eess-md` alone, a title citation is not verified by anything.

`adrEnforcement(corpus, options?)` takes `AdrEnforcementOptions`: `dir` (glob
selecting ADR files, default `docs/adr/**`), `section` (default
`/^enforcement$/i`), `columns` (header patterns for the tier/mechanism/status
columns, default English), `tiers` (valid tier numbers, default `[1,2,3,4,5]`),
and `verifyCitations` (default `true` — turn off to gate on the table's shape
without checking cited paths). It extends the kernel's `PresetBaseOptions`, so
`overrides` can downgrade or disable its three rule ids individually
(`adr/enforcement-declared`, `adr/valid-tiers`, `adr/citations-resolve`).

### Citing something that is not a file or a test

`adrEnforcement` resolves one citation form in a Mechanism cell, a backticked
file path: a name with a `/`, one that starts with a dot, or one whose extension is a file's
(`vitest.config.ts`, `package.json`). A dotted identifier such as `` `it.skip` ``,
`` `describe.each` `` or `` `process.env` ``, or a version such as `` `1.2` ``, is not a file and is
not reported missing ([bug 0447](../work/bugs/fixed/0447-adr-enforcement-reads-a-dotted-name-as-a-file.md)). An `it('…')` title is `eess-crossvalidate`'s to resolve. A team whose mechanism is a **named rule in
its own architecture tool** — `` `acme/handlers-validate-input` ``, defined in
its `arch.rules.ts` — cites neither, and the preset takes no plugin for it: what
counts as a _live_ id is the team's fact, not the corpus's, and a plugin host
would make an opinionated preset own overlap and ordering for twenty lines you
can write. Those twenty lines are two primitives from above, joined: `rows()`
gives you the Mechanism cells, and `correspondence()` binds what they cite to
the set you hold.

```typescript
import { corpus, rows, correspondence, type MdRow } from '@nielspeter/eess-md'

const c = corpus({ roots: ['docs/adr/**'] })

// Your citation form. The preset's is a path; an it('…') title is eess-crossvalidate's.
const RULE_ID = /`(acme\/[a-z0-9-]+)`/g

// Every Enforcement-table row, then one element per id a row cites — each
// attributed to the row, so a stale citation reports the ADR and the line.
const enforcementRows = rows(c, {
  section: /^enforcement$/i,
  columns: { mechanism: /mechanism/i },
}).select({
  label: 'enforcement row',
  identify: (r) => ({ name: `${r.doc.relPath}:${r.line}`, file: r.doc.relPath, line: r.line }),
})
const cited = {
  elements: enforcementRows.elements.flatMap((row) =>
    [...row.get('mechanism').matchAll(RULE_ID)].flatMap((m) => {
      const id = m[1]
      return id === undefined ? [] : [{ id, row }]
    }),
  ),
  label: 'cited rule id',
  identify: (x: { id: string; row: MdRow }) => ({
    name: x.id,
    file: x.row.doc.relPath,
    line: x.row.line,
  }),
}

// The live set is yours to hold — what your rule tool reports, or a frozen
// snapshot of it. Read it however you keep it; the correspondence only needs
// the names.
const liveIds: string[] = ['acme/handlers-validate-input', 'acme/no-cross-context-import']
const live = {
  elements: liveIds,
  label: 'rule declared in arch.rules.ts',
  identify: (id: string) => ({ name: id }),
}

// Both directions: a cited id that is not live, and a live id no ADR cites.
correspondence({ left: cited, right: live })
  .should()
  .beComplete({ direction: 'both' })
  .because(
    'every rule id an ADR cites is live, and every live rule is the mechanism of some clause',
  )
  .check()
```

What makes this red when it is wrong, rather than quietly green: a
correspondence counts **both** sides as its evidence, so a `RULE_ID` pattern
that matches nothing over a non-empty live set is not a pass — every live id
is then uncited, and `beComplete` reports each one — and an empty live set over
cited ids reports every citation as unresolved. Only both sides empty examines
nothing, and that is the configuration finding, not a tick.

The reverse direction is the half the preset cannot give you. Its own checks
are built on `haveTableRowsSatisfying`, which sees one row at a time and cannot
know what is live and uncited. Reach for that when the forward check alone is
what you mean; for the both-directions contract, the correspondence is the
primitive.

## Ledger reconciliation

`@nielspeter/eess-md/rules/ledger` ships a second opt-in preset,
`honestyAtClose` — the working-method's "an item closes with nothing silently
lost" gate. It reads GFM task boxes (via `collectTaskItems`, above) and a
document's `State:` header line, and reports ten things: a done item with an
open box carrying no disposition token (`ledger/silent-open-box`), a
`Deferred: none` summary that contradicts a box disposed as
`deferred→<home>` (`ledger/deferred-none-lie`), a `State:` value that
doesn't match its folder (`ledger/state-folder-mismatch`), a state that disagrees with itself
(`ledger/states-disagree`, described below), a `State:` value
outside the declared vocabulary (`ledger/unknown-state`), a fenced code block that
never closes (`ledger/unterminated-fence`), and a document whose header has a
`State:` line only inside a code block (`ledger/state-in-code`). The last two are the
same fact seen twice: by CommonMark a line in code is not prose, so a record whose State
line is code states nothing, and the gate would check nothing without them. The gate
cannot tell such a record from a document that is not one — a guide in the lane showing
the template in a code block — so `ledger/state-in-code` reports that too; name a
document like that in `boardFiles`.

The last three are about a state the preset could not read at all ([bug 0444](../work/bugs/fixed/0444-honesty-at-close-reads-state-only-and-says-nothing.md)):

- **`ledger/state-under-another-label`**: a record with no `State:` line whose header holds a
  value from the vocabulary under another label, such as `**Status:** Done` or `Status: Done`. A
  page that is not a record but carries such a line (`**Questions:** Open`) is reported too; list
  it in `boardFiles`.
- **`ledger/state-outside-header`**: a document whose header (its preamble and first section, where
  the state is read) holds no state line while a later line does, such as a `- **State:** Done`
  under a second `## Status` section ([bug 0120](../work/bugs/fixed/0120-no-state-and-cannot-find-it-are-the-same-answer.md)). The finding names that line: move it into the
  header, or, if it is not the record's state (an option's), add the record's own line to the header;
  list a document that is not a record in `boardFiles`.
- **`ledger/no-readable-state`**: a call in which no document carries a state line at all.
  Raised once per call. Its first remedy is to narrow the corpus you pass to the folders that hold
  records, because the preset has no lane list: each call is one lane.

**`ledger/states-disagree`** is a record that says two states. Two `State:` lines that disagree are
one form ([bug 0623](../work/bugs/fixed/0623-the-ledger-reads-the-first-of-two-states.md)); a state
word under another label in the header that disagrees with the state read is the other
([bug 0627](../work/bugs/fixed/0627-a-state-under-another-label-beside-a-read-one-is-never-compared.md)):
`**State:** Draft` beside `## Status: Done`, `**Status:** Done` or `Status: Done`. Every disagreeing
line is named, and the state/folder check reports it before it reads either; the box checks still
read the first `State:` line. Under another label only a whole value counts: the text after the
label, its markup cleaned as `cleanValue` does and cut at the first `—` or `–`, a trailing period
dropped, must be a state word (`Done`, `**Done**`, `Done — merged`, `Done.`), under a label or a heading alike. `**Phase 1:** Done
(40/40 pages)` and `**Note:** Done with the spike` are not states, so they stay quiet; one that
agrees stays quiet too. A plain `Label:` on a later line of a paragraph inside a list item is that
item's prose, not a field, so the history a record keeps in its State bullet
(`  Previously read: Ready — frozen …`) stays quiet. That position rule is a measured choice, not a
reading of intent, and these shapes stay quiet with it: a conflicting plain label continuing the
State bullet or any other bullet (`- **Owner:** Ann` then `  Status: Done`), a value in a blockquote, a value that only starts with a state word, a `## Label: value` heading after the header's first plain heading, a whole bold line (`**Status: Done**`), a linked value (`[Done](x.md)`), and an ASCII `-` separator. A nested list item
(`  - Previously: Draft`) is a field of its own and is compared; reword it if it is history.

A corpus that writes its state under another label passes `label: 'Status'`, or adds it with
`aliases: ['Status']`. A record whose header carries its state as a heading, `## Status: Done`, is read too, under the
labels in force; a run of `## Label: value` headings before the first plain section heading is one
header ([bug 0476](../work/bugs/fixed/0476-honestyatclose-reads-no-heading-form-state-and-says-nothing-beside-readable-records.md)). As with a label line, the value is matched from its start, so `## Status: Open
questions` reads `Open`.

The vocabulary finding, `ledger/unknown-state`, is the one a new adopter meets first, and it is a **violation,
not an ignore**: the default vocabulary is `Draft | Ready | Open | Done |
Won't-do`, so a corpus using `In Review` or `Shipped` reds until you pass your own
`states`/`terminalStates`. An unreadable state is reported rather than skipped on
purpose — a record whose status nobody can parse is indistinguishable from one
that has none, which is what [bug 0120](../work/bugs/fixed/0120-no-state-and-cannot-find-it-are-the-same-answer.md) is about.

`findState(text, vocabulary, root?, labels?)` is the same scan the preset uses to read a
document's status, exported so a caller reads it as the preset does. It is not `haveField`'s
reading: it returns the first state line (the preset itself also reports two that disagree,
`ledger/states-disagree`, [bug 0623](../work/bugs/fixed/0623-the-ledger-reads-the-first-of-two-states.md)),
its region is the ledger's larger one, and a line after an unclosed fence gives `null` with no
cause. `findState` returns `{ state?, raw, line }` or `null`, and the three things it
gets right are the three a hand-rolled regex gets wrong: it reads the document's prose as
CommonMark does, through the parser the task-box pass uses (so an example `**State:** Draft` in a
code block — fenced with any run of backticks or tildes, or indented — is not the document's state;
HTML blocks are read as prose; pass the parsed `root` if you have it), it accepts every label form the corpus uses (`**State:**`, `**State**:`,
`__State__:`, bare `State:`, with or without a bullet), and it canonicalises
apostrophe glyphs so a smart-quoted `Won’t-do` is the same token as `Won't-do`.
`state` is absent when the value is outside `vocabulary` — `raw` still carries
what was written, which is what `ledger/unknown-state` reports. `null` means no State line in
prose: a record whose State line sits only in a code block, or after a fence that never closes, is
`null` too — `honestyAtClose` reports those, and a caller of its own should not read `null` as "not an
item" without the same check. To read a field as `haveField` decides it, use `resolveFieldValue` (above).

If you are writing your own ledger check, call this rather than re-deriving it.
This repo learned that twice: once when `check-ledger.mjs` re-derived the scan and
printed a wrong denominator, and again when a new check hand-rolled the same
regexes and got all four of the above wrong.

Like every preset, `honestyAtClose` throws by default: `HonestyAtCloseOptions`
extends `PresetReportOptions`, so `report: 'return'` hands you the
`ArchViolation[]` instead and `report: 'warn'` prints without failing, except on a configuration finding ([ADR-008](../adr/008-caller-owns-reporting.md) —
the caller owns emission). The same is true of `adrEnforcement`.

```typescript
import { corpus } from '@nielspeter/eess-md'
import { honestyAtClose, ledgerStats } from '@nielspeter/eess-md/rules/ledger'

const c = corpus({ roots: ['work/**'] })
const opts = {
  doneFolders: ['completed', 'fixed'],
  // Declared together or not at all — see below.
  states: ['Draft', 'Ready', 'Open', 'Done', "Won't-do"],
  terminalStates: ['Done', "Won't-do"],
}

// Throws on the first finding — pass `report: 'return'` to get the array instead.
honestyAtClose(c, opts)

// Print what it examined; a zero here is the failure to watch, not a pass.
const stats = ledgerStats(c, opts)
console.error(`${stats.doneItems} done-items across ${stats.scanned} records`)
```

`HonestyAtCloseOptions` configures the vocabulary this reads: `doneFolders`
(path segments marking a document done, beyond a terminal `State:` token),
`boardFiles` (basenames that are never scanned as items — `ROADMAP.md` and
friends), `closeInPlace` (disable the folder-placement half, for a corpus that
closes items where they sit instead of moving them), `states` and
`terminalStates` (the full `State:` vocabulary and which of it counts as
closed — a bug lane passes `['Draft', 'Ready', 'Fixed', 'Rejected', 'Parked']`
/ `['Fixed', 'Rejected']` where a plan lane passes the default `Done`/`Won't-do`
shape), `label` and `aliases` (the label a record's state is written under: default `State`;
`aliases` adds labels beside it, and a blank label is refused). **Pass `states` and
`terminalStates` together, or neither**: either one alone throws
an `ArchConfigError`. They declare one vocabulary, and a half used to take the other from the
defaults — so a closing token you added to `states` was never terminal, its records were never
treated as done, and their open boxes passed with no finding at all ([bug 0284](../work/bugs/fixed/0284-a-declared-vocabulary-disjoint-from-its-terminal-set-turns-the-gate-off.md)). To keep the
defaults and add your own tokens, extend both lists. Then there is `expectEmptyHeaders` (declare that a freshly-bootstrapped lane may
legitimately hold zero items yet — the declaration expires the day a real
document appears).

`ledgerStats(corpus, options?)` is the denominator `honestyAtClose` computes
for itself, exposed separately so a caller can print it rather than staying
blind-and-green: a `LedgerStats` — `scanned` (documents considered, board
files excluded), `withReadableState` (…of which carry a state line, under the
labels in force, that the declared vocabulary can read), `unreadableState` (…of which carry one it
can't), and `doneItems` (…of which are done, by folder or by terminal state,
and so ledger-checked). A caller should print this, not re-derive its own copy
of the same expression — this repo's own `scripts/check-ledger.mjs` did once,
and its copy silently disagreed with the preset.

See the [package README](https://github.com/NielsPeter/eess/tree/main/packages/md) for the full DSL surface.
