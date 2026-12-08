# Plan 0684: md: a mention says whether it is struck through

## Status

- **State:** Draft — sequenced after [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md).
  This plan's Status records the shape of a mention's inline-mark facts that the proposal's review asked to
  be decided once, before 0571 is built (below); 0571's fix builds on it or amends it here, and 0571's
  note points to this plan.
- **Implements:** [proposal 033](../proposals/033-md-a-mention-says-whether-it-is-struck-through.md)
- **Priority:** Low — no false green by eess-md's own reading; a struck reference is matched as written.
  This repository's boards strike about 200 record links (202 links in 205 struck spans in `BUGS.md` and
  `ROADMAP.md`, counted 2026-12-02 by PR #353's method review), so a consumer exists here.
- **Effort:** Small. An eess-md **Breaking** minor, released with [bug 0571](../bugs/0571-a-mention-cannot-be-selected-by-how-it-is-written.md)'s
  facts so adopters migrate once.
- **Created:** 2026-12-02
- **Accepted:** by the coordinator on the maintainer's delegation, 2026-12-02 ("you decide"), on a
  unanimous review; recorded so it can be overruled.
- **Decided on the review, each overrulable:**
  - The fact has three values, `none`, `part` and `whole`, and is a **required** member of
    `MdMentionMatch`, `MdMentionRef` and `MdMention`, so the compiler holds `asSeen` and
    `collectMentions` to it. That is why the release is Breaking for callers who construct one.
  - The predicate, `areInStrikethrough()`, is true on `whole`, false on `none`, and undecided
    ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)) on `part`: the only
    reading that fails closed whether the predicate excludes or selects. `asSeen` throws for it.
- **Chosen by the coordinator** (the review left these open, or recommended otherwise), each overrulable:
  - The reading is the parser's GFM `delete` node, as GitHub renders it, single tilde included. The
    product lens recommended `~~` only, because markdown-it (under VitePress) does not strike single
    tildes; chosen against that so that eess-md reads one strikethrough, the one its own parser and GitHub
    produce. The docs name markdown-it's narrower reading as a difference.
  - `<del>`, `<s>` and `<strike>` make no `delete` node; a mention inside one is undecided rather than read
    as not struck (the review offered reading them as `<a>` is read, or undecided).
  - Separate members, not one record of marks: `inCode` is published and stays, so a record of marks beside
    it would be a second word for one fact (the product lens's point; [proposal 029](../proposals/029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review had suggested
    one record).

## Problem

A rule over `mentions()` matches a struck-through reference like a live one, and nothing on the mention
records the strikethrough, so a rule cannot leave crossed-out references out, or select only them.

## Phases

1. **The fact**, marked per text segment in the phrasing walk and carried onto the mention, including a
   struck link's title run.
2. **The predicate**, its docs, and an `examples/md` test that pairs excluding struck mentions with a
   check that a struck reference names a record in a terminal state.

## Files changed

- `packages/md/src/model/phrasing.ts`, `packages/md/src/model/mentions.ts`,
  `packages/md/src/builders/mentions.ts`, `packages/md/src/predicates/` (the predicate)
- `packages/md/tests/builders/` (mentions), `examples/md/` (one example)
- `docs/markdown.md` (the mention fields), `packages/md/README.md`, a changeset for `@nielspeter/eess-md`
  (Breaking minor, with a migration line)

## Test inventory

- a wholly struck mention is selected and a live one is not;
- `~~ADR~~-0004` is undecided, reported under both `satisfy(areInStrikethrough())` and its `not()`;
- `~x~` reads as struck; `~~~x~~~` and an escaped `\~~x~~` are each pinned to the parser's reading,
  and that reading is written into the docs;
- a mention in `<del>` is undecided;
- an unread mention is reported unread by a rule selecting on the fact;
- a struck link's title mention is struck.

Non-vacuity, where the risk is: sabotages that read `part` as `whole`, `part` as `none`, the fact always
`whole`, `asSeen` returning `none`, and the strike not carried into a struck link's title, each turning its
fixture green.

## Out of scope

Strikethrough read anywhere but mentions; any meaning given to it (answered, withdrawn), which is the
caller's. The `⏳ Waiting for` idiom that motivated it stays out of shipped docs and examples.

## Progress

- [ ] Phase 1: the fact.
- [ ] Phase 2: the predicate, docs and the example.
