# Proposal 029 — md and kernel: six blocks an adopter's record checks wrote by hand

**State:** Draft — filed 2026-12-02 from an adopter's list, at the maintainer's request; surveyed and measured on `main` at 5c520d15; reviewed 2026-12-02 (Split and sequence) and split: its asks went to [proposal 030](./030-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md), [proposal 031](./031-md-a-documents-sections-come-in-order-and-once.md), [proposal 032](./032-md-a-table-cell-keeps-its-links-and-its-label.md), [proposal 033](./033-md-a-mention-says-whether-it-is-struck-through.md) and [bug 0677](../bugs/0677-an-ambiguous-correspondence-finding-names-none-of-the-matches.md) (see Split).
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

> **Corrected in review, 2026-12-02:** "the MADR header" is not verified. The product lens could not confirm that MADR writes its header as a table, and this repository's own MADR fixture uses a `## Status` section; read B as "a two-column label/value table", one adopter's convention, until a source says otherwise.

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
  `'bold' | 'heading' | 'bold-line' | 'plain'` (`packages/md/src/model/fields.ts:14`). The first
  field sits in the table's header row, so a `rows()` reading has to bend its column patterns around
  it, and the value's links are flattened.
- **C.** A link in a table cell is examined by `links()` (`examined=1`), and nothing on it says which
  row or column it is in; `MdRow` keeps only flattened text ("Cell text is flattened (bold/links
  become plain text)", `packages/md/README.md:128`). Joining a link to its row by line, through
  `doc.tables[].rowLines`, works for a row and cannot give the column.
- **D.** `https://github.com/<owner>/<repo>/blob/main/adr/0001-x.md` resolves as
  `{ kind: 'external' }`, decided before anything else is read
  (`packages/md/src/model/resolve-link.ts` line 419 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/resolve.rs`)). Rewritten by the caller to `/adr/0001-x.md`, it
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
| `areInCode()` on mentions                                            | **Owned**, [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md); `m.inCode` exists (`packages/md/src/model/mentions.ts:21`).                                                                                                                                                                                     |
| A mention that is a whole code span                                  | **Built, unreleased**: `keepBackticks` and `codeGroups`, [plan 0647](../plans/completed/0647-md-a-mention-reading-that-keeps-backticks.md).                                                                                                                                                                                               |
| `diagram()` over a class diagram in a Markdown fence, found in place | **Owned**, [proposal 006](./006-mermaid-beyond-classdiagram.md) ask A2, [plan 0213](../plans/0213-diagram-provenance-for-fence-callers.md) (Draft, blocked on [bug 0211](../bugs/0211-diagram-sniffs-its-input-and-reads-arbitrary-files.md)). Measured: `diagram(block.value)` parses and a rule runs, its finding at `<inline>` line 3. |
| An eess-md-only rules file from a CLI                                | **Exists**, with eess-ts installed: `eess-ts check rules.mjs` runs it with no tsconfig (measured, 88 ms).                                                                                                                                                                                                                                 |

> **Corrected in review, 2026-12-02:** the last row is wrong. eess-md ships no `bin`, so needing eess-ts is a second install, not "exists"; [bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md) (eess-md alone has no run-level services) owns it. Found by the product lens.

The six asks, against what is there:

- **A** is [proposal 017](./017-md-blocks-to-check-a-documents-shape.md)'s block 15, "sections in a
  given order", which that proposal holds. Its disposition row says "all of 15 stay Held" and does not
  state what would unhold it, which this lane's own rule calls "a defect in the disposition". This
  proposal carries the demand; where block 15 is then decided is for the review.

> **Corrected in review, 2026-12-02:** overstated. [Proposal 017](./017-md-blocks-to-check-a-documents-shape.md) does give a reason, its decision 7: "Blocks no adopter wants (… 15, which none mentioned) stay in the proposal". An adopter now asks, which is that condition met; the row is not a defect. Found by the architect lens.

- **B** and **C** are genuinely new. `fields()` reads four forms and no table; `rows()` reads a table
  by column names and keeps no links. [Plan 0468](../plans/completed/0468-fields-read-a-labelled-value-in-the-callers-forms.md) records that a label in a table "cell is neither read nor reported".
- **D** is genuinely new as an option; the rewrite exists only as caller code in an example.
- **E** is new, and would sit beside [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s `escaped` fact on `MdMention`.
- **F** is new. Nothing in it is Markdown: the selections are predicates, so it belongs in the kernel.

> **Corrected in review, 2026-12-02:** false, and the duplication this lane's survey exists to catch. The kernel's `correspondence()` with `beComplete({ direction: 'left-to-right' })` already says "claimed by exactly one", linear in the selections: on this proposal's own fixture it reports `document "other/z.md" has no matching claim` and `document "guides/how-to/y.md" matches multiple claims`, examined 3 (`packages/core/src/correspondence.ts` lines 226-247 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/host_rule.rs`), measured by the architect lens and re-run by the coordinator). [Proposal 017](./017-md-blocks-to-check-a-documents-shape.md) had noted it. What is missing is a finding that names the claimers, and a report of a selection that claims nothing.

**Related, not an ask.** Finding A's and F's absence findings name a line, never the element
(`docs/a.md:11 should not exist`, from `atLine`, `packages/md/src/builders/sections.ts` lines 47-49 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/sections_rule.rs`)). That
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

> **Corrected in review, 2026-12-02:** two of the three dogfooding claims do not hold. This repository has no ADR template (`kit/templates` holds bug and plan templates), and its ADRs follow two structures; and no gate reads strikethrough, so `MdMention.struck` could not reach the struck board rows, which are read through `rows()` and `links()`. F's claim holds (`scripts/lib/lane-claims.mjs`). Found by the enforcement lens.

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

> **Corrected in review, 2026-12-02:** wrong. B and C share a root cause (the table model flattens each cell), and E is [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s mechanism. Found by the architect lens.

## Scope

In: the six asks above. Out: the five items the survey answered (they are answered or owned
elsewhere); the line-only absence finding (a defect, [bug 0590](../bugs/0590-a-mention-absence-finding-does-not-name-its-match.md)'s class); a parsed-front-matter
surface (by design). No adopter's name, vocabulary or repository appears in this record.

## Review — 2026-12-02

**Ruling: Split and sequence**

Reviewed by the architect, product and enforcement lenses, each re-surveying rather than trusting the
survey above, which the proposal's own author wrote. Full reviews are kept outside the repository. All
six measured claims under Evidence reproduced, and every cited line pointer resolved. The asks are
real, but they are not one shippable thing, one duplicates the kernel, and the acceptance criteria let
two of them pass green when misconfigured. The corrections the review found in this record are
annotated above where they stand.

**Survey.** F already exists as `correspondence()` (above). "At most once" in A is the kernel's
`beUniqueBy` (`packages/core/src/unique-by.ts`), not yet wired onto `sections()`; "no other section" is
an absence rule the proposal measured itself. B, C, D and E are genuinely new. The CLI row is owned by
[bug 0537](../bugs/0537-eess-md-alone-has-no-run-level-services.md).

**Placement.** A to E in eess-md. F, as asked, does not go into the kernel: the kernel already has the
join. Its two real gaps are defects in existing code, not a new condition.

**Critical.**

1. **F duplicates `correspondence()`.** Building a condition for it adds a second "exactly one" engine
   beside the kernel's join; the free-function shape `claimedOnce(builder, …)` is also a verdict
   function outside the terminal, which [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) §2 rejects.
2. **A cannot fail when its names are wrong.** A missing section is handed to `haveSection`, so a
   document holding none of the named sections passes, and the promised zero-examined finding cannot
   happen: the unit is documents. `haveSectionsInOrder(['Contex', 'Decison'])` over this repository's
   ADRs would be green. A dead name and a near-miss name must be this rule's own findings.
3. **D's dead-prefix guard is modelled on a warning.** An exclusion that matches nothing is a stderr
   line (`packages/core/src/execute-rule.ts` lines 86-93 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/terminal.rs`)), not a finding. With a mistyped prefix every
   hosted URL stays `external`, and `links().that().areInternal().should().resolve()` passes,
   measured: 2 links examined, 0 findings. It must be a failing finding no filter suppresses.

> **Corrected in review, 2026-12-02:** 2 examined is `links(c).should().resolve()`; with `.areInternal()` it is 1 examined, 0 findings ([proposal 030](./030-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md)'s review).

**Important.**

- **D is in the wrong layer.** Whether a link is external is decided on the link model, before
  `areInternal()` filters, so an option on the resolver alone leaves the documented rule blind to
  hosted URLs. The prefix must end on a path boundary, and case, `http`, `/tree/`, raw hosts,
  `?plain=1#L3` and a ref containing a slash each need a stated reading. "A file that exists passes"
  stands the working tree in for a hosted fact, honest only for the default branch.
- **B and C share one root cause** (the table model flattens cells) and should share one per-cell
  model. C as a link-side column (beside `areInSection()`) is additive; `MdRow.cells[i].links` changes
  a published type and is a break.
- **B must report a table label it does not read.** Today it reads `no Status field … carries no
wrapped label`, which sends the author to add a second field: the unread-label scan needs a colon.
  The form and the region are separate axes, so `'table'` should not mean "at the header". Whether
  `table` joins the structured forms decides whether this is **Breaking**. B is the weakest ask.
- **A should be two primitives on `sections()`,** `beUniqueBy` wired on and an order predicate, not a
  compound `docs()` condition with a `closed` flag that composes with nothing. A `have…` name on
  `docs()` reads as a presence check, which this is not. At most once at depth 3 would red legitimate
  repeated headings in this corpus; depth 2 has none.
- **E is [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s mechanism**
  and belongs with it, as one record of the inline marks a match touches. "Any part struck" widens an
  exclusion in the fail-open direction, and `~~ADR~~-0004`'s meaning is the caller's, not the
  markup's. A mention read without the parser must report the mark as unknown, not `false`.
- **[ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) applies to C, D, E and F, not only D's commit ref:** a cell past the header, a duplicate or
  empty header, a ref that is not the working tree, a selection predicate that cannot judge.
- **Non-vacuity is promised, not specified.** B, C, D and E have no gate to drive, so each needs its
  tier, its home (`check:examples` is the precedent) and its sabotage; only A names one, and backwards.

**Minor.** Name the tier per ask (D is Tier 1 standing in for Tier 3; E's "withdrawn" is Tier 4 and the
caller's). C's example column is an adopter's vocabulary. Name each package's release: all additive
eess-md minors except C's `MdRow` option, and B widens an output union. `inStrikethrough` matches
`inCode` better than `struck`. D's evidence undercounts: `scripts/check-corpus.mjs` writes the same
rewrite by hand, and this repository's docs hold own-repository URLs nothing checks. The probes behind
Evidence are not recorded.

**Praise.** A break class for every ask; the survey closed eight of the adopter's eleven items by
measurement; the line-only absence finding sent to [bug 0590](../bugs/0590-a-mention-absence-finding-does-not-name-its-match.md) rather than folded in; F's dogfooding
claim is true; no adopter named.

### Disposition, per ask

| Ask                         | Disposition            | Condition or reason                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------------- | ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **A** — sections in order   | **Accepted, reshaped** | Reshaped to two `sections()` primitives (`beUniqueBy` wired on; an order predicate). Unholds when the maintainer decides its home (here or [proposal 017](./017-md-blocks-to-check-a-documents-shape.md)'s block 15) and the criteria make a dead or near-miss name this rule's own finding. 2026-12-02: [plan 0683](../plans/0683-md-a-documents-sections-come-in-order-and-once.md) owns it. |
| **B** — table label fields  | **Held**               | Unholds with C's per-cell model, a source for the "MADR" label or its removal, an unread-table-label finding, and a decision on whether it is Breaking.                                                                                                                                                                                                                                        |
| **C** — links in a cell     | **Held**               | Unholds with B's per-cell model, the link-side (additive) shape chosen, and the [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) cases for headerless, duplicate and excess cells stated.                                                                                                                                                                           |
| **D** — hosted own URLs     | **Accepted, reshaped** | Unholds when the mapping moves to where `external` is decided, a dead prefix is a failing unsuppressable finding, and open question 4 is decided (option 3 would amend [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)). 2026-12-02: [plan 0682](../plans/0682-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md) owns it.                               |
| **E** — struck-through text | **Accepted, reshaped** | Unholds inside [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s fix, with the partial-strike reading decided. 2026-12-02: [plan 0684](../plans/0684-md-a-mention-says-whether-it-is-struck-through.md) owns it. Not inside [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s fix: sequenced after it.                             |
| **F** — claimed once        | **Rejected**           | Not as asked: `correspondence()` already expresses it. Its two real gaps are defects to record as bugs: the ambiguous finding names no claimer, and a selection that claims nothing, shadowed by another, is silent (measured: the recipe stays green with `guides/how-too/**`).                                                                                                               |

The open questions above stay the maintainer's; none is settled here.

> **Corrected after the review, 2026-12-02:** the F row's second gap is not a defect. A selection whose
> glob names nothing on disk stays green on an absence rule by design: [bug 0355](../bugs/fixed/0355-a-cardinality-rule-cannot-tell-none-exist-from-my-selector-broke.md)'s ruling
> ("A holding ratchet and a broken selector are _identical_ from the glob and the path") is cited in
> the code that decides it (`packages/md/src/model/selector-fault.ts`). Measured on `main`: the same
> mistyped folder alone, inside `or()` and inside `and()` all pass with nothing reported. The
> enforcement lens's advice to file it as a bug collides with that ruling; it is not filed. The first
> gap is [bug 0677](../bugs/0677-an-ambiguous-correspondence-finding-names-none-of-the-matches.md).

## Split, 2026-12-02

Per this ruling, each ask now has its own home, and each new proposal is reviewed on its own:

| Ask | Successor                                                                                                                                                              |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A   | [proposal 031](./031-md-a-documents-sections-come-in-order-and-once.md), reshaped to two `sections()` primitives                                                       |
| B   | [proposal 032](./032-md-a-table-cell-keeps-its-links-and-its-label.md), with C: one per-cell model                                                                     |
| C   | [proposal 032](./032-md-a-table-cell-keeps-its-links-and-its-label.md)                                                                                                 |
| D   | [proposal 030](./030-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md)                                                                                      |
| E   | [proposal 033](./033-md-a-mention-says-whether-it-is-struck-through.md), sequenced after [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md) |
| F   | none as asked; its one defect is [bug 0677](../bugs/0677-an-ambiguous-correspondence-finding-names-none-of-the-matches.md)                                             |
