# [Bug 0703](./0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md): eess-ts sends a node's whole file with every call about it

## Status

- **State:** Fixed — 2026-12-14, on `fix/0703-eess-ts-held-files`: each engine handle keeps the files
  the calls about their nodes name, by the host's number and version of each, with what the engine
  reads of them; a file's text crosses once per handle and version. `extractCallbacks` is left as it
  was (below).
- **Severity:** High — six functions an adopter calls per node cost in proportion to the node's file,
  not the node: up to about 2,900 times eess-ts 0.16.0 in a large file.
- **Origin:** self-found · [spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md), cause 2.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

`getElementName(node)` on this repository's `packages/ts/src`, 300 calls on one node, this branch's
build against eess-ts 0.16.0:

| the node's file    | 0.16.0, µs a call | this branch, µs a call |
| ------------------ | ----------------: | ---------------------: |
| 586 characters     |               0.5 |                   24.2 |
| 137,056 characters |               0.6 |                1,735.4 |

[Spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md) measured the same shape for `createViolation`, `cyclomaticComplexity`,
`linesOfCode` and `extractCallbacks` (the last sends the text twice).

## Reproduction

```js
import { project, getElementName } from '@nielspeter/eess-ts'
const p = project('packages/ts/tsconfig.json')
const files = p.getSourceFiles().filter((f) => f.getFunctions().length > 0)
files.sort((a, b) => a.getFullText().length - b.getFullText().length)
for (const f of [files[0], files.at(-1)]) {
  const n = f.getFunctions()[0]
  const t = process.hrtime.bigint()
  for (let i = 0; i < 300; i++) getElementName(n)
  console.log(f.getFullText().length, Number(process.hrtime.bigint() - t) / 1e3 / 300, 'µs a call')
}
```

## Root cause

`nodeArg` (`packages/ts/src/native-call.ts`) writes a node as `{ $node: { file, text, kind, start,
end } }`, `text` being the node's whole file (`getFullText()`), and the engine reads that text again for
every call. Six call sites send a single node this way: `getElementName` and `createViolation`
(`packages/ts/src/core/violation.ts`), `extractCallbacks` (`helpers/callback-extractor.ts`),
`cyclomaticComplexity` and `linesOfCode` (`helpers/complexity.ts`), and the smells' fingerprint
(`smells/fingerprint.ts`). eess-ts already answers other per-node questions once per file and keeps
the answer with the file while its text is unchanged (`askedOfFile`, finding 5320; in batches over the
project, finding 5705), and
[ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 sends
the engine's walk of each file to the host once per handle; these six were left sending it per node.

## Fix

Designed and prototyped by [spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md),
built from the prototype's design, not its diff:

- **The host names a file by its version** (`nativeTsCallOn`, `packages/ts/src/native-call.ts`). Each
  ts-morph source file object gets a number, and a version that rises when its `getFullText()` or its
  `getFilePath()` changes (an edit in memory; a move, which keeps the object and its text but changes
  how the engine parses it, by its extension); the `$node` of the five calls names its file
  `"held": {"realm", "id", "version"}`, the realm a UUID of the module (two copies of eess-ts in one
  process share the library's handles, and each numbers its files from one). The text crosses beside
  the request (`{"$text": 0}`, finding 5725) the first time a handle is asked about that version, and
  not after. A handle that does not keep the version answers `{"heldMissing": […]}` and the host asks
  again with the text; missing again is thrown as a `NativeHostError`, never read as a value. A
  handle that faulted or was dropped is replaced by a new object, which is sent the file afresh.
  Whether the text is well formed is read once a version (a walk of the text: per call, it alone cost
  50 µs in a 137 kB file). A text holding half of a surrogate pair alone, which cannot cross beside a
  request, is sent with every call, and the five functions refuse it by name, as 1.0.1 did.
- **The engine keeps the files a handle is sent** (`HeldFiles`,
  `native/crates/eess-ts-native/src/called/files.rs`, in the seam's eess-ts state,
  `native/crates/eess-seam/src/ts.rs`), a later version of a file replacing the one kept; a version sent again with another path or
  text, or a node of another path naming a kept version, is refused, never answered from either.
  Each reading
  of a kept file is made the first time a call reads it and kept beside its text: its walk and the
  index of its nodes by span and kind, the reader's facts, a table of names per kind of node
  (`element_at::name_table`, one parse for every node of that kind), and its offsets (each character
  of more than one byte and each line break, so a UTF-16 offset converts by a search, and the code
  frame reads only the lines it frames: `code_frame::generate_code_frame_in`, in the kernel crate). A
  file sent with its call (`extractCallbacks`, the collectors) is read as before, its offsets walked
  from its start. `clear()` drops the store with the rest of the handle's state.
- **The bound.** A file is weighed at what its readings hold once all are made (`weight_of`): 40
  bytes a byte of its text and path, and 5 kB whatever its size, measured
  (`native/crates/eess-ts-native/examples/held_file_memory.rs`: 40.1 bytes of RSS held a byte of
  text over eess's packages' sources and tests, 5.97 MB, less 2.2 that reading alone leaves the
  allocator holding; 33.9 and 6.7 over eess-ts's sources; 6.8 kB a file over 20,000 files of one line,
  4.4 kB more than the bytes weigh). A handle keeps at most `HELD_FILES_AT_MOST`, 128 MB
  (`native/crates/eess-seam/src/lib.rs`), trimmed after every call, whatever it answers, by
  `Arrivals::trim_grown`, the earliest-sent going first and never the one the call sent; a call that
  replaced a version trims by a whole walk, since the map then did not only grow.
- **The schema** names the request (`eess-ts-call`, `eess-ts-call-node`: a node's `text` or `held`,
  in `native/conformance/eess-plan-1.schema.json`,
  [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  clause 3): eess-ts's `call` op had no definition there before. The seam's schema test judges five
  such requests and refuses three malformed ones; its validator reads `anyOf` now.

`extractCallbacks` is left as it was: it parses the file again with oxc, whose tree borrows its
allocator, and keeping it needs a new crate, `unsafe`, or a table of every call's callbacks per file;
a decision of its own ([spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md),
recommendation 3). It still sends its file with every call, at the cost it had.

Measured on `packages/ts/src` as of v1.0.1 (the smallest file with a function, 586 characters, and
the largest, 137,056), 300 calls on one node after a warm call, three runs each, back to back, eess-ts
0.16.0, 1.0.1 (the release before this fix) and this branch, µs a call (machine load 3 to 6):

| function               | 586: 0.16.0 | 1.0.1 | this branch | 137,056: 0.16.0 |       1.0.1 | this branch |
| ---------------------- | ----------: | ----: | ----------: | --------------: | ----------: | ----------: |
| `getElementName`       |         0.6 | 24–27 |          22 |             0.4 | 2,268–2,303 |       19–21 |
| `createViolation`      |         6.5 | 29–32 |       27–28 |         143–177 | 2,127–2,564 |       24–27 |
| `cyclomaticComplexity` |       21–23 | 29–33 |          20 |           15–18 | 6,131–7,547 |       18–29 |
| `linesOfCode`          |         4.2 | 27–30 |          19 |           2.5–3 | 4,152–5,292 |       17–22 |
| `buildFingerprint`     |       18–21 | 40–44 |       31–32 |           13–31 | 5,993–7,374 |       27–56 |
| `extractCallbacks`     |       27–28 | 19–21 |       18–22 |           15–33 | 1,480–1,879 | 1,559–1,755 |

A call now costs what its node does, flat in its file's size: 80 to 400 times less than 1.0.1 in the
large file. It is still 20 to 30 µs where 0.16.0 answered some in under 1 µs from ts-morph's own
tree: the request's way to the engine and back, which this fix does not change. Every answer of the
six functions on `packages/ts/src` (72,363) took 5.7 to 12.6 s, where 1.0.1 took 298 s (machine
load 10 to 12; that run is not timed against the others).

## Verification

- [x] Red first, through `@nielspeter/eess-ts`'s entry, on a count: `packages/ts/tests/native-held-files.test.ts`
      run against 1.0.1's host and engine failed 12 of 13 (the characters a call sends for a node in
      a 204 kB file were 204,000 more than in a small one; a second call on a file sent its text
      again; a cleared or dropped handle was sent five texts, not one); the edit test passed there,
      as it guards the version. Green on the fix (18 of 18, with a comparison of every node of a file
      of wide characters, sent each call against kept).
- [x] The engine parses a file once a reading per handle and version, on a per-handle counter
      (`HeldFiles::parses`): `called::files::tests::a_file_is_parsed_once_a_reading_however_many_calls_read_it`
      (three parses over fifteen calls, one more for a new version); red with the name table not kept.
- [x] Every answer of the five functions, and of `extractCallbacks`, equal to 1.0.1's on every
      relevant node of `packages/ts/src` (133 files; 22,868 `getElementName` and `createViolation`,
      8,513 `cyclomaticComplexity` and `linesOfCode`, 4,031 `buildFingerprint`, 5,570
      `extractCallbacks`): 72,363 of 72,363, compared whole as JSON, by a script run once and not
      kept (its durable counterparts are the suite's tests below and the fixture values of
      `helpers/complexity.test.ts`, `conditions/structural.test.ts` and `smells/fingerprint.test.ts`,
      which call the public functions). The readings kept answer as the
      ones made per call: `the_offsets_found_once_are_the_walks` (every offset of texts with wide
      characters and surrogate pairs), `a_name_and_a_place_read_once_are_the_ones_read_each_time`,
      `code_frame::tests::a_frame_by_line_breaks_is_the_frame_by_split`.
- [x] A file edited in memory is sent again and answered on its new text; a file moved in memory is
      answered at its new path, as the file sent with each call is (a `.tsx` that does not parse is
      refused, not answered as the `.ts` it was); a handle cleared answers `heldMissing` and is sent
      the file again; a handle dropped (`resetProjectCache`) is sent it with its first call, no round
      trip; another handle keeps its own (`native/crates/eess-seam/tests/seam/held_files.rs`); two
      copies of the module, each numbering its files from one, are each answered on their own file; a
      lone-surrogate text is sent with every call and refused as the inline path refuses it; a handle
      that says twice it does not keep a file is thrown at, never read.
- [x] The bound: each file weighed by what its readings hold, measured (above); it evicts the
      earliest-sent and an evicted file is answered after a resend (`the_bound_lets_the_earliest_files_go`,
      `a_handle_lets_the_earliest_files_go_past_its_bound_and_is_sent_them_again`, which sends past
      `HELD_FILES_AT_MOST` through the seam).
- [x] Each guard sabotaged by hand once and seen red: the host not resending on `heldMissing` and the
      host ignoring `heldMissing` (each red `sends a file again to a handle that no longer keeps it`);
      no version bump on an edit (red `answers a file edited in memory on its new text`); the text
      sent with every call (12 of 14 red); no trim after a call (red the seam's bound test); a
      replaced version trimmed by `trim_grown` alone (red `a_replaced_version_is_trimmed_by_a_whole_walk`);
      after the reviews, the path left out of the version (red the move test), one realm for every
      copy (red the two-copies test), the lone-surrogate fallback removed (red its test), the second
      `heldMissing` read as a value (red its test), and the trim moved before every answer removed
      (red the seam's bound test again).
- [x] The schema names the request: `plan_schema::every_request_judged_and_every_answer_given_is_the_schemas`
      judges five eess-ts calls (inline, held and sent, held, held and missing, and one naming its file
      neither way, refused and outside the schema); `the_validator_refuses_what_the_schema_does_not_allow`
      refuses three malformed nodes.
- [x] The time per call measured before and after against 0.16.0 and 1.0.1 (above).
- [ ] validation-owed: `npm run validate` in the batch's pull request (CI runs it).

Left as they are, from the reviews (not defects in what this fixes; each to be recorded by the
batch): a native view's file is a new object for each rule run, so its text is sent once a run and the
copies a handle kept for earlier runs wait for the bound; a file over about 3 MB of text is let go at
the next call and sent again every other call (as costly as 1.0.1, no less); the store's offsets are a
third UTF-16 index in eess-ts-native beside `host_view::Utf16At` and `called/models.rs`'s; the host
has two realms and two numberings (this one and `native-collect.ts`'s); the generic half of the store
could move to the kernel when a second dialect needs one.

Deferred: `extractCallbacks`' kept oxc tree → the maintainer's decision
([spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md), recommendation 3).
