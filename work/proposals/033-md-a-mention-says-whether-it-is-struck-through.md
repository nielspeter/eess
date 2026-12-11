# Proposal 033 — md: a mention says whether it is struck through

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md) (its ask E) on 2026-12-02; reviewed the same day (Ship with changes); [plan 0684](../plans/0684-md-a-mention-says-whether-it-is-struck-through.md) implements it.
**Priority:** Low — no false green by eess-md's own reading: a struck-through mention is matched, as
written. A caller who means "a crossed-out reference is no longer live" cannot say so.
**Origin:** inbound · consuming project, 2026-12-02 (through [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)).
**Affects:** `@nielspeter/eess-md` (`MdMention`, its predicates).

## Problem

Authors strike text through to mark it answered or withdrawn (`~~⏳ Waiting for ADR-0012~~`). A
`mentions()` rule matches the struck reference like a live one, and nothing on the mention records
the strikethrough, so a rule cannot leave crossed-out references out, or select only them.

## Evidence

Measured 2026-12-02 on `main` with `corpusFromText`, on
`See ~~ADR-0003~~ and ~~ADR~~-0004.`: `mentions()` matches `ADR-0003` and `ADR-0004`, the second joined
across the strikethrough, as phrasing runs are joined across emphasis. `MdMention` carries `inCode`
(`packages/md/src/model/mentions.ts:21`) and nothing for a `delete` node.

## Proposed API

`MdMention.inStrikethrough: boolean`, named to match `inCode`, with a predicate beside the ones
[bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md) adds. [Proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s
review recommends a single record of the inline marks a match touches rather than a third separate
boolean; that is a design choice for 0571's fix, which this proposal follows rather than forces.

## Alternatives considered

- **Leave it to caller code over `doc.root`.** What the adopter does today; it means re-walking the tree
  for every rule, and `doc.root` becomes deep-frozen on `main`, so callers can read it but not annotate
  it.

> **Corrected in review, 2026-12-02:** this undersells the alternative: an eight-line predicate over `m.span` and the `delete` positions already selects wholly struck mentions, and only reads the frozen tree (see the Review).

## Acceptance criteria

- A mention wholly struck through is selected by the predicate, and a live one is not.
- A mention partly struck (`~~ADR~~-0004`) has a stated reading. "Any part struck" widens an exclusion
  in the fail-open direction, so the default must not quietly drop a partly live reference; the review
  holds the meaning to be the caller's, not the markup's.
- A mention eess-md could not read is seen by predicates through `asSeen`, where `link` and `inCode` are
  already unknowable (`packages/md/src/builders/mentions.ts` line 222 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/mentions_rule.rs`)); there the mark is unknown too, not
  `false` ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
- Non-vacuity: a fixture-tier row with a sabotage that drops the `delete` reading; tier 1 for the fact.
  What a strikethrough means (answered, withdrawn) is tier 4 and the caller's.

## Open questions

1. The partly struck reading: struck, live, or reported as undecided.

## Scope

In: one fact on a mention. Out: reading strikethrough anywhere else (rows, links), and any meaning
given to it. This repository has no gate that reads strikethrough today, so no dogfooding is claimed.

> **Corrected in review, 2026-12-02:** true of gates, but this repository's boards strike about 200 record links, all into done folders: a ready consumer (see the Review).

## Review — 2026-12-02

**Ruling: Ship with changes**

Reviewed by the architect, product and enforcement lenses; all three recommend this ruling, and
sequencing after [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md) rather than folding into it. It passes as a Tier-1 fact: strikethrough is GFM
and the parser already produces a `delete` node. It is a ledger habit rather than a public standard
(measured: 26 of 1,530 Markdown files here use it, mostly boards; 7 of 1,102 in dependencies), but this
repository's boards strike 186 record links, so a consumer exists here.

**Corrections to this record.**

- "Leave it to caller code over `doc.root`" undersells the alternative: an eight-line predicate over
  `m.span` and the `delete` positions already selects wholly struck mentions, reports an unread one as
  cannot-judge (`asSeen`'s `span` throws), and only reads the tree, so the frozen root is no objection.
  What the fact adds is a shipped answer for absent spans and partial strikes, and one walk instead of one
  per mention.
- "This repository has no gate that reads strikethrough today, so no dogfooding is claimed" is true, but
  the boards' 186 struck record links, all into done folders, and [bug 0197](../bugs/0197-nothing-binds-a-board-status-to-the-records-state.md) are a ready consumer.
- [Proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s E row still says it
  "unholds inside [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s fix", which the split changed to "sequenced after".

**Critical.**

1. **A yes/no field fails open one way or the other.** Measured on `~~ADR~~-0004`: "any part struck" (how
   `inCode` reads) drops it under `not(struck)`; "wholly struck" drops it under `satisfy(struck)`, the
   selecting use line 13 promises. Only an undecided reading ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)) reports it in both directions. The
   fact is three-valued (none / part / whole) and the predicate is undecided on a partial strike by
   default; the cost is near zero, with no partial strikes here.

**Important.**

- **Decide the mark shape once, before [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md) is built:** one record vs separate booleans, the partial
  reading, HTML forms, predicate names (`areInStrikethrough()`, beside 0571's likely `areInCode()`, per
  [ADR-023](../../adr/023-a-predicate-and-a-condition-that-share-a-word.md)). Whatever shape is chosen, the published `inCode` stays.
- **Which reading of tildes:** eess-md's parser strikes single tildes (`~x~`, and the span inside
  `2~3 days … 4~5`); markdown-it, under this repository's VitePress docs, strikes neither. State it and
  pin it; the product lens recommends `~~` only.
- **HTML strikethrough** (`<del>`, `<s>`, `<strike>`) makes no `delete` node, so it reads "not struck":
  read it as the walk reads `<a>`, or report it undecided; `<code>` has the same blind spot for `inCode`.
- **A required member, so the compiler enforces `asSeen`:** an optional fact missing from `asSeen` reads
  `undefined` and silently decides an unread mention out. That makes it **Breaking** for callers who build
  `MdMentionMatch`/`MdMentionRef`/`MdMention` (eess-md 0.12.0 shipped the same as Breaking); release it
  with 0571's `escaped`, so adopters migrate once.
- **Non-vacuity on the partial reading,** where the risk is: sabotages that read a partial strike as
  whole and as none, the fact made always true, `asSeen` returning `false`, the strike not carried into a
  struck link's title; rows in `packages/md/tests/builders/` and an `examples/md` test pairing the
  exclusion with a check that a struck "waiting for" names a record in a terminal state.

**Minor.** Mark per text segment, not per line; single-tilde, `~~~`, spaced, escaped and code-inside
forms each stated; cite [bugs 0197](../bugs/0197-nothing-binds-a-board-status-to-the-records-state.md) and 0244 as consumers; keep the `⏳ Waiting for` idiom out of shipped
docs; record the Evidence probes.

**Praise.** Its own proposal rather than widening 0571; the fail-open risk of "any part" named; the
`asSeen` path seen; no adopter named.
