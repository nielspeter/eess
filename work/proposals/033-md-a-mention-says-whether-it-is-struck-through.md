# Proposal 033 — md: a mention says whether it is struck through

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)
(its ask E) on 2026-12-02; not yet reviewed on its own. Sequenced after
[bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md), whose fix builds the
facts this one would sit beside.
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
(`packages/md/src/model/mentions.ts:28`) and nothing for a `delete` node.

## Proposed API

`MdMention.inStrikethrough: boolean`, named to match `inCode`, with a predicate beside the ones
[bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md) adds. [Proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s
review recommends a single record of the inline marks a match touches rather than a third separate
boolean; that is a design choice for 0571's fix, which this proposal follows rather than forces.

## Alternatives considered

- **Leave it to caller code over `doc.root`.** What the adopter does today; it means re-walking the tree
  for every rule, and `doc.root` becomes deep-frozen on `main`, so callers can read it but not annotate
  it.

## Acceptance criteria

- A mention wholly struck through is selected by the predicate, and a live one is not.
- A mention partly struck (`~~ADR~~-0004`) has a stated reading. "Any part struck" widens an exclusion
  in the fail-open direction, so the default must not quietly drop a partly live reference; the review
  holds the meaning to be the caller's, not the markup's.
- A mention eess-md could not read is seen by predicates through `asSeen`, where `link` and `inCode` are
  already unknowable (`packages/md/src/builders/mentions.ts:222`); there the mark is unknown too, not
  `false` ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
- Non-vacuity: a fixture-tier row with a sabotage that drops the `delete` reading; tier 1 for the fact.
  What a strikethrough means (answered, withdrawn) is tier 4 and the caller's.

## Open questions

1. The partly struck reading: struck, live, or reported as undecided.

## Scope

In: one fact on a mention. Out: reading strikethrough anywhere else (rows, links), and any meaning
given to it. This repository has no gate that reads strikethrough today, so no dogfooding is claimed.
