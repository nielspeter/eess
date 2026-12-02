# Proposal 029 — md and kernel: six blocks an adopter's record checks wrote by hand

**State:** Draft — filed 2026-12-02 from an adopter's list, at the maintainer's request; surveyed and
measured here on `main` at 5c520d15; not yet reviewed.
**Priority:** Medium — no false green: each ask is a check the adopter already runs with code of its
own. It extends reach. The cost of the gap is hand-written parsing beside eess-md, which is where the
adopter's own earlier parsing missed collapsed and shortcut reference links, setext headings and a
rule that examined nothing.
**Origin:** inbound · consuming project, 2026-12-02, on eess-md 0.19.0 (the newest published), each
claim measured here.
**Affects:** `@nielspeter/eess-md` (asks A–E), `@nielspeter/eess` (ask F).

## Problem

An adopter moving its record checks (an ADR schema, a lane of work records, a link check, a corpus
check over twenty document types) onto eess-md listed eleven things it wrote by hand. The
[survey](#existing-code-survey) found five of the eleven answered or owned already. Six remain, each a
block no package offers:

- **A.** Sections in a given order, each at most once.
- **B.** A labelled value written in a two-column header table (the MADR header).
- **C.** The links in a table cell, joined to their row and column.
- **D.** A link to the repository's own hosted URL, resolved as the path it names.
- **E.** Whether a mention sits in struck-through text.
- **F.** Every element claimed by exactly one of several selections, naming the claimers.

## Evidence

Measured 2026-12-02 with `corpusFromText` against `packages/md/dist` built from 5c520d15 (probes kept
outside the repository; each runs in well under a second).

- **A.** A document with sections `Context`, `Decision`, `Extra`, `Context` at depth 2. The closed-set
  rule `sections(c).that().areAtDepth(2).and().satisfy(not(sectionsNamed(/^(?:Context|Decision)$/))).should().notExist()`
  examines 1 and reports `docs/a.md:11 should not exist`. The repeated `Context` at line 15, and any
  order, are reported by nothing: no condition reads two sections against each other
  (`haveSection`'s options are `depth` and `satisfying`, and `beUniqueBy` is on `docs()`, `fields()`
  and `terms()`, not `sections()`).
- **B.** A MADR header, `| **Status** | Proposed |` then `| **Date** | 2026-01-02 |` and
  `| **Deciders** | team |`. `doc.tables[0]` is
  `{ header: ["Status","Proposed"], rows: [["Date","2026-01-02"],["Deciders","team"]] }`, and
  `resolveFieldValue(doc, { label: 'Status' })` over all four forms returns `absent`: `FieldForm` is
  `'bold' | 'heading' | 'bold-line' | 'plain'` (`packages/md/src/model/fields.ts:30`). The first
  field sits in the table's header row, so a `rows()` reading has to bend its column patterns around
  it, and the value's links are flattened.
- **C.** A link in a table cell is examined by `links()` (`examined=1`), and nothing on it says which
  row or column it is in; `MdRow` keeps only flattened text ("Cell text is flattened (bold/links
  become plain text)", `packages/md/README.md:128`). Joining a link to its row by line, through
  `doc.tables[].rowLines`, works for a row and cannot give the column.
- **D.** `https://github.com/<owner>/<repo>/blob/main/adr/0001-x.md` resolves as
  `{ kind: 'external' }`, decided before anything else is read
  (`packages/md/src/model/resolve-link.ts:419`). Rewritten by the caller to `/adr/0001-x.md`, it
  resolves. eess's own example writes that rewrite by hand
  (`examples/md/a-link-names-the-record-it-mentions.test.ts`), so this is the second caller to.
- **E.** In `~~ADR-0003~~ and ~~ADR~~-0004`, `mentions()` matches `ADR-0003` and `ADR-0004`, the
  second joined across the strikethrough as phrasing runs are joined across emphasis. Nothing on the
  mention records the `delete` node, so a crossed-out reference (an answered wait, a withdrawn
  citation) cannot be told from a live one.
- **F.** Over `guides/x.md`, `guides/how-to/y.md` and `other/z.md`, with selections `guides/**` and
  `guides/how-to/**`, the recipe in `examples/md/unclaimed-and-double-claimed.test.ts` reports
  `guides/how-to/y.md should not exist` and `other/z.md should not exist`. The first finding does not
  say which selections claim the file. The recipe needs one `and()` per pair: the adopter's twenty
  document types are 190 pairs. The growth was accepted on purpose in
  [plan 0456](../plans/completed/0456-kernel-notexist-and-dead-glob.md); a reader of the finding still
  has to work out the claimers by hand.

## Existing code survey

What the survey answered, so those items do not return as asks:

| Adopter's item                                                       | Answer                                                                                                                                                                                                                                                                                                                                    |
| -------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A field of a link target outside the rule's corpus                   | **Exists.** `resolveLink(link, secondCorpus)` returns `kind: 'document'` with the parsed `doc`, and `resolveFieldValue(doc, { label: 'Status' })` gives `Accepted` (measured).                                                                                                                                                            |
| A selection that may be empty without lapsing                        | **By design**, [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) §3. The idiomatic form is an absence rule, `.should().notExist()`, which passes on zero and still reds on a dead selector.                                                                                                                                 |
| Front matter read whatever it holds                                  | **By design**, [bug 0087](../bugs/fixed/0087-frontmatter-parsed-as-setext-heading.md) and [spike 0613](../spikes/0613-which-readers-the-front-matter-guard-answers-to.md). A scalar key is still readable as a `plain` field (measured).                                                                                                  |
| `areLabelled()` on fields that share one paragraph                   | **Owned**, [bug 0414](../bugs/0414-a-label-after-a-soft-break-is-reported-never-read.md). Not silent: the rule reports the label and a zero-examined finding (measured).                                                                                                                                                                  |
| Only the files git tracks                                            | **Owned**, [bug 0446](../bugs/0446-a-link-to-an-untracked-file-resolves.md); `ignore` does not help ([bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md)).                                                                                                                                           |
| `areInCode()` on mentions                                            | **Owned**, [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md); `m.inCode` exists (`packages/md/src/model/mentions.ts:28`).                                                                                                                                                                                     |
| A mention that is a whole code span                                  | **Built, unreleased**: `keepBackticks` and `codeGroups`, [plan 0647](../plans/completed/0647-md-a-mention-reading-that-keeps-backticks.md).                                                                                                                                                                                               |
| `diagram()` over a class diagram in a Markdown fence, found in place | **Owned**, [proposal 006](./006-mermaid-beyond-classdiagram.md) ask A2, [plan 0213](../plans/0213-diagram-provenance-for-fence-callers.md) (Draft, blocked on [bug 0211](../bugs/0211-diagram-sniffs-its-input-and-reads-arbitrary-files.md)). Measured: `diagram(block.value)` parses and a rule runs, its finding at `<inline>` line 3. |
| An eess-md-only rules file from a CLI                                | **Exists**, with eess-ts installed: `eess-ts check rules.mjs` runs it with no tsconfig (measured, 88 ms).                                                                                                                                                                                                                                 |

The six asks, against what is there:

- **A** is [proposal 017](./017-md-blocks-to-check-a-documents-shape.md)'s block 15, "sections in a
  given order", which that proposal holds. Its disposition row says "all of 15 stay Held" and does not
  state what would unhold it, which this lane's own rule calls "a defect in the disposition". This
  proposal carries the demand; where block 15 is then decided is for the review.
- **B** and **C** are genuinely new. `fields()` reads four forms and no table; `rows()` reads a table
  by column names and keeps no links. [Plan 0468](../plans/completed/0468-fields-read-a-labelled-value-in-the-callers-forms.md) records that a label in a table "cell is neither read nor reported".
- **D** is genuinely new as an option; the rewrite exists only as caller code in an example.
- **E** is new, and would sit beside [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s `escaped` fact on `MdMention`.
- **F** is new. Nothing in it is Markdown: the selections are predicates, so it belongs in the kernel.

**Related, not an ask.** Finding A's and F's absence findings name a line, never the element
(`docs/a.md:11 should not exist`, from `atLine`, `packages/md/src/builders/sections.ts:47-49`). That
is the defect [bug 0590](../bugs/0590-a-mention-absence-finding-does-not-name-its-match.md) records
for mentions, on another builder. It is a defect, not a wish, so it goes to that bug or a sibling, not
into this proposal.

## Proposed API

Shapes to argue, not decisions:

- **A.** `docs(c).should().haveSectionsInOrder(['Context', 'Decision', /^Consequences$/], { depth: 2 })`:
  the named sections appear in this order, each at most once; a missing one is `haveSection`'s
  finding, not this one's. A `closed: true` option would add "and no other section at this depth",
  which today is a second rule. The finding names the section that steps back or repeats, and the one
  it should follow.
- **B.** A fifth `FieldForm`, `'table'`: a two-column table at the document's header whose left cell
  is the label, the header row included, so `fields()`, `haveField` and `resolveFieldValue` read it
  like the other forms. The value keeps its cell's links, as the other forms' values do.
- **C.** On each table link, `row` and `column` (the header text of its column), with predicates
  `links().that().areInTableColumn('Epics')`; or `MdRow.cells[i].links`. One of the two, not both.
- **D.** `LinkResolveOptions.hostedUrls: [{ prefix: 'https://github.com/<owner>/<repo>/blob/', ref: 'segment' }]`:
  a URL under a prefix resolves as the path after its ref, and the result reports the ref. Whether a
  ref that is a commit (a snapshot) is judged at all is an open question below.
- **E.** `MdMention.struck: boolean` (any part of the match sits in a `delete` node), with a predicate
  beside [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s.
- **F.** In the kernel, `claimedOnce(builder, { selections: { adr: a, plan: p, … } })` or a condition
  `beClaimedOnceBy({ … })`: each element is selected by exactly one named selection; the finding names
  every claimer ("claimed by `plan` and `bug`") or says none claims it. Linear in the selections.

## Alternatives considered

- **Leave A–F to caller code with `satisfy()`.** Each is expressible today, as the adopter did. The
  cost is the measured one: hand-written parsing is where their misses were, and each caller writes
  the same code again. The review decides per ask whether that is acceptable (Docs-only) instead.
- **B as a `rows()` recipe** instead of a field form. It works for a header row that is not a field;
  MADR's header row is one, and a recipe cannot keep the links.
- **D as a documented recipe** (eess's own example already is one). It cannot report the ref or say a
  URL under the prefix pointed at nothing.
- **F as a doc page for the quadratic recipe.** Already exists; the claimers stay unnamed.

## Acceptance criteria

Per ask, the break class that must produce a violation, and how non-vacuity is kept:

- **A.** A section moved before one it must follow reds, naming both; a repeated section reds, naming
  both lines; a document in template order passes; a rule over documents with none of the named
  sections is a zero-examined finding, not a pass. Sabotage: a condition that never compares order
  stays red on the moved-section fixture.
- **B.** A MADR header whose `Status` value is outside the allowed set reds at the header row's line;
  a value spelled as a near miss is reported as such, not as absent; a document with no header table
  is absent, not a pass. A table that is not in the header region is not read as fields.
- **C.** A link in the named column whose target does not resolve reds at its own line; a link in
  another column is not selected; renaming the column so it matches nothing is a dead-selector
  finding.
- **D.** A hosted URL to a file that does not exist reds; one to a file that exists passes; a URL under
  another owner stays `external`; the ref is in the result. A prefix that matches no link in the
  corpus is reported, as an exclusion that matches nothing is.
- **E.** A struck-through mention is excluded by the predicate and a live one is not; `~~ADR~~-0004`
  counts as struck.
- **F.** A file claimed by two selections reds naming both; a file claimed by none reds naming none; a
  selection widened to everything reds every file twice; zero elements is a zero-examined finding.

Every ask is represented in `scripts/check-nonvacuity.mjs` before it ships, and this repository's
own gates use A (the ADR template's order), F (`scripts/lib/lane-claims.mjs` builds the pairwise
recipe today) and E (struck-through board rows) if they ship.

## Open questions

Decisions reserved for the maintainer:

1. **A's home.** Is block 15 unheld inside [proposal 017](./017-md-blocks-to-check-a-documents-shape.md), or decided here?
2. **B's region.** Does a table field count only in the header region (as `region: 'header'` reads
   today), or anywhere?
3. **C's shape.** A link's row and column, or links on `MdRow`'s cells?
4. **D's refs.** A ref that is a commit names a snapshot: judge it against the working tree, skip it,
   or report it as unjudgeable ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md))?
5. **F's placement and name.** A kernel condition every dialect inherits, or an md helper first?
6. **Order.** Which of A–F, if any, ships first. They share no root cause and can be split.

## Scope

In: the six asks above. Out: the five items the survey answered (they are answered or owned
elsewhere); the line-only absence finding (a defect, [bug 0590](../bugs/0590-a-mention-absence-finding-does-not-name-its-match.md)'s class); a parsed-front-matter
surface (by design). No adopter's name, vocabulary or repository appears in this record.
