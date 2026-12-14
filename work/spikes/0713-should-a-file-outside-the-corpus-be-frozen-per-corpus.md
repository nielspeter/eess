# [Spike 0713](./0713-should-a-file-outside-the-corpus-be-frozen-per-corpus.md): should a file outside the corpus be frozen per corpus, as 0.19.0 froze it?

Run 2026-12-14, time-boxed to an hour, on `bugs/after-1.0.1`. [Bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)
keeps a Markdown file outside the corpus by its stamp and reads it again when the stamp changes, so
an answer follows the file as
[bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)
decided. eess-md 0.19.0 froze such a file for the corpus's life instead. The question: should 1.0
freeze it too, which is faster on a second pass, or keep following it? Each variant was prototyped in
the engine of that branch and compared with npm's 0.19.0 and 1.0.1. No source changed apart from
[bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)'s build.

## How 0.19.0 did it

All of it ran in-process, and nothing was read again:

- `unloadedDocument(corpus, path)` (`model/resolve-link.js`): a `WeakMap` by corpus object, then a
  `Map` by path. The file is read (`readCorpusFile`), parsed (`parseUncached`) and kept whole, text
  and tree, the first time a fragment reaches it. An unreadable file is kept as `undefined`. The disk
  is never looked at again.
- `anchorsOf(doc, rule)` (`model/anchors.js`): a `WeakMap` by rule, then by document object, so the
  kept document's anchor set is built once.
- A non-Markdown file is read for every line fragment (`textOfFile`).

So 0.19.0 froze per **corpus object**: a new `corpus()` read the file again.

## Variants

- **A, following by stamp ([bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) as built).** The engine's held corpus keeps the file's reading by
  its stamp (length, times of modification and of change, inode, device; at first without the time of change and the device, corrected in finding 3). The answer is not vouched for, so the host asks the
  engine at each call.
- **B, frozen in the engine.** The held corpus keeps the reading and never reads it again.
- **C, frozen on the host.** As A in the engine, but an answer from the kept reading is vouched for,
  so the host keeps it with the corpus object ([bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)'s kept answers), as 0.19.0 kept it.

## Measured

The reproduction of [bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md): 40 documents and 1,683 links, 1,409 of them with a fragment into 600
Markdown files of 37 kB outside the roots, the files' times of change in the past. `resolveLink`
over every link, twice (Linux x64, Node 24, one run each, the C runs twice):

| version                                                                                                      | pass 1   | pass 2   |
| ------------------------------------------------------------------------------------------------------------ | -------- | -------- |
| 0.19.0                                                                                                       | 4,887 ms | 11 ms    |
| 1.0.1                                                                                                        | 3,879 ms | 2,155 ms |
| A ([bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)) | 969 ms   | 44 ms    |
| C (host keeps it)                                                                                            | 1,004 ms | 2 ms     |

B was not timed: it is ruled out below, and in the engine it does the same work as C.

One link with a fragment into a file outside the corpus, the file then edited to drop the heading
(a script: `resolveLink`, a `links(c).should().resolve()` rule, and a new `corpus()`):

| version | before         | after the edit, same corpus | a new `corpus()` |
| ------- | -------------- | --------------------------- | ---------------- |
| 0.19.0  | found · passes | found · passes              | absent           |
| 1.0.1   | found · passes | absent · fails              | absent           |
| A       | found · passes | absent · fails              | absent           |
| C       | found · passes | **found · fails**           | absent           |

## Findings

1. **B is not 0.19.0's freeze.** The engine holds one corpus per content on a handle (root, globs and
   the documents' texts; `heldId`, `packages/md/src/native-collect.ts`), shared by every corpus object
   built with that content, and files outside the corpus are not part of that content. A freeze there
   outlives the corpus object: a new `corpus()` of the same documents would be handed the old reading
   for as long as any of them lives, which a watch or a long test run keeps alive. A heading removed
   from the file would still read as found: a false green. 0.19.0's freeze ended with the corpus
   object.
2. **C splits one corpus's answers.** The host keeps `resolveLink`'s answer per corpus object, but a
   rule over that corpus is judged in the engine, which reads the file again by its stamp. After an
   edit, `resolveLink` says `found` while the rule fails on the same link. Neither 0.19.0 (one cache
   for both) nor 1.0.1 (neither keeps it) can disagree with itself this way.
3. **A agrees with 1.0.1 everywhere**, and with itself, as far as its stamp sees a change. **Corrected
   2026-12-14:** the stamp first built missed an edit that kept the length and put the time of
   modification back (`touch -r`, `cp -p`, `chmod`), and so did a new `corpus()`; A outlives the corpus
   object as B would, and is sound only because the stamp sees every change. The stamp now holds the time
   of change and the device, which no caller can set back, and the case is tested. It is 4 to 5 times faster than 0.19.0 on a
   first pass and 4 times slower on a second (31 µs a call against 8): one engine request a call,
   which following the file costs.
4. **1.0.1's changelogs promise A's behavior.** eess-md's, eess's and eess-binding's entries say "an
   answer read from a file outside the corpus is asked again every time, as before"
   (`packages/md/CHANGELOG.md:16`). B or C would break that promise in a patch release.
5. **0.19.0's freeze, done faithfully, is a fourth design.** The engine would keep the reading per
   corpus object: every request names the corpus object as well as its held corpus, and the host
   drops that object's readings when it is collected. That changes the request protocol, to save
   about 40 ms on 1,400 links.

## Recommended

A, as [bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) built it: B gives a false green, C makes one corpus disagree with itself, and the
faithful freeze changes the protocol for 40 ms. A keeps the promise the 1.0.1 changelogs made.

**Decision** (2026-12-14): A, from the findings: B and C each give an answer 1.0.1 would not and
break its changelogs' promise; the faithful freeze is a protocol change for 40 ms. Built as
[bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md).

## Not measured

A file system whose server clock differs from this machine's (NFS, SMB), where the two-second rule
compares a remote time with the local clock. The adopter's own corpus (their numbers are 1.0.1's; A's are measured on a reproduction of their
shape); a macOS file system's grain of time (A's 2-second rule assumes no file system in use is
coarser); memory of the kept readings beyond their shape (line lengths and anchor sources, not the
text).
