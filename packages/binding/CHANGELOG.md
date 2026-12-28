# @nielspeter/eess-binding

## 1.1.0

### Minor Changes

- a7c9129: eess-binding gains eess-py's whole engine: the native Python dialect (plan 0686), which judges the
  rules eess-py's builders write: `facts`, `resolve` and `rule` under the `eess-py` dialect, and the
  kernel's new `derived` operation, which judges whether what a host derived from the disk itself still
  holds from the stamps the host took, by the kernel's rule for a read (bugs 0797 and 0832). The
  binding's earlier changesets on this branch declared none; this minor carries the binding's release
  for all of it. eess-py pins the binding's version exactly, so it needs a binding that reads these. eess-py's roots and runs
  are held to the disk as the engine's own read is, by the stamps of the paths they were derived from, and derived again
  where one changed (bugs 0831 and 0832); the interpreter's environment is read again for each rule, but once in a run of
  `eess check`.
- 7ef5314: The native library carries eess-py, the Python dialect's engine (plan 0686, tasks 22 and 23): two
  requests over the seam, `facts` (each file's facts, read as the environment's Python reads it) and
  `resolve` (each import resolved as importlib's finders would, over the environment and roots the
  host hands over, running nothing). The library grows by Ruff's parser, vendored: on linux-x64, built as published, from
  18,488,264 to 20,164,680 bytes (+9.1 %; compressed, 7.7 MB to 8.5 MB). eess's own test of
  the binding judges both.

  A third request, `rule` (plan 0686, task 30; spike 0695), takes an eess-py rule as the family's
  recorded rules arrive: the chain its builder writes, with the environment and roots beside it. It judges
  `functions()` with `haveTypeHints` (and its three options) and `notHaveTypeHints`, and `modules()` with
  `notImport` and `onlyImport` over `files()`, `modulesNamed()`, `stdlib()` and `thirdParty()`, both with
  their filters, and `variables()` with its filters alone; a glob or a target that names nothing is a
  finding that says why, what a rule cannot judge (a file that does not parse, an import that resolves to
  nothing, or to another file under another order of the roots) is one that nothing suppresses, `select` hands back what a rule's filters hold of, and every other subject and step is refused by name until it is judged. Each definition's
  facts name its decorators and the line it starts on. The kernel gains the reader of the steps
  every builder shares, and a walk that reports the folders it does not enter; no other dialect's
  answer changes.

### Patch Changes

- c396c01: A run lists two configuration findings that a reader can tell apart as two (bugs 0782 and 0621). `eess-ts check` and
  `checkAll` list a misconfiguration that several rules report once, and took two for one by their file, their rule and their
  subject alone: two failures of one code-block parser for two reasons, or two links on one line that eess-md cannot read, were
  one finding, and it said that it was reported twice. Their line, their message and their `Fix:` are compared too. A run that
  failed on such a finding may list more of them than before; no run that passed fails for it, and one that lists the same
  finding from many rules lists it once, as it did. The same holds of `eess-mermaid check` and of `dedupeConfigFindings`, which a
  script gate calls itself.
- a14c0bc: A baseline for rules written in Python (plan 1063), in the engine. The `eess` run reads the baseline file
  its `filters` name and says on its summary line how many findings it held back, and a run `eess-baseline`
  writes one. Such a file says `"identity": "file-and-count"`: a finding is known by its rule, its file and its
  text, as many times as the file holds it, because eess-py names an element by its text (`# type: ignore`) and
  the rule and the text alone would be one identity for every such comment of a project. What a baseline says
  of itself names the command of the host that wrote the rules.

  For eess-ts one thing is new: `withBaseline()` of a file that `eess baseline` wrote throws, naming the file and
  what to write, where it would have read it as its own and matched nothing or by accident. eess-ts's own
  baseline files, their identity and every sentence it says are what they were.

- 694104c: A pattern the engine cannot read is refused by its text and by the step it was given to, in every
  dialect (bugs 0865 and 0866): `haveNameMatching(): pattern /(?P<x>Foo)/ is not read by the native engine:
Invalid group modifier`, where eess-ts said only the last three words and eess-md that the pattern was
  "neither text nor a pattern". A flag ECMAScript lacks, one written twice, and `u` with `v` are refused as
  JavaScript's own `RegExp` refuses them, where they were passed over; a rule written in TypeScript cannot
  hold one, so no rule's verdict changes. eess-py's `.excluding()` takes `pattern(text, flags)` (plan 0686,
  task 112).

## 1.0.5

### Patch Changes

- 6f5a5f6: `--changed`, and `check({ diff: diffAware() })`, now keep the findings in a changed file whose name
  git writes in quotes (bug 0812): a name with a letter outside ASCII (`café.ts`), a `"`, a `\` or a
  control character. Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and `@nielspeter/eess-binding`
  1.0.4), such a run dropped **every finding** in that file: git writes the name as
  `"caf\303\251.ts"`, and the filter took that text for the path. It printed that the findings were
  "outside the N changed files", and `eess-ts check --changed` exited 0.

  **A check that was green can turn red.** Who is affected: a run with `--changed` (or a `diff` from
  `diffAware()`) on a branch that changes such a file. In eess-md it is a document with such a name.

  **What to do now:** if your repository has files with such names, upgrade, then run the check once
  without `--changed`: a finding it shows in one of them was hidden by every `--changed` run before. If
  you set `core.quotePath` to `false` in git to work around this, you no longer need it for eess.

  A changed file whose name starts or ends with a space is now kept too.

  eess-mermaid, eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.

- 6db54c5: A regular expression with a repeated group inside a repeated group is now matched as JavaScript
  matches it (bug 0905). Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and
  `@nielspeter/eess-binding` 1.0.4, and every dialect on them), such a pattern could:
  - **match a name it does not match.** `/^(?:(?:aa|a)?){2}$/` takes at most four letters, and
    `classes(p).that().haveNameMatching(…)` with it also selected a class `aaaaa`. In a selector the rule
    then judged a subject it should not have; in a condition it passed a name it should have reported; in
    `.excluding()` it waived another finding.
  - **never end.** `/(?:(a|)?)*b/` over a class `aaaac`, or `/^((app|lib|)?\/?)*\.txt$/` over
    `app.models`: the run hung and its memory grew, naming no rule and no pattern.
  - **miss a name it matches**, rarely.

  **A check that was green can turn red, and one that was red can turn green.** Who is affected: a rule
  whose pattern has a group with `*`, `+`, `?` or `{…}` that holds another such group, where the inner
  one can match in more than one way or can match nothing. So is a path glob with one extglob inside
  another, such as `+(b|?(*(a)|b))`; other globs are not. `resideInFile('**/src/+(b|?(*(a)|b)).ts')` over
  a project with a `src/aac.ts` never ended; it now passes that file over, as picomatch does. Any other
  pattern answers as before.

  **What to do now:** upgrade and run your checks. A new finding under such a rule was hidden before; one
  that is gone came from the wrong match. A pattern that is slow in JavaScript itself, such as
  `/(a+)+$/`, is still slow here.

  eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.

- 576c2a7: A project that holds a source file eess-ts cannot read is now refused, and every rule over it fails
  (bugs 0910 and 0945). Up to 1.0.5 such a file was in the project with nothing in it: every rule passed
  over its code, nothing said so, and `eess-ts check` exited 0.

  **A check that was green can turn red, though you changed nothing.** Who is affected: a project that holds
  - a file the user who runs eess-ts may not read, whether `files` or `include` in the tsconfig takes it in
    or only an import or a reference reaches it;
  - a file the tsconfig takes in, in a folder that user may list but not enter;
  - a file whose name is not UTF-8;
  - a name in the tsconfig's `files` that is not there, or that is a folder.

  `tsc` fails on most of these (`TS6053`), but not on all: it accepts `import './x.js'` over a file it cannot
  read. As before are: an import of a file that is not there, one that leads into a folder the user may not
  enter, and a package's file in `node_modules`.

  The failure names the file, says what the system says, and what to do:

  ```
  Architecture Violation [1 of 1]

    Rule: eess-ts: rule file

    no-eval could not be judged, so it enforced nothing in this run: eess-native declined rule "no-eval" (source-file-not-read): /app/tsconfig.json: this project holds a source file that cannot be read, so no rule can judge the project: EACCES: permission denied, open '/app/src/pay.ts'
    arch.rules.ts:1 — no-eval
    Fix: give the user who runs eess-ts permission to read the file and to enter its folder. If no rule should judge it, take it out of the project instead: in the tsconfig, and by importing it from no file of the project.

  ✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (193ms)
  ```

  `eess-ts check` reports it once for each rule and exits 1. `.check()`, `.warn()`, `.violations()`, the
  presets and `collectViolations` throw an `ArchConfigError`, and so do eess-crossvalidate's bindings that
  read a TypeScript project. It cannot be waived, no baseline takes it, and `--changed` keeps it.

  A large project is slow to fail this way, because each rule reads it again: 40 rules over 3,450 files took
  61 s, and 5 s where every file can be read. It has not hung.

  **What to do now:** upgrade and run your checks. Where one fails this way, do what its `Fix:` line says:
  let the user who runs eess-ts read the file, rename it, correct `files`, or take the file out of the
  project: in the tsconfig, and in what imports it. Then read the findings: a rule may have one in that file
  that was never shown.

  Two smaller changes come with it, both as `tsc` does it. A name in `files` with no extension (`"src/app"`)
  is the file with `.ts`, `.tsx` or `.d.ts` added. A named pipe with a source file's name is passed over;
  the run used to wait on it for ever.

- 26762bd: `tableErAgree` and `scenarioCitationsResolve` no longer pass a document or a line over when the function
  you gave them answers a value of another kind than its type says (bug 1040). In 1.0.0 to 1.0.5 such an
  answer was read as "none": the document's entity was not compared, or the line cited nothing, the finding
  was gone and the call was green. The engine before 1.0 reported it or threw.

  TypeScript's types forbid each of these answers, so a typed rule file reaches them only where the answer is
  typed `any` (`JSON.parse`, an untyped import) or, for `null` and `undefined`, where `strictNullChecks` is
  off. A rule file in JavaScript reaches all of them.

  **A check that was green can turn red, though you changed nothing.** The call now throws, naming the
  function, what it answered, the document or line it was asked of, and what it answers:

  ```
  eess-native declined rule "tableErAgree()" (value-not-data): tableErAgree()'s `entity` answered the number 5 for the document docs/job.md. It answers a text, the name of the entity the document describes, or `undefined` to pass the document over. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function.
  ```

  `tableErStats` and `scenarioCitationStats` throw the same, and so do the two presets with
  `report: 'return'` and `report: 'warn'`. Nothing waives it.

  Every answer 1.0.0 to 1.0.5 read, and this version refuses:

  | the function answers                                                              | 1.0.0 to 1.0.5 read it as               | write instead                              |
  | --------------------------------------------------------------------------------- | --------------------------------------- | ------------------------------------------ |
  | `entity`: `false`, `0`, a list, an object, or any other value that is no text     | no entity: the document was passed over | the name as a text, or `undefined` to skip |
  | `entity`: a promise (an `async` function)                                         | no entity: the document was passed over | a function that is not `async`             |
  | `extract`: `null`, `undefined`, `''`, another text, a number, `true`              | a line that cites nothing               | `[]` for a line that cites nothing         |
  | `extract`: one citation that is not in a list, a `Set`, a generator               | a line that cites nothing               | an array of the citations                  |
  | `extract`: a promise (an `async` function)                                        | a line that cites nothing               | a function that is not `async`             |
  | `extract`: a list with a hole, or with an item that is no `{ path }`              | the list without that item              | an array of `{ path, title? }` only        |
  | `extract`: a citation whose `path` is no text                                     | the list without that citation          | `path` as a text                           |
  | `extract`: a citation whose `title` is `null`, a number or another value, no text | a citation of the whole file            | leave `title` out, or give it as a text    |
  | the option `extract: 5`, or any other value that is no function                   | the option left out                     | a function, or leave the option out        |

  Where the function answered so for a document or a line that had nothing to find, the call was green and
  right, and it throws now all the same: `(line) => line.includes('.feature') ? cite(line) : null` must
  answer `[]`, and `(doc) => m !== null && m[1]` must answer `undefined` where it answered `false`.

  Unchanged:
  - `entity` answering `undefined`, and `entity` answering `null`, pass the document over. `null` is what
    `m && m[1]` answers; it is read as `undefined` is.
  - `extract` answering `[]`, or a citation whose `title` is `undefined`.
  - `extract: null` or `undefined` as the option left out.
  - A `String` object, and an object with a `toJSON`, are read as what `JSON.stringify` writes of them.

  **What to do:** upgrade and run your checks. Where one throws this way, correct the function as the table
  says. Then read the findings: the document or line that was passed over may have one that was never shown.

  Against the engine before 1.0: it threw a `TypeError` for most of these, and made a finding that named
  `entity`'s answer (`erDiagram does not declare entity '5'`). It read an `extract` that answered `''`, a `Set`
  or a generator, which are refused, and it reported `entity` answering `null` for a document with a diagram
  (`… entity 'null'`), which is passed over.

  The same reading in `scenarioTestsResolve`, `scenariosCovered` and `scenarioExemptionsCurrent` is not fixed
  here: bug 1041.

- e8c3d28: eess-ts's `generateBaseline` now says which findings it could not put in the baseline (bug 0638): a
  configuration finding, which reports that a rule could not judge, for example because its selector
  matched nothing. Up to 1.0.5 it left such a finding out and said nothing, so a script that writes its
  baseline this way looked fine over a rule that enforces nothing.
  - It prints each one to stderr, with its `Fix:` line.
  - It returns them as `refused`, a new optional member of the delta, there only where something was
    refused.

  The file it writes is the same, and **the call still returns, so the script still exits 0**. The rule is
  not lost: the next `eess-ts check --baseline` over it fails and names it, as it did before.

  **Who is affected:** a script that calls eess-ts's `generateBaseline`, usually with
  `collectViolations`. `eess-ts baseline` already listed these findings and exited 1, and is unchanged.

  **What to do now:** where such a line is printed, fix what it names (the selector, or `.expectEmpty()`
  where matching nothing is meant). To stop the script on it, test the delta:
  `if (generateBaseline(violations, path).refused) process.exitCode = 1`.

## 1.0.4

### Patch Changes

- da034b2: A waiver comment with no reason is now a finding of the rule it names, and of no other (bug 0815).
  Up to eess-ts 1.0.4 (the kernel `@nielspeter/eess` and `@nielspeter/eess-binding` 1.0.3, and every
  dialect on them), `// eess-exclude other/rule` with no reason also failed **every other rule** with
  a finding in the same file, under that rule's id, and its Fix said
  `Add a reason: // eess-exclude <that rule>: <why>`. Followed as written, that remedy rewrote the
  waiver of `other/rule` into a waiver of the other rule, which then excused that rule's real finding
  on the next line, and the build went green.

  **Who is affected:** a file holding a waiver with no reason, checked by more than one rule with an
  id. If you followed such a Fix, the waiver now names the wrong rule: look for a
  `// eess-exclude <id>: <why>` whose reason you wrote to clear that finding, and check it names the
  rule it was meant for. The finding of the rule the waiver names, and its Fix, are unchanged.

  **Some red runs now pass.** A run whose only error was another rule's copy of a reasonless waiver
  now exits 0: for example a rule marked `.warn()` or `.asSeverity('warn')` in a file that holds
  `// eess-exclude <some id>` with no reason, where `<some id>` is mistyped, belongs to a rule in
  another rule file, or names a rule not in this run. Such a run failed before only because the warn
  rule was handed that waiver's error; now nothing in the run reports the waiver, because it waives
  nothing in it. If your CI turns green on this upgrade, look for such a waiver and fix or delete it.

- 09615e4: A waiver comment that covers a finding no waiver can suppress (a predicate's cause, an instrument
  that ran out, a finding a condition marks `bypassFilters`) is no longer said to be stale (bug 0817).
  It now says:

  ```text
  [eess] Exclusion comment for '<id>' at <file>:<line> covers a finding no waiver can suppress, so it waived nothing; it is not stale. That finding is not a verdict on the code: it says this rule could not judge what it names, and waiving it would pass what was never checked. Fix the cause its Fix: line names; the waiver applies again once the rule can judge that line.
  ```

  A waiver that reaches no finding is still called stale, as before.

- 3c16f70: `--changed`, and `check({ diff: diffAware() })`, run from a folder below the repository's top level
  now keep the findings in the files the branch changed (bug 0811). Up to eess-ts 1.0.4 (the kernel
  `@nielspeter/eess` and `@nielspeter/eess-binding` 1.0.3), such a run kept **no finding** and passed.
  git names each changed file from the top level wherever it runs, and the filter read the names from
  the working directory, so from `packages/app` it looked for `packages/app/packages/app/src/bad.ts`.
  It printed that the findings were "outside the N changed files", and `eess-ts check --changed`
  exited 0.

  **Who is affected:** a run with `--changed` (or a `diff` from `diffAware()`) whose working directory
  was not the repository's top level: a workspace package's folder in a monorepo, a script started from
  `src`, and a pre-commit hook that changes into a package's folder first, in the main work tree or in
  a linked worktree (where git gives every hook `GIT_DIR`). A run from the top level was right, and is
  unchanged.

  **What to do now:** upgrade, then run the check once without `--changed` from that folder: a finding
  it shows was hidden by every `--changed` run there before, in CI and in a pre-commit hook alike.

  The filter now reads git's changed names the same way whatever your git configuration says:
  `diff.relative` set no longer changes which files count as changed. Where it cannot tell the work
  tree's top level, it filters nothing and says why, as it does where git fails:
  - inside `.git`:
    `[eess] Could not read git's changed names against 'main' (the working directory is not inside a work tree). All violations will be reported.`
  - with `GIT_DIR` set and no `GIT_WORK_TREE`, from a folder whose own repository is another one (or
    none): the same line, naming that cause. Set `GIT_WORK_TREE` there.

  Outside any repository nothing changes.

  A changed file whose name git quotes (a byte outside ASCII, such as `café.ts`) is still never one of
  the run's, from any folder: bug 0812, not fixed in this release. Until it is,
  `git config core.quotePath false` keeps such names unquoted; a name holding a `"`, a `\` or a control
  character is quoted regardless, so run without `--changed` where such names change.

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
