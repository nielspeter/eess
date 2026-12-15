# @nielspeter/eess-binding

## 1.0.3

### Patch Changes

- 2785b17: `getExportedDeclarations()` answers a file's exports from the read its view came from (bug 0727): on
  1.0.1 an export renamed in place was answered by its new name with its old declaration (`q`, whose
  node read `b = 2`).
- 2785b17: A resolution eess-ts makes while it judges a rule no longer answers from a package's manifest or a
  module check read earlier in the process (bug 0721): the resolver that reads a package's `exports` for
  its types alone is made for each call, and whether a declaration file is a module is kept by the file's
  stamp and asked again once the file changed.
- 2785b17: A rule judged on a handle that judged the same project before now sees the project as it is (bug
  0720): after a file was added, deleted or edited, the next rule's selection was the first rule's read on
  1.0.1, though its `getSourceFiles()` was fresh. Every read a handle keeps between requests (a rule's
  project, a preset's discovery of its rules, a check run's projects, eess-crossvalidate's projects) is
  handed out again only while every path it touched is as it was, checked once a request. The engine
  names each answer's read by its content, and a hand-written function's `getProject().getSourceFiles()`
  hands each file as the read the rule was judged on holds it: no longer one file's new text beside
  another's old, and a type it reads is of that read too. A project that changes while a rule runs
  is refused by name ("the project changed while the rule ran: run the rule again"), and an element a
  caller kept from before a change and a later rule refuses its project and its exports ("… ask for the rule's elements
  again"); 1.0.1's refusal "a file of the project changed since the engine read it" is gone. A reused
  handle's later rule pays the check, about 1.7 ms on a project of 775 files.
- 2785b17: A project's read is handed out again, to a rule and to `project(tsconfig).getSourceFiles()`, only
  while every path it touched is as it was: each file, folder and `package.json` it read, each folder its
  include walk listed, and each path module resolution probed and found absent, by its length, times of
  modification and of change, inode and device (bugs 0716 and 0717). A file created where an import now
  resolves (`lib/e.ts` beside the `lib/e/index.ts` it found), or a same-length edit that puts the time of
  modification back, is now seen by the next rule and by `getSourceFiles()`, as a fresh process sees it;
  1.0.1 kept the old read. `getSourceFiles()` of a project that has not changed answers from the list it
  kept, with no read: about 2 ms a call on this repository's `packages/ts`, where 1.0.1 read the whole
  project each time, about 150 ms (bug 0705). A path changed less than two seconds before it was read is
  not trusted, so a project read just after a build is read again until then.

## 1.0.2

### Patch Changes

- c2f904d: eess's exported formatters (`formatViolations`, `formatViolationsPlain`, `formatViolationsJson`,
  `formatViolationsGitHub`) cost less than half of what they cost on 1.0.1 (over 100 findings,
  `formatViolationsJson` from about 510 µs to about 120 µs, bug 0710): the engine reads the findings once,
  straight from the request, writes the JSON report as it makes it, and hands the report back beside its
  answer line rather than escaped into it. Every report is the same.
- c2f904d: `resolveLink` on a link whose fragment reaches a Markdown file outside the corpus no longer reads and
  parses that file at every call (up to 5 ms a call on 1.0.1, bug 0712): the engine keeps its reading
  while the file stays as it was (its length, times of modification and of change, inode and device),
  and reads it again when it changes, even when an edit puts its time of modification back. The answer still follows the file, as in 1.0.0 and 1.0.1.
- c2f904d: A call about one node the caller holds (`getElementName`, `createViolation`, `cyclomaticComplexity`,
  `linesOfCode`, `buildFingerprint`) no longer sends the node's whole file with it, and the engine no
  longer parses and walks that file again on every call (bug 0703). The file's text crosses once per
  engine handle and version of its text, and the engine keeps what it reads of it, bounded by weight;
  a file edited or moved in memory is sent again, and a handle that let a file go asks for it again. A call
  costs what its node does, flat in its file's size. Answers do not change. `extractCallbacks` still
  sends its file with every call.

## 1.0.1

### Patch Changes

- 4c0393e: `links(…).select()` asks the engine for its links as tables, each document, block and section path
  written once (bug 0709): over 9,640 links the answer is 2.3 MB where it was 7.1 MB, and a select takes
  about 50 ms where it took about 190 (eess-md 0.19.0: about 130 for a first select). Every selected link
  is as before.
- 4c0393e: eess-md reads a document it holds once (bug 0707). A corpus reads each document's anchors as it loads,
  so the first `#fragment` link into a large document no longer parses the whole document again (a
  first pass of `resolveLink` over 9,640 links: about 325 ms where it took about 425). `collectMentions`
  keeps each loaded document's running text and each compiled pattern: a document asked again costs
  about 70 µs a call where every call took about 1.65 ms (eess-md 0.19.0: about 60 µs). Answers do not
  change.
- 4c0393e: eess-mermaid's reads of a parsed diagram (`parseDirectives`, `validateReferences`, `collectClasses`,
  `collectRelationships`, `collectEntities`, `collectErRelationships`) ask the engine once per diagram,
  at the first read, and answer every later read from what it kept (bug 0708): about 1 to 4 µs a read
  where each parsed the diagram again (47 to 72 µs). A parse costs what it did. Answers do not change, and
  each read hands back its own copy.
- 4c0393e: eess-md's functions called outside a rule (`resolveLink` among them) no longer pay for everything the
  engine holds (bugs 0699 and 0700). After every eess-md request the engine walked every document it
  keeps, in every corpus; it now walks only when a document arrived, with the same memory bound. And a
  held corpus keeps its documents' index and their anchor sets for every call, as eess-md 0.19 did,
  instead of building them again: a link with a `#fragment` cost up to 1.6 ms a call. Measured on 9,640
  links, later passes over every link: `resolveLink` costs 29 to 30 µs a call where 1.0.0 took 91 to 96
  (0.19 took 1.5 to 2.3; what remains is bug 0698's, a design question). With an unrelated 3,000-document
  corpus held as well, the first pass costs 47 µs a call where it cost 331. Answers do not change.
- 4c0393e: `resolveLink(link, corpus)` with the default options, on a corpus `corpus()` loaded, answers from what
  the engine answered for every link of the link's document and kept with the corpus (bug 0698): after the
  first call into a document a call costs about 2 µs (eess-md 1.0.0: about 95 µs; 0.19.0: about 2), flat in
  the corpus's size. The engine answers a batch of documents in one request; a pass over every link asks a
  few batches, however few documents hold links. Answers do not change, and each call hands out its own: an
  answer read from a file outside the corpus is asked again every time, as before; other options, and a
  corpus assembled by hand, are asked as before, and options the engine refuses are still refused. The
  kernel's `@nielspeter/eess/internal` gains the one mechanism dialects keep such answers with
  (`NativeKeptAnswers`, one method, `answer`).

## 1.0.0

### Major Changes

- 91b9d29: The native engine's Node library is published as `@nielspeter/eess-binding`, with one library package
  per platform it claims (`@nielspeter/eess-binding-linux-x64-gnu`, `-linux-arm64-gnu` and
  `-darwin-arm64`), each installed only where it runs. `@nielspeter/eess` depends on it at the same
  version, so an adopter installs nothing more. It starts at 1.0.0 with the rest of the family. The
  library's `version()` names the package's version, and its third-party notices ship in
  `THIRD-PARTY-NOTICES.md`.
