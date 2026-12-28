# Bug 1110: a corpus holds the list of its files four times over, and a Python host reads a copy it never uses

## Status

- **State:** Draft. Measured 2026-12-28 while the walk's work for each path was cut under [bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md); not designed.
- **Severity:** Low: memory, never a verdict, and only beside a very large folder that the walk enters. 445 MB in Node and 276 MB in Python for a list of a million paths; 1.7 GB and 963 MB for four million ([spike 1109](../spikes/1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md)).
- **Origin:** self-found · the profile of [bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md), on a generated tree
- **Reported:** 2026-12-28

## Symptom

A tree with 91 documents beside 1,000,000 files in a folder the walk enters; one corpus, a links rule and a pointers
rule. In Node, by `process.memoryUsage()` at each step (with the collector run where said):

| after                        | resident | of it in JavaScript's heap |
| ---------------------------- | -------- | -------------------------- |
| the start                    | 62 MB    | 8 MB                       |
| `corpus()`                   | 306 MB   | 136 MB                     |
| the same, collected          | 243 MB   | 73 MB                      |
| the links rule               | 334 MB   | 73 MB                      |
| the pointers rule, collected | 331 MB   | 73 MB                      |

The peak of the run is 445 MB without the collector asked, 381 MB with. In Python the peak is 276 MB, and the host
keeps none of the list.

## Root cause

The list of every path exists, at one time or another:

1. in the engine, as the corpus's index (`native/crates/eess-md-native/src/corpus_load.rs:56`);
2. in the load's answer, as a copy of it made into JSON values and then into text
   (`native/crates/eess-md-native/src/cmd/loaded.rs`, where `fileIndex` is put into the answer), which the host reads;
3. in Node, as the `Set` that is the public `Corpus.fileIndex` (`packages/md/src/corpus.ts:134`), after the array it
   was read into; in Python the answer's list is read and dropped: `_loaded` reads the ticket, the key and the documents
   and never the index (`packages/md/python/src/eess_md/_runtime.py:324`);
4. in the engine again, as the set the link resolver keeps of every path, with every folder
   (`native/crates/eess-md-native/src/resolve.rs:1167`), and for a pointers rule an index by last name beside it.

The copy that made the corpus's key was a fifth, and is gone since [bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)'s fix of 2026-12-28; the
peak did not move, because it is not where that copy was.

## Fix

Not designed. What the measurement suggests, each to be shown to move no answer: a host that does not read the index
does not ask for it (Python); the resolver's sets borrow the index's paths and do not copy them; the answer's list is
written once and not through a copy of values.

## Verification

- [ ] Red test written first: the count of copies of the index a load and a links rule make, not megabytes.
- [ ] The peak on the tree above, before and after, in Node and in Python.

Deferred: none
