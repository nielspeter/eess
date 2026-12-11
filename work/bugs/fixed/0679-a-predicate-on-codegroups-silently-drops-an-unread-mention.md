# Bug 0679: a predicate on `codeGroups` silently drops an unread mention

## Status

- **State:** Fixed — 2026-12-09, in the native release: under `keepBackticks`, an unread mention's
  `codeGroups` is unknown, as its `inCode`, `link` and `span` are, so a predicate that reads it cannot judge the
  mention and the rule reports it as unread, whichever way it selects (eess-md-native's `mentions_rule.rs` marks
  the view, `packages/md/src/native-collect.ts` throws from the getter; the native-engine work's finding 6118).
  Reproduced 2026-12-02 on `main` at 001b6230 through the public eess-md entry.
- **Severity:** High — a false green: a rule that selects mentions by `codeGroups` passes over a mention
  it could not read, with no "cannot judge" finding, where the same rule selecting the opposite way
  reports it. The reading (`keepBackticks`, `codeGroups`, [plan 0647](../../plans/completed/0647-md-a-mention-reading-that-keeps-backticks.md)) is on `main` with a pending
  changeset, so the next release ships it.
- **Origin:** self-found · the architect and enforcement lenses of [proposal 033](../../proposals/033-md-a-mention-says-whether-it-is-struck-through.md)'s review (PR #353) (2026-12-02); reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

A mention eess-md cannot read (here, in a reference-style link's text) is shown to predicates through
`asSeen` (`packages/md/src/builders/mentions.ts` line 222 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/mentions_rule.rs`)), where `inCode`, `link` and `span` are getters that
throw, so a predicate reading them is undecided and the rule reports the mention as unread. `codeGroups`,
declared on `MdMentionMatch` (`packages/md/src/model/mentions.ts:29`) and inherited by the `MdMention`
predicates see, is optional and `asSeen` does not define it, so it reads
`undefined`: a predicate that requires a group in code decides the mention out, and the rule examines
nothing and passes.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs`:

```js
import { corpusFromText, mentions } from './packages/md/dist/index.js'
const c = corpusFromText({
  'docs/a.md': 'Ref [`ADR-0016`][r] link.\n\n[r]: x.md\n',
  'x.md': '# x\n',
})
const rule = (description, test) =>
  mentions(c, { pattern: /(?<n>ADR-\d{4})/g, keepBackticks: true })
    .that()
    .satisfy({ description, test })
    .should()
    .notExist()
    .rule({ id: 'p' })
    .violations()
console.log(rule('n not in code', (m) => !(m.codeGroups ?? []).includes('n')).map((v) => v.message))
console.log(rule('n in code', (m) => (m.codeGroups ?? []).includes('n')).map((v) => v.message))
```

The first rule reports `"ADR-0016" sits in a reference-style link's text, which this rule does not read,
so this rule cannot judge it`; the second prints `[]`.

## Root cause

`asSeen` lists the facts a predicate cannot know about an unread mention by name, and `codeGroups` was
added to `MdMention` after it without a getter there. Because the field is optional, the compiler does not
require one.

## Fix

Not designed. A getter that throws, as for `inCode`, makes the predicate undecided; making the field
required would make the compiler hold every such view to it.

## Verification

- [x] Red first, through `mentions()` from the public entry: a predicate selecting on `codeGroups` reports
      an unread mention as unread, in both directions. _Done:_ `packages/md/tests/builders/mentions-unread-code-groups.test.ts` (both directions report the
      unread mention; without `keepBackticks` the predicate decides it as before), red on the library before the fix;
      eess-md-native's `host::tests_stock_bugs::an_unread_mention_of_a_backtick_reading_says_its_code_groups_are_unknown`.
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none
