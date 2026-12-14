# Bug 0712: a Markdown file outside the corpus is read again for every resolveLink

## Status

- **State:** Fixed — 2026-12-14, on `bugs/after-1.0.1`: a held corpus keeps the reading of each
  Markdown file outside it that a fragment reached, by the file's stamp, and reads it again only when
  the stamp changed.
- **Severity:** High — no answer is wrong, but on an adopter's corpus check the rules took 9 s more
  than on 0.19.0, and the adopter keeps its upgrade parked until this is fixed.
- **Origin:** an adopter, on 1.0.1 (2026-12-14); the cause is in 1.0.0 too.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

`resolveLink` on a link whose target is a Markdown file outside the corpus (`kind: 'not-in-corpus'`),
with a fragment, as the adopter measured it (Apple Silicon, Node 24.14.0; 39 documents, 1,385 links,
1,175 of them to files outside the corpus):

| answer          | links | 0.19.0      | 1.0.1         |
| --------------- | ----- | ----------- | ------------- |
| `not-in-corpus` | 1,175 | 233 µs/call | 5,304 µs/call |
| `document`      | 209   | 3 µs/call   | 4 µs/call     |

A second pass over the same links cost the same on 1.0.1 (6,163 ms, then 6,032 ms); 0.19.0's went from
269 ms to 3 ms. The adopter's whole corpus check: 4.3 to 4.5 s on 0.19.0, 11.1 to 11.3 s on 1.0.1.

## Reproduction

A corpus of 40 documents with 1,678 links, 1,404 of them to 600 Markdown files of 37 kB outside its
roots, each with a fragment (`../sources/s7.md#heading-3`); the files' times of change set in the past.
`resolveLink(l, c)` over every link, twice, on this machine (Linux x64, Node 24):

| version  | pass 1   | pass 2   |
| -------- | -------- | -------- |
| 0.19.0   | 4,887 ms | 11 ms    |
| 1.0.1    | 3,879 ms | 2,155 ms |
| this fix | 969 ms   | 44 ms    |

Without fragments the same links cost 14 ms, then 2 ms, on 1.0.1: only a fragment reads the file.

## Root cause

A fragment on a Markdown file outside the corpus is judged against that file's anchors, so the
resolver reads and parses the file (`Corpus::unloaded_document`,
`native/crates/eess-md-native/src/resolve.rs`). It kept the reading for one request only, and the held
corpus kept the anchor sets of its loaded documents alone
([bug 0700](./0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md): "a file
read from disk may change"). Such an answer reads outside the corpus, so the host does not keep it
either
([bug 0698](./0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md):
it follows the file). Every call read, parsed and built the anchors of its target again: one 37 kB
file is about 1.5 ms. 0.19.0 read such a file once per corpus and kept it (`unloadedDocument`,
[bug 0575](./0575-a-fragment-the-link-check-cannot-judge-passes.md) in its source), and never read it again.

## Fix

The held corpus's `KeptAnchorSets` keeps each Markdown file outside the corpus that a resolution read:
its lines' lengths (what a line fragment reads; not its text) and what its anchors are made of
(`Outside`), by the file's `Stamp` when it was read: its length, its time of change and its inode, or,
for a text corpus, always the same. A call stamps the file (one `stat`) and reads it again only when the
stamp changed, dropping the anchor sets built of the old reading. A file changed less than two seconds
before it is stamped is not kept: a second change within the clock's grain would leave the stamp as it
was (git's "racily clean" entries; 2 s is FAT's grain). A non-Markdown file is read for each line
fragment, as 0.19.0 read it.

The answer still reads outside the corpus, so the host asks the engine for it at every call, as
[bug 0698](./0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md) decided: a changed file is seen. That request is what the second pass costs (31 µs a call here,
against 0.19.0's 8). Keeping the answer on the host as well, as 0.19.0 kept it, would freeze the file
for the corpus's life, which 1.0 does not:
[spike 0713](../../spikes/0713-should-a-file-outside-the-corpus-be-frozen-per-corpus.md) measured both freezes and
decided against them.

`judge_line` reads a text or the kept lengths through one trait (`Lines`); the anchor set of a kept file
is built and kept as a loaded document's is (`Corpus::anchor_set`).

## Verification

- [x] Red first, through `resolveLink`: `packages/md/tests/resolve-link-kept.test.ts` ·
      `it('a file whose stamp is as it was is not read again')` (a file rewritten at the same length,
      its time of change put back, still answers as first read; red with the keep removed, which is
      1.0.1's behavior).
- [x] A changed stamp is read again, and its anchor sets with it:
      `it('a file whose stamp changed is read again, its anchors with it')` (red with the stamp
      ignored, and red with the old sets not dropped).
- [x] A file changed less than two seconds ago is not kept:
      `it('a file changed less than two seconds ago is read again however it is stamped')` (red with
      the grain set to 0).
- [x] Each sabotage above made in the engine, built and run once: each turned its own test red, and no
      other.
- [x] Every answer as 1.0.1's: 3,366 answers (the reproduction's 1,678 links, two passes, with line
      fragments out of range by line and by column, and absent anchors) compared whole against npm's
      1.0.1.
- [x] eess-md's suite (1,279 tests) and eess-md-native's own tests.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
