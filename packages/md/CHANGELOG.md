# @nielspeter/eess-md

## 2.0.0

### Major Changes

- 9f47de8: **Breaking (@nielspeter/eess):** a waiver comment that waives nothing is now an error of the rule it names, so **a check that was green can turn red, though you changed nothing.** `// eess-exclude <rule id>: <why>` (in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`, between two JSX tags `{/* eess-exclude … */}`, or a block from `eess-exclude-start` to `eess-exclude-end`) excuses a finding of that rule. Where the rule has no finding there, the comment excuses the next violation written under it. In 1.x that was told to nobody, or by a line on stderr.

  **Upgrade the eess packages together, and delete the comment, unless another run needs it.** [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go and shows what a run says. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#inline-exclusion-comments) has each way it comes about with its way out, when a comment is in use and only this run does not know it, and which files are searched.

  Beside it:
  - The line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` on stderr is gone; the error is said in its place.
  - A waiver with no reason that waives nothing is this one error. It was said as "This exclusion states no reason … it is silently suppressing a real finding", which was not true of it. A waiver with no reason over a finding is the error it was.
  - eess-md's `adrEnforcement` (Python: `adr_enforcement`) now tells the run what its waiver comments removed: those findings are counted in the run's "N findings suppressed" and in the JSON report's `commentSuppressed`, as every other rule's are.

- f84fd3f: **Breaking (@nielspeter/eess):** an entry of `.excluding()` that matches no finding of its rule is now an error of that rule, and `silent()` takes a reason. So **a check that was green can turn red, though you changed nothing.** An entry says that a finding is accepted. Where there is none, it excuses the next finding it matches. In 1.x that was a line on stderr, `Unused exclusion '…'`, and the run passed.

  **Run 2.0 before you write a single reason.** An entry with a reason is told to nobody again, true or not, so whoever begins with the reasons keeps every dead entry. [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go, and shows what a run says, how to see that the entry is right and the rule looks at too little, and what to do with one list for several packages. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#an-exclusion-that-excludes-nothing) has each way it comes about, with its way out.

  **`silent(pattern, reason)`.** The reason is required. `silent('x')` no longer type-checks, in TypeScript or in Python; it still runs, declares nothing, and the entry is judged like any other.

  Beside it:
  - An entry that matches a finding another entry of the list takes first is in use. It was called unused.
  - An exclusion of a finding that nothing may suppress is no longer called stale.
  - eess-md reads `silent()`, which it refused. On Node, `silent` is now exported by each package whose rules take `.excluding()`; `@nielspeter/eess-md`, `@nielspeter/eess-gherkin` and the entries of `@nielspeter/eess-crossvalidate` that export `correspondence` did not.
  - `.expectAllExcluded()` is as it was. With this, a rule that declares it and passes has an exact list: every finding is excused, and every entry excuses one.

### Minor Changes

- 96226fa: **The rules of eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate say how much they looked at too**, in the lines that a run ends with and in `rules` of `--format json`. A rule over documents whose folder had been renamed, so that it found one document of 164, passed in the same words as before:

  ```
  ✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
    what each rule looked at:
      1 of 164 documents: `plans/have-a-state`
      3 of 214 rows: `plans/board-is-linked`
      ADR index row (28) and ADR file (28): `spec/adr-index`
  ```

  - **A rule that compares two sides says how many each holds**, by the label that you gave it: `correspondence()`, `crossProject()`, `adrCitationsResolve()` and `diagramMatchesCode()`. Look at it where a rule asks one direction: that the other side has fallen to one is no finding, and here it shows. In the JSON the entry has `sides`, `[{ "label", "count" }, …]`, beside `examined`.
  - **`rows()` says of how many rows there are in all tables**, for a table that has lost its heading is not in what the rule names.
  - `adrEnforcement()` and `honestyAtClose()` have an entry for each of their rules, by the id that its findings have.
  - **`eess-mermaid check` ends with the lines as well.** Its `--format json` writes a document for each rule that fails, and that has the rule's own entry.
  - `(1 other rule does not say)` is now a rule of a builder class that you wrote.

  No finding and no exit code changes. Update the eess packages together for it.

### Patch Changes

- 58c4235: **The first example of the README runs.** eess-mermaid's was refused, as a rule that asserts nothing: the words about a name select classes there, and assert nothing. It says now that every class named `…Repository` is marked `<<repository>>`. eess-md's named two frozen folders, and was refused in a project that has none. eess-ts's had no import, and the report under it was not what a run prints.
- Updated dependencies [602c9bd]
- Updated dependencies [64d1556]
- Updated dependencies [6598711]
- Updated dependencies [811cb60]
- Updated dependencies [05f114b]
- Updated dependencies [614dd17]
- Updated dependencies [9f47de8]
- Updated dependencies [f84fd3f]
- Updated dependencies [628b10b]
- Updated dependencies [96226fa]
- Updated dependencies [dc57d9b]
  - @nielspeter/eess@2.0.0

## 1.1.2

### Patch Changes

- 7883872: Every request to the native engine now says which form of its answers this package reads. Nothing you see changes. It is what lets a later engine tell an older package from a newer one, and answer it in a form it reads, or refuse by name, where until now it could be misread (plan 1203). Update the eess packages of a project together: a release before this one says nothing, and is answered in the first form.
- Updated dependencies [a9fe802]
- Updated dependencies [fbafe04]
- Updated dependencies [42efbcc]
- Updated dependencies [96ae59a]
- Updated dependencies [62d556d]
- Updated dependencies [b488a62]
- Updated dependencies [5d6d991]
- Updated dependencies [f33d9b5]
- Updated dependencies [e8bfaba]
- Updated dependencies [d014fc0]
- Updated dependencies [b653e32]
- Updated dependencies [7883872]
- Updated dependencies [1696814]
- Updated dependencies [a3b4928]
- Updated dependencies [5c5a5c7]
  - @nielspeter/eess@1.4.0

## 1.1.1

### Patch Changes

- a32982b: The package holds its `CHANGELOG.md`, so what a release asks of you can be read in `node_modules` (bug 1166).
- Updated dependencies [a32982b]
  - @nielspeter/eess@1.1.1

## 1.1.0

### Minor Changes

- 6ed8b5d: `correspondence()` and `files()` in Python (plan 1075). The kernel's own rule is written in Python as it reads
  in TypeScript: `correspondence(left=, right=, key_by=, match_by=, suggest=)` with `be_complete()` and
  `preserve_relations()`, each side a selection (`SelectionDict`: its `elements`, its `label` and `identify`), and
  eess-crossvalidate's `files()` makes a selection of the files a glob names. It is a rule like any other, judged
  by `check()`, `warn()`, `violations()` and `eess check`. A function of the author's in it answers of every
  element it is asked about: what it raises, `CannotJudge` too, and an answer of another kind refuse the rule by
  name, and no element is passed over for it.

  A side may be what a rule selects: `select(label=, identify=)` among the filters of eess-md's, eess-gherkin's and
  eess-mermaid's rules hands back the elements they admit, each the dialect's own record, and refuses by name where
  a filter cannot judge one.

  Nothing of the npm packages changes: the builders are Python's. The versions move because a Python
  distribution has the version of the npm package it belongs to: `eess` gains the rule, `eess-crossvalidate`
  gains `files()`, eess-md, eess-gherkin and eess-mermaid gain `select()`, and each dialect hands the kernel's new names on (`SelectionDict` and `ElementInfo` are
  `eess`'s now, where eess-md had its own of the same shape), so each needs the kernel that has them.

### Patch Changes

- 45c886a: `haveTableRowsSatisfying` (Python: `have_table_rows_satisfying`) with a `row` function of your own: two faults mended (bugs 1111 and 1112).

  **A check that was green can turn red, though you changed nothing.** A `row` function that answered anything but a list made every row pass: `false`, `true`, `null`, a text, an object, and in JavaScript a number or nothing at all (a function that ends without a `return`), in Python `False`, `True`, `None`, a text or a dict. The rule examined its documents, found nothing and was green, whatever the rows held. Who is affected: a rule file in Python or JavaScript whose `row` answers so, most likely one written as a test that answers true or false, as the function given to `each()` does. In TypeScript the compiler refuses these answers unless the value is typed `any`. The rule is now refused, naming what was answered, of which row, and what to answer:

  ```
  eess-native declined rule "…" (value-not-data): have_table_rows_satisfying()'s `row` answered `False` for row 1 of the table in notes/001.md. It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.
  ```

  What to write: `row` answers a list of texts, one for each thing wrong with the row, and `[]` for a row that is as it should be (in Python a tuple does too). That has not changed: `[]` is still a good row, and each text is still a finding at the row. A list that holds anything but texts (`[1]`, `[null]`) is refused too; before, each such member became a finding whose message was the value written out, so that rule was already red. The engine before 1.0 threw a `TypeError` for an answer that was no list. In Python a `row` that answers a number is refused as before, by `author-function-answered-no-data`.

  **A rule that was refused is now judged.** With a `row` function the rule was refused as soon as the tables it judged held more than 16 rows between them: `(rule-kind-not-ported): a hand-written function whose arguments did not settle in 16 rounds`. The engine asked your function about one row for each time it read the rule, and stopped after 16. It now asks about every row at once, so the number of rows no longer matters. Nothing in your rule needs to change.

- 7e2d428: Your own anchor rule is read wherever you give it, and an anchor rule or a field's `split` whose function answers no list of texts no longer passes a rule (bugs 1122, 1136 and 1137).

  **A check that was green can turn red, though you changed nothing.**

  **Judged by your own anchor rule now, not by GitHub's:** `mentions(c, { pattern, resolve: { anchorRule } })` (in Python `mentions(c, pattern=…, resolve={"anchor_rule": …})`). A predicate, a condition or a `select()` over a mention's `link.target.fragment` was handed what GitHub's ids make of the link, whatever your `ids` answered, though your function was right. A link that your renderer breaks was `found`. It is now what `links(c).should().resolve({ anchorRule })` says of the same link. Who is affected: a rule over `mentions()` that gives `resolve` an anchor rule and reads the fragment. Nothing in your rule needs to change; a finding that appears is a link your anchor rule does not make.

  Two things follow there. An `ids` that answers another number of ids than the document has headings now ends the rule in the configuration error `links()` gives (`anchors: the mine rule gave 1 ids for the 2 headings of a.md; …`), where `mentions()` said nothing before. And a finding can disappear: a link to an HTML anchor that your `keepsHtmlAnchor` keeps, or to one of your `aliases`, was handed to your function as broken, and is `found` now.

  **Refused now, where the answer was passed over:**
  - `ids` of an anchor rule (`resolve({ anchorRule })`, `haveLiveTargets({ anchorRule })`, `mentions({ resolve: { anchorRule } })`): an answer that was `false`, `true`, `null`, nothing at all (a function that ends without a `return`), a text, a number or an object left every fragment judged by GitHub's ids instead of yours. A link that GitHub's rule accepts and your renderer does not was green. A list that held something other than texts was written out, so `[1, 2]` made a link to `#2` resolve.
  - `aliases` of an anchor rule: a list that held something other than texts was written out, so `[1]` made a link to `#1` resolve. An answer that was no list was read as no alias, so a link to the alias was a finding that did not say why. `null` and nothing at all are still no alias.
  - `split` of a field (`haveField({ split })`, in Python `have_field(split=…)`): an answer that was no list left the value unsplit. A value that satisfies `oneOf` as a whole passed, though one of its parts does not.

  Who is affected: a rule file in Python or JavaScript whose function answers so; in TypeScript the compiler refuses these answers unless the value is typed `any`. In Python a number was already refused, by `author-function-answered-no-data`, and still is. The rule is now refused, naming the function, what it answered and what to answer:

  ```
  eess-native declined rule "…" (value-not-data): `ids` of the mine anchor rule (`anchorRule`) answered `false` for the 2 headings of a.md. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.
  ```

  What to write: `ids` answers a list of texts, one id for each heading, in order, with `''` for a heading your renderer gives no id; `aliases` answers a list of texts, the other fragments the id answers to, and `[]` for none; `split` answers a list of texts, the values the one value holds. Nothing an honest answer means to `links()` or `haveField()` has changed: a list of another length than the headings is still the configuration error it was, and `split` answering `[]` is still a field with no value the rule can read.

  The engine before 1.0 threw for most of these answers. It judged three kinds that are refused now. A text was read letter by letter, by `aliases` always and by `ids` where it had as many letters as the document has headings. A `Set` that `aliases` answered was read as a list: spread it, `[...set]`. And a list that held a member that is no text, such as `['a', null]`, threw only where a link missed: where every link hit an id or an alias that is a text the rule was green, before 1.0 and since.

- 846b76b: eess-py's README says what an adopter of 1.0.0 needed and did not find: which command installs it in a project that uv keeps from a lock (`uv add --dev eess-py`, or `uv add --group test eess-py` where CI installs that group; the next `uv sync` removes what `uv pip install` put there), that `.rule()` takes `docs=` and where it is shown, that a glob takes alternatives in braces (`do_not_reside_in("app/{db,migrations}.py")`), what the line "the rule that looked at least" is for, and what a waiver with no reason and a waiver left over a clean line do. The package's code is unchanged. It is a `patch` and not `none` because the README is the page PyPI shows, and it is the page that misled the first adopter: with `none` it would stay up until something else shipped.

  The Python packages say what "Beta" promises, where they said "in the making: what a rule says may still change": a fix can turn a run that was wrongly green red in any release, and each such change is named in the changelog; anything else that changes what a rule says is a major version. That is on the pages PyPI shows for `eess-py`, `eess-md`, `eess-gherkin`, `eess-mermaid` and `eess-crossvalidate`, and each one's summary line says "Beta". Nothing an npm consumer of the four `@nielspeter` packages can observe changes: the bump is for their Python pages.

- Updated dependencies [3bb8523]
- Updated dependencies [6ed8b5d]
- Updated dependencies [06cc653]
- Updated dependencies [d1a1ad4]
  - @nielspeter/eess@1.1.0

## 1.0.6

### Patch Changes

- c396c01: A run lists two configuration findings that a reader can tell apart as two (bugs 0782 and 0621). `eess-ts check` and
  `checkAll` list a misconfiguration that several rules report once, and took two for one by their file, their rule and their
  subject alone: two failures of one code-block parser for two reasons, or two links on one line that eess-md cannot read, were
  one finding, and it said that it was reported twice. Their line, their message and their `Fix:` are compared too. A run that
  failed on such a finding may list more of them than before; no run that passed fails for it, and one that lists the same
  finding from many rules lists it once, as it did. The same holds of `eess-mermaid check` and of `dedupeConfigFindings`, which a
  script gate calls itself.
- Updated dependencies [c396c01]
- Updated dependencies
- Updated dependencies [3a7b2d3]
- Updated dependencies [328421c]
- Updated dependencies [8603c8a]
- Updated dependencies [52a6e80]
- Updated dependencies [9c9d177]
- Updated dependencies [0ca7493]
- Updated dependencies [a3b6a91]
- Updated dependencies [f42ef64]
- Updated dependencies [bb82294]
- Updated dependencies [14f8ea7]
- Updated dependencies [18aaaa8]
- Updated dependencies [88e0d3c]
- Updated dependencies [5f5d69b]
- Updated dependencies [7ef5314]
- Updated dependencies [c7481d0]
  - @nielspeter/eess@1.0.6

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

- 80311aa: A rule judged after the process changed folder now answers for the folder its project, feature set or
  diagram was made in, and a binding for the folder each of its inputs was made in (bug 0971). eess-md's
  own rules are not fixed: see below. Before, a value made from a relative path
  (`project('tsconfig.json')`, `workspace([…])`, `features({ roots })` with no `cwd` or a relative one,
  `diagram('d.mmd')`) was read again at each `.check()` from the folder the process stood in by then. Where
  that folder held clean files of the same paths, the rule passed over them, and nothing said which folder
  was read.

  **A check that passed can fail, though you changed nothing.** Who is affected: a process that makes a
  value in one folder and judges a rule over it after `process.chdir()`: a test that runs after another
  test changed folder, a runner that visits several packages in one process, a script that enters a folder
  before it checks. Such a rule is now judged over the files the value was made from. Where those files are
  gone, it fails or is refused. A process that never changes folder sees no difference.

  What changes, per package:
  - **eess-ts**: `project()` and `workspace()` keep the tsconfig paths as they resolved when called. A
    finding's `file` was absolute and is; the terminal shows it from where the process stands
    (`../a/src/x.ts`). `project(<absolute path>)` after `project('tsconfig.json')` of the same file is now
    right too.
  - **eess-gherkin**: `features()` keeps its folder. With no `cwd`, a finding's `file` is absolute, as
    before. With a relative `cwd`, it is written under that `cwd` as before while the process stands in the
    folder the set was made in, and from another folder it leads back to the file from there
    (`../a/g/x.feature`), where `g/x.feature` would name another file.
  - **eess-mermaid**: `diagram(<path>)` keeps its folder; a finding's `file` is the path as given in the
    folder it was made in, and leads back to it from another (`../a/d.mmd`). A diagram given as its own text
    is as before.
  - **eess-crossvalidate**: every binding judges each input in the folder that input was made in, a
    `corpus()` too: a binding read a corpus made with no `cwd`, or a relative one, from the folder the
    process stood in.
  - **eess-md**: `corpus()` now records its folder for the bindings above. **eess-md's own rules are not
    fixed after a change of folder.** They judge the documents of the folder the corpus was made in, but a
    corpus made with a relative `cwd` (`cwd: 'docs'`) then reads two things from the folder the process stands
    in: a waiver comment in that folder's `docs/x.md` waives the finding, and a pointer (`src/a.ts:9`) is
    checked against that folder's file. Either can make a rule pass that should fail. Its finding's `file`
    (`docs/x.md`) names that folder's document too. A corpus made with no `cwd`, or an absolute one, is right.
    Until it is fixed: give `corpus()` an absolute `cwd` if your process changes folder.
  - **The command lines** `eess-ts` and `eess-mermaid` stand in the folder the run began in for every rule
    file and every rule. Every rule file, given as an argument or in the config's `rules`, is looked for from
    there, and a relative `project('tsconfig.json')` or `diagram('d.mmd')` in it is the one there. Before, a
    rule file that called `process.chdir` as it loaded moved both for the rule files after it:
    `eess-ts check mover.rules.ts plain.rules.ts` could judge another folder's rule file, or this folder's
    rule file over another folder's project, and exit 0.

    **What changes for a rule file that moves the process on purpose:** its move lasts through its load, not
    through its rules. If a rule file calls `process.chdir()` as it loads (often
    `process.chdir(import.meta.dirname)`) and a predicate, a condition or a lazily made value of its own reads
    a relative path while the rule is judged (`./allowlist.json`), that read was from the folder the file
    moved to and is now from the folder the command was run in. It reads another file, or throws where none is
    there. What to do: name such a file by an absolute path (`path.join(import.meta.dirname, …)`), or read it
    as the rule file loads.

    **A limit:** the working directory is one for the whole process. A rule file that leaves a timer which
    moves the process later (`setTimeout(() => process.chdir(…))`) can still move a later rule file that
    awaits at top level before it names its project, and such a run can pass over the wrong folder. Not fixed.

  - **eess** (the kernel): the plan a rule is judged by is written with these paths from where the process
    stands. No public API changes.

  **What to do now:** upgrade and run your checks. If one fails that passed, read its findings: they are in
  the folder the value was made in, which the rule never judged after the change of folder.

- Updated dependencies [6f5a5f6]
- Updated dependencies [6db54c5]
- Updated dependencies [576c2a7]
- Updated dependencies [80311aa]
  - @nielspeter/eess@1.0.5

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

- Updated dependencies [da034b2]
- Updated dependencies [09615e4]
- Updated dependencies [3c16f70]
  - @nielspeter/eess@1.0.4

## 1.0.3

### Patch Changes

- 5130a08: `tagIsLanguage`, `proseText` and `unclosedFences` from `@nielspeter/eess-md/internal` work when that
  subpath is the only thing a caller imports (bug 0715); they threw "called before eess-md's seam loaded"
  unless the package root had been imported first, as `rules/ledger`'s `findState` did before 1.0.2.
- Updated dependencies [ced88de]
  - @nielspeter/eess@1.0.3

## 1.0.2

### Patch Changes

- c2f904d: `resolveLink` on a link whose fragment reaches a Markdown file outside the corpus no longer reads and
  parses that file at every call (up to 5 ms a call on 1.0.1, bug 0712): the engine keeps its reading
  while the file stays as it was (its length, times of modification and of change, inode and device),
  and reads it again when it changes, even when an edit puts its time of modification back. The answer still follows the file, as in 1.0.0 and 1.0.1.
- c2f904d: `findState` from `@nielspeter/eess-md/rules/ledger` works when that subpath is the only thing a caller
  imports (bug 0711); it threw "called before eess-md's seam loaded" unless the package root had been
  imported first.
- c2f904d: A predicate's `test()` asked of an element eess-md cannot name (an element of a document's own lists,
  such as `doc.sections`, or one whose selection holds another just like it) is refused, as in 1.0.0, and
  the refusal now says what to write instead: put the predicate in a rule over the elements meant, on
  a builder that judges it (`<builder>(c).that().satisfy(p)`, such as `sections(c)` for a section), or
  ask `test()` of an element that builder's `select()` returned (bug 0696). `Predicate.test()`'s doc
  says a dialect may refuse an element it cannot name, and that its own docs say which. The 1.0 migration page names
  both, and files a change 1.0.0 left unnamed: in a document that opens with a byte order mark, every
  offset of `doc.root`'s nodes counts the mark, one more than 0.22's (bug 0697).
- Updated dependencies [c2f904d]
- Updated dependencies [c2f904d]
  - @nielspeter/eess@1.0.2

## 1.0.1

### Patch Changes

- 4c0393e: `links(…).select()` asks the engine for its links as tables, each document, block and section path
  written once (bug 0709): over 9,640 links the answer is 2.3 MB where it was 7.1 MB, and a select takes
  about 50 ms where it took about 190 (eess-md 0.19.0: about 130 for a first select). Every selected link
  is as before.
- 4c0393e: `resolveLink(link, corpus)` with the default options, on a corpus `corpus()` loaded, answers from what
  the engine answered for every link of the link's document and kept with the corpus (bug 0698): after the
  first call into a document a call costs about 2 µs (eess-md 1.0.0: about 95 µs; 0.19.0: about 2), flat in
  the corpus's size. The engine answers a batch of documents in one request; a pass over every link asks a
  few batches, however few documents hold links. Answers do not change, and each call hands out its own: an
  answer read from a file outside the corpus is asked again every time, as before; other options, and a
  corpus assembled by hand, are asked as before, and options the engine refuses are still refused. The
  kernel's `@nielspeter/eess/internal` gains the one mechanism dialects keep such answers with
  (`NativeKeptAnswers`, one method, `answer`).
- Updated dependencies [4c0393e]
- Updated dependencies [4c0393e]
  - @nielspeter/eess@1.0.1

## 1.0.0

### Major Changes

- 9a7a16a: `mentions(…).should().appearInTheCitedFile()` (plan 0648): a named code reference, as
  `` `pathSuffixIndex` (`src/index.ts:1`) ``, is red when its cited file no longer holds the name as a
  whole token. It needs `keepBackticks` and a pattern with `name` and `path` groups, each matched inside
  a code span, and no code facts. It claims the file holds the name, not that a cited line does.
  - A reference it cannot judge (a group that did not capture, a name or path outside one code span, a
    name that is not an identifier of two or more characters, a path matching several files, a
    reference to its own document) is a finding that fails even under `.warn()` and cannot be excluded.
  - A token is a run of ASCII letters, digits, `_` and `$`: a keyword, or a name inside a non-ASCII
    word, holds.
  - A broken path is reported by this rule and, if you run one, by a `pointers().resolve()` rule, each
    under its own id; that rule's waivers do not cover this one.
  - `pointers().resolve()` now resolves its in-repo step through the same classifier; its findings,
    its external roots and its fix are unchanged.
  - The unread-mention finding no longer names `beLinked`'s verdict: it reads "so this rule cannot
    judge it", and the image alt and title remedies no longer end "as a link".

- cbc8eed: **Breaking:** a document's `root` is now read-only. It is the parsed tree, deep-frozen, and documents of the same text may share it. Before, each document got its own mutable copy.
  - A write to `doc.root`, including an mdast utility that transforms a tree in place (`mdast-util-find-and-replace`, removing nodes during `unist-util-visit`, setting `node.data`), throws a `TypeError` such as `Cannot add property data, object is not extensible` (in strict-mode code; sloppy-mode code loses the write silently). Reading it, `mdast-util-to-string`, `mdast-util-to-markdown` and `mdast-util-to-hast` work as before. To transform a tree, copy it first: `structuredClone(doc.root)`.
  - Two documents of the same text may now share one `root` object, and may not: the sharing ends when the parse cache drops the tree. Key a per-document cache by the document, never by its `root`.
  - Code that only reads documents is unaffected and gets faster: copying every tree was the largest part of eess-md's own time. Building several corpora over the same files is about 21% faster; a single corpus about 6% (bug 0657).

- 2aa4585: `mentions(corpus, { pattern, keepBackticks: true })` reads inline code with its backticks kept, as a
  link's `text` already does, and gives each mention `codeGroups`: the names of the pattern's groups
  whose whole capture lies inside one inline-code span (plan 0647). A rule can then require a name to
  be written as code by checking `codeGroups`: a backtick escaped in prose can still make a pattern
  match a prose word, and `codeGroups` is what tells the two apart. Text the reading cannot see is
  searched with the backticks kept too, so a mention there is still reported as unread.
  `collectMentions(root, pattern, { keepBackticks: true })` takes the same opt-in, and the type
  `MentionReading` names it. Off by default: every existing rule reads as before.
- 6486ba9: The parse memo holds a corpus larger than 2^24 characters (bug 0666). A corpus read its documents in one order every time, and the memo dropped the least recently used entry, so once a corpus outgrew the memo a second corpus over the same files parsed every document again: 13.3 s again for a 25 M-character corpus, where it should cost almost nothing. `corpus()` and `corpusFromText()` now tell the memo how much text they are about to read; the memo grows to hold it, up to 2^25 characters (about 470 MB of trees at the 14 bytes a character measured). A corpus larger than that keeps what fits and parses only the rest again. Measured on a synthetic 25.1 M-character corpus: the second and third builds parse 0 documents, 0.8 s each, against 13.3 s before, and peak memory falls from 1.18 GB to 0.76 GB. Nothing a rule reports changes. `@nielspeter/eess-md/internal` gains `parseMemoStats()` and `parseMemoNotice()` for gates that rely on the memo staying warm.
- 6decf3e: A corpus or a file set whose `cwd` is an empty text is refused by name: `corpus({ cwd: '' })` (eess-md),
  and `files({ cwd: '' })` and the corpus eess-crossvalidate loads, now throw `… cwd is an empty text, which
names no folder: give the folder, or leave it out for the working directory`. An empty text names no
  folder; before, the walk read nothing there and the rules over it judged nothing, or refused a root that
  matched no file (finding 5993). A folder whose name is not UTF-8 is now read by its bytes, where it was
  passed over without a word.
- 6decf3e: **Breaking (@nielspeter/eess):** every rule of every dialect is judged by eess's native engine, a
  compiled library the kernel loads from its new dependency `@nielspeter/eess-binding` (0.1.0). No
  JavaScript engine is left to judge in its place. Verdicts, findings and reports are the same as
  before.
  - `@nielspeter/eess-binding` installs the library for your platform through its optional
    dependencies. This release ships it for Linux on x64 and arm64 with glibc, and for macOS on arm64.
    An install that leaves optional dependencies out (`npm ci --omit=optional`, `--no-optional`)
    leaves the library out too.
  - Where no library loads (another platform, such as Windows, macOS on Intel or Linux with musl, or
    an install without optional dependencies), every rule fails with an `ArchConfigError`,
    `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found, the
    platforms the release ships and what to do. No rule passes without being judged.
  - The library is loaded at the first rule a process runs, not when eess is imported.

  To migrate: run eess, locally and in CI, on one of those platforms with optional dependencies
  installed; in CI, a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one. Getting
  Started's "The native library" says how to check an install.

- 6decf3e: **Breaking (@nielspeter/eess-md):** documents are parsed, and rules judged, by eess's native engine,
  which `@nielspeter/eess` loads from `@nielspeter/eess-binding`; eess-md's remark and micromark
  parser is deleted. Verdicts, findings and reports are the same as before, and a document's `root` is
  the same mdast tree.
  - On a platform the release ships no library for, every rule fails with
    `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
    platforms the release ships.
  - How often, and in what order, your own functions (predicates, `satisfy()`) are called is not
    promised: the engine may ask one function over every element before the next. A pure function
    sees no difference; one that logs or counts its calls does.
  - Nine dependencies are dropped: `decode-named-character-reference`, `github-slugger`,
    `mdast-util-from-markdown`, `mdast-util-frontmatter`, `mdast-util-gfm`,
    `micromark-extension-frontmatter`, `micromark-extension-gfm`, `picomatch` and `yaml`. If your own
    code imports one of them without declaring it, add it to your own `dependencies`. `@types/mdast`
    is now a dependency, for the mdast types eess-md's declarations name.

- 6decf3e: **Breaking:** a rule whose `.excluding()` suppresses every violation it found now fails, with an
  unsuppressable configuration finding, unless the rule declares it with the new
  `.expectAllExcluded()` (bug 0233). Before, such a rule passed and said nothing, and a catch-all
  exclusion (`.excluding(/.+/)`) passed whatever the code did. Every builder of the family has the
  declaration (`TerminalBuilder` in `@nielspeter/eess`, and eess-ts's builders), so the change reaches
  eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate rules too.

  ```text
  this rule found 2 violation(s) and its .excluding() suppressed every one of them, so its pass
  reports nothing it found; an exclusion that matches everything would keep it passing whatever the
  code does. If each excluded finding is an exception you accept, declare it with
  .expectAllExcluded(); otherwise narrow the exclusions to the findings you mean to accept.
  ```

  What to do: on an allow-list rule (`modules(p)….should().notContain(…).excluding('the one file
allowed to')`) whose every current finding is an accepted exception, add `.expectAllExcluded()`
  after `.excluding(…)`; a finding no exclusion matches still fails the rule. A rule that finds
  nothing, or whose exclusions leave a finding, is not affected. `silent()` does not stand in for
  the declaration.

- 6decf3e: `adrEnforcement`'s `adr/citations-resolve` no longer reads a dotted name in a Mechanism cell as a cited file (bug 0447). A backticked name is a file when it has a `/`, starts with a dot, or ends in a file's extension (`vitest.config.ts`, `package.json`); `` `it.skip` ``, `` `describe.each` ``, `` `process.env` `` and `` `1.2` `` were reported as missing files. A missing path is still reported. A caller that turned `verifyCitations` off for these false reports can turn it back on.
- 6decf3e: In a Markdown document that opens with a byte order mark, every offset counts the mark (bug 0669), so what eess-md reads at an offset is the node it names: an escaped `\[x]` is text, not a task box, and a link's text and the place a fix is written are the link's. Offsets were one character early in such a document. A column on line 1 still does not count the mark.
- 6decf3e: `CorpusOptions.ignore`'s documentation says what it does (bug 0673): an ignored path is not loaded as a document and stays in `fileIndex`, so a link into it resolves and a fragment on it is reported as not judged. The only folders never walked are the built-in ones (`node_modules`, `.git`, `dist`, `coverage`, `.output`, `.nuxt`, `.vercel`). It said the folders were never walked. The README's example no longer lists built-in folders under `ignore`.
- 6decf3e: A table inside a list item or a blockquote is one of the document's tables (bug 0292): `doc.tables`, `rows()`, `matchTableRows`, `haveTable`, `haveTableRowsSatisfying`, `adrEnforcement` and eess-crossvalidate's ADR table lookup now read it, under the headings open where its container is. Before, its rows reached no rule, so a broken citation in a quoted Enforcement table passed. The top-level tables come first, so a reader that takes the first matching table takes a top-level one where one matches. Expect findings on rows of such tables, and an ADR whose only Enforcement table is quoted no longer reported as having none.
- 6decf3e: **Breaking:** `corpus()` and `corpusFromText()` freeze no document unless you name its folder in `frozen` (bug 0497, ADR-022 clause 1). Built without `frozen`, a corpus froze every document under `**/completed/**` or `**/archived/**`, two folder names of one working method; a caller whose history lives elsewhere got nothing frozen, and one whose `completed/` is not history got it frozen anyway.

  What changes for a corpus built without `frozen` over such a folder: its documents are live, so `pointers().areLive()` and every rule over live documents examine their code pointers (a stale pointer there is now a finding), `links().haveLiveTargets()` keeps a link into one, `beLinkedBack()` asks one to link back, and `areFrozen()` selects none. To keep the old reading, name the folders: `frozen: ['**/completed/**', '**/archived/**']`. A named glob is judged, as before (bug 0499): one that marks none of the corpus's documents is refused unless it is named in `expectEmptyFrozen`, so name only the folders your corpus holds.

- 6decf3e: **Breaking:** `corpus()` and `corpusFromText()` refuse a root that matches files but no Markdown document, beside a root that loads, as they refuse a root that matches no file (bug 0478). Such a root contributed nothing and nothing said so: `corpus({ roots: ['docs/**', 'adr/*.txt'] })` loaded `docs/` alone. The `ArchConfigError` names it: `corpus root 'adr/*.txt' matches files but no Markdown document`.

  To migrate, correct the glob, or, where the root holds no Markdown on purpose (a code glob such as `src/**` listed beside the documents), name it in `expectEmptyRoots`: `corpus({ roots: ['docs/**', 'src/**'], expectEmptyRoots: ['src/**'] })`. The declaration expires as before: once the root loads a document, it is refused until the name is removed. A corpus whose every root loads nothing is not refused.

- 6decf3e: **Breaking:** a section answers to the name a reader sees as well as to its name as written (bug 0681). `` ## `Context` ``, `## <a id="ctx"></a>Context` and `## Context <!-- note -->` are each the section `Context` for `haveSection`, `areNamed`, `areInSection`, `haveSubsection`, a field or a table read in a named section (`haveTable`, `matchTableRows`, `inSections`), and the ADR preset's Enforcement table: the heading's text with inline code read by its value, and raw HTML, images, breaks and footnote references left out, the reading link fragments already take. Only the name as written matched: `haveSection('Context')` reported `missing section "Context"` for a section the reader sees, and `sections(c).that().areNamed('Context').should().notExist()` examined nothing and passed.

  What changes: a rule that names a section now finds the ones written with markup, so a `notExist()` rule can report a section it passed over, and a missing-section finding for such a heading goes away. A section's `name`, its `sectionPath` and every name a finding or a view carries are unchanged, still the text as written; a name written with the markup (``areNamed('`Context`')``) still matches.

- 6decf3e: `honestyAtClose` reports `ledger/state-outside-header` for a document whose header (its preamble and first section, where the state is read) holds no `State:` line while a later line does (bug 0120). Such a record read no state, so its state/folder check never ran, and nothing said so. The finding names the line. Move it into the header, above the second `##` heading; if it is not the record's state (an option's or an example's), add the record's own `State:` line to the header; list a document that is not a record in `boardFiles`.
- 6decf3e: Under `mentions(corpus, { pattern, keepBackticks: true })`, a mention eess-md cannot read is shown to a predicate with its `codeGroups` unknown, as its `inCode`, `link` and `span` already are (bug 0679). A predicate that reads `codeGroups` on such a mention cannot judge it, so the rule reports the mention as unread, whichever way the predicate selects. It read `undefined` there: a predicate requiring a group in code decided the mention out, and the rule examined nothing and passed. Without `keepBackticks` no mention has `codeGroups`, and nothing changes.
- 6decf3e: **Breaking:** legacy names and compatibility copies are removed. None of them did anything the form
  named below does not:
  - **@nielspeter/eess-ts:** `/presets` no longer re-exports the kernel's preset seam. Import
    `dispatchRule`, `finishPreset`, `validateOverrides` and the types `PresetReportOptions`,
    `ReportMode`, `CollectResult`, `RuleSeverity`, `PresetBaseOptions` and `PresetDelivery` from
    `@nielspeter/eess-ts`; the presets themselves stay on `@nielspeter/eess-ts/presets`.
  - **@nielspeter/eess-md:** the type `TableRowContext` is removed; write `MdRow`, which it was.
    `/internal` no longer exports `unterminatedFence`, `SetAside` or `ParseMemoStats`.
  - **@nielspeter/eess-mermaid:**
    - `fromDiagram()` and its types `BridgeOptions`, `BridgeOutput`, `BridgeRule`,
      `BridgeRuleAllowedEdge`, `BridgeRuleForbiddenEdge` and `BridgeRuleInheritance` are removed. Bind
      a diagram to code with eess-crossvalidate's `diagramMatchesCode`.
    - `MermaidUnitParseError` is `MermaidParseError`, and its message starts
      `eess-mermaid parse failed:` where it started `MermaidUnit parse failed:` (so do the findings
      that quote it, in eess-mermaid and eess-crossvalidate). It is exported from the root only.
    - The command line no longer looks for `mermaidunit.config.ts` or `mermaidunit.config.js`; name
      the file `eess-mermaid.config.ts` or `eess-mermaid.config.js`.
  - **@nielspeter/eess:** `/internal` no longer exports 14 names nothing in the family imports
    (`commentSuppressionNotice`, `suppressionNotice`, `SharedCliConfig`, `assertHomogeneous`, `kleene`,
    `negatedTest`, `negatedTwoValued`, `combinedTest`, `matcherOf`, `Door`, `nativeFiltered`,
    `nativeExecuted`, `NativeRunState`, `NativeFilterContext`), nor the 41 helpers the TypeScript
    engine shared through it, whose work the native kernel now does: `activeNotice`, `assertionLessViolation`, `bold`, `commentSuppressions`, `countDeclaredGlobs`, `cyan`, `dim`, `disambiguateIdentities`, `discoverIdentityRoot`, `discoverNamedRepository`, `escapeGitHub`, `evaluateConditions`, `globTextFault`, `gray`, `hashViolation`, `identityCollisions`, `isAnchored`, `isFaultPosition`, `isProjectRelative`, `isSilent`, `marksAssertsCardinality`, `normalizeIdentityText`, `notExistCondition`, `pathSuffixIndex`, `portableSubjectOf`, `portableTokens`, `recordCommentSuppression`, `recordEdgeCoverage`, `red`, `remedyRepeatsMessage`, `repoRelativeCorrection`, `resetDiffDisclosureForTests`, `resetIdentityCollisions`, `severityFor`, `toPortablePath`, `toPosix`, `undecidedViolations`, `uniqueByCondition`, `UNSUPPRESSABLE_MECHANISMS`, `walkFiles` and `yellow`.
  - **@nielspeter/eess-crossvalidate:** a diagram that does not parse is reported with the new
    message above.
  - **@nielspeter/eess-crossvalidate** and **@nielspeter/eess-gherkin** ship these breaks to whoever
    installs them, through their dependencies on the packages above.

  To migrate: a rule file or tool that imports one of them fails to load or compile, naming it;
  change the import or the name as above. Verdicts do not change.

### Patch Changes

- Updated dependencies [092c257]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
  - @nielspeter/eess@1.0.0

## 0.19.0

### Minor Changes

- fa31494: **Breaking (@nielspeter/eess):** a check whose input loaded nothing reports it instead of passing over nothing (spike 0640; bugs 0477, 0584, 0594).
  - A `Selection` carries `sourceEmpty: true` when the source it was selected from loaded nothing at all. The kernel's and eess-ts's `select()` set it: a builder whose `sourceEmpty()` says so (eess-md's builders over an empty corpus), and an eess-ts project that loaded no source file. A hand-built selection without it is unchanged.
  - `correspondence()` over such a side reports the empty source, once, as an unsuppressable finding: under the rule when the join examined nothing, as `emitter/source-empty` beside what it did examine. Two loaded sides that select nothing still pass, as an absence join over nothing does.
  - eess-crossvalidate: `diagramMatchesCode`, `adrCitationsResolve` and `embeddedDiagramsMatchCode` over an empty corpus or project report the empty source, once per preset; they passed. `scenarioTestsResolve` and `scenariosCovered` report a project that loaded no source file even under `expectEmpty: true`, and `scenarioExemptionsCurrent` reports it beside the exemptions it counted; all three passed.

  To migrate: a run that turns red here was passing over an input that never loaded. The finding does not yet name which input (bug 0641): check each input the rule or preset takes (the tsconfig's `include`, the corpus roots, the diagram) and fix the one that loaded nothing, not the declaration. A selection you build yourself is unchanged; set `sourceEmpty: true` on it when your loader found nothing.

- e651544: **Breaking (@nielspeter/eess):** an unsuppressable configuration finding, or a configuration error, now fails the three kernel paths that used to let it pass (bugs 0577, 0586, 0595). Each was a false green.
  - A preset under `report: 'warn'` (`finishPreset`) throws every finding that carries `bypassFilters`, as a builder's `.warn()` already did. It used to print such a finding and return, so the run exited 0. Ordinary violations under `warn` are still printed and returned. Every preset in the family ends in `finishPreset`, so this reaches every dialect's presets.
  - `collectViolations` rethrows anything a rule's `check()` throws that is not an `ArchRuleError`: an `ArchConfigError` such as an unknown report mode, or a bug in the rule. It used to return no violations for a rule that refused to run. It now recognises an `ArchRuleError` by its structure (`isArchRuleError`), so a second kernel copy's violations are kept instead of dropped.
  - `generateBaseline` still writes the baseline for every finding it can accept, then throws an `ArchRuleError` naming each configuration finding it left out, as `eess-ts baseline` writes, prints and exits 1. It used to leave them out without a word.

  To migrate: a run that turns red here was reporting green over a broken instrument; fix what the finding names. eess-ts's own `collectViolations` and `generateBaseline` are unchanged.

### Patch Changes

- Updated dependencies [fa31494]
- Updated dependencies [e651544]
  - @nielspeter/eess@0.12.0

## 0.18.0

### Minor Changes

- 52cdf55: `haveSection(name, { satisfying: p })` (plan 0582, proposal 026 ask A): a document has at least one section of the name that satisfies a section predicate, such as `sectionsWithCodePointer()`. It works in both phases of `docs()` and on `predicateHaveSection`, for `satisfy()`, `not()` and `inDocuments()`. As a condition, a document with no such section is `missing section "…"` as before, and one whose sections of the name all fail the predicate gets one finding, at the first of them, naming each; a pointer under another heading does not count. A section the predicate cannot judge leaves the document undecided (ADR-021): the cause is reported at its own line, unsuppressably, only where no other section decides the document, and the predicate's `test()` refuses it. Without the option, `haveSection`'s descriptions and messages are unchanged.
- 971e9d5: New on the root (plan 0636, proposal 026 ask B): `sectionsWithContent()`, `sectionsWithCodeBlock({ lang? })`, `sectionsWithListItem()`, `sectionsWithLink()` and `sectionsWithCodePointer()`, the section predicates behind `sections().haveContent()`, `haveCodeBlock()`, `haveListItem()`, `haveLink()` and `haveCodePointer()`. They compose with `and()`, `or()` and `not()` and lift through `inSections()`, so a rule can be limited to elements in a section that cites code: `inSections(and(sectionsAtDepth(2), sectionsWithCodePointer()))`. `sectionsWithCodeBlock`'s `lang` is compared in any letter case (ADR-019), and `sectionsWithLink()` is undecided on a section whose only links are HTML links eess-md cannot read, reported at each site (ADR-021). `SectionCodeBlockOptions` is unchanged and still exported.

## 0.17.0

### Minor Changes

- a55b355: **Breaking:** `corpusFromText` no longer refuses a waiver directive. It registers its texts with the kernel (ADR-024), so a `<!-- eess-exclude … -->` in a text corpus applies, warns and is promoted exactly as it would on disk (bug 0520). A record that holds a directive it never meant to apply can now be read from text; read one record's field with `corpusFromText` + `resolveFieldValue` (proposal 028, ask 2).

  Its default `root` changes from `/__eess_text_corpus__` to `/__eess_text_corpus__/<hash>`, named by the map's content: equal maps share a root, different maps never collide. The docs have always said not to assert on `file` for a text corpus; a test that did must set `root`.

  These now throw an `ArchConfigError` where they passed before: a caller-set `root` reused with other texts, a `root` that overlaps another text corpus's root (two spellings of one root included), a relative `root`, and a `root` under or above `/__eess_text_corpus__`. Leave `root` unset unless a test asserts on `file`.

  `@nielspeter/eess-crossvalidate` takes eess-md as a peer and runs correspondences over its documents through the kernel; it needs the kernel that reads registered text, which its own release in this train brings (its changeset names the remedy for an older one).

### Patch Changes

- Updated dependencies [a55b355]
  - @nielspeter/eess@0.11.0

## 0.16.0

### Minor Changes

- e9d84f9: **Breaking:** `honestyAtClose` compares a state written under another label in a record's header with
  the state it reads, and reports a disagreement as `ledger/states-disagree`, naming every such line.
  `**State:** Draft` beside `## Status: Done`, `**Status:** Done` or `Status: Done` was green before
  (the record also said it was done, under a label the preset does not read) and is red now. A record
  in a done folder that was red as `ledger/state-folder-mismatch` can now be red as
  `ledger/states-disagree` instead, at the other label's line: filters on the rule id see the move.

  Only a whole value counts under another label: cleaned of markup, cut at the first `—` or `–`, a
  trailing period dropped, it must be a state word. `**Phase 1:** Done (40/40 pages)`, a value that
  agrees, and a plain label on a later line of a list item's paragraph (the history a record keeps in
  its State bullet) stay quiet; `docs/markdown.md` lists the shapes that do. A record that writes a
  second state under another label on purpose aliases that label or rewords the line. (Bug 0627.)

- 101199d: New: `resolveFieldValue(doc, options)` reads one document's labelled value as `haveField` decides it (plan 0624, proposal 028's ask 1). It returns a `FieldReading`, one of: `value` (the split `values`, `line`, `label` as written, `form`, and `notes` for disagreeing prose or a label in a form not read); `absent` (with `haveField`'s message and no line, a section region whose section the document lacks included); or `unreadable` (the causes: a conflict, an empty value, a label only in a form not read, code, a value outside the region). Only `value` carries a value. Its values are the value as `haveField` reads it, before any `oneOf`. It is not a rule, so an exclusion comment does not apply. Its options type, `FieldReadingOptions`, refuses a `oneOf`, so a `haveField` spec that carries one does not compile as its options; an empty label or alias, `forms: []`, a malformed region or a `oneOf` that gets past the types is an `ArchConfigError`. `haveField`'s own output is unchanged, pinned by a golden table of its decisions. The docs gain a "which reader" table beside it: `fields()`, `predicateHaveField`, `findState` and `resolveFieldValue`.

## 0.15.0

### Minor Changes

- 907173c: **Breaking (@nielspeter/eess-md):** an indented line that looks like a heading no longer ends a field header (bug 0622). `fields(c, { …, region: 'header' })` ended the header at the first line like `## Notes`, including one indented by four spaces or a tab, which CommonMark reads as code or as a paragraph's continuation, never a heading. A value rule over the header then passed without judging the field below it, while `haveField` read that field as present in the header. A line now ends the header only with at most three spaces before its `#`, as at the top level, so a header value rule can newly report a value it skipped. `haveField(…, { region: 'header' })` moves the header's end the same way: a field below such a line is no longer "outside the header", and a second value below it is now "given twice". To migrate: a finding this reports was a value never checked; correct it. To keep the old end, write the line as a heading with at most three spaces before its `#`.
- 52ba2d4: **Breaking (@nielspeter/eess-md):** `honestyAtClose` reports two state lines that disagree (bug 0623). It judged a record by the first `State:` line in its header region, so a live plan holding `State: Draft` then `State: Done` and an open box passed, while the reverse order reported the record. Any line in the header region that opens with the label counts, an out-of-vocabulary value included, so two lines whose states differ are now `ledger/states-disagree`, at the first that disagrees (`State is given twice (line 3 'Draft', line 4 'Done'); keep one`), reported before the record is placed, as an unreadable state is. Two lines that agree read as before. A corpus with such a record can newly go red. The state/folder check reports it before reading either line; the box checks still read the first, so keeping one state can bring out a box finding. To migrate: keep the one state the record means; if the second line is prose that opens with the label (`State: kept in Redis`), reword it, as the finding's remedy says. `findState` is unchanged and still returns the first state line; its documentation now says how its reading differs from `haveField`'s.

### Patch Changes

- Updated dependencies [c9990ed]
  - @nielspeter/eess@0.10.1

## 0.14.0

### Minor Changes

- 2a818a9: **Breaking (@nielspeter/eess-md):** a link's `#fragment` is judged on every target, and a fragment `resolve()` cannot judge is reported (bug 0575). Released with the fragment check of bug 0136:
  - A Markdown file the corpus did not load is read for its anchors alone, so `[x](../outside/notes.md#gone)` is red when `notes.md` has no such heading.
  - A line fragment (`#L5`, `#L5-L9`, `#L5C3`) on a file that is not Markdown, or after `?plain=1` on a Markdown file, is judged against the file's lines and the line's columns: `broken fragment: … is past the end of src/a.ts, which has 31 lines`.
  - A fragment on a directory link is judged against the page the anchor rule names for a directory, a new optional `AnchorRule.directoryPages`, tried in order (`['README.md']` under `githubAnchors`), loaded or not.
  - Anything else (a fragment on a file the corpus ignores, on a file that is not text such as a PDF or an image, an anchor on a text file that is not Markdown, a directory with no such page, or a hand-built link from a document the corpus did not load) is one `md/fragment-not-judged` finding per target file and cause, naming the links it covers. It is unsuppressable: `.excluding()`, `.warn()`, an exclusion comment and a baseline do not hide it. The rule id is exported as `FRAGMENT_NOT_JUDGED`, and `NotJudgedReason` names its causes.
  - `FragmentVerdict` gains `out-of-range` and `not-judged`, and `resolveLink()` sets `fragment` on `not-in-corpus` and `directory` targets too.

  The moved-link fix (`resolve()` and `beLinkedBack()`) carries a fragment over only when the new target holds it, writes the new destination in `<…>` where a space or a parenthesis needs it, and offers no fix when the document, read again with it applied, would not hold the link (bug 0567: `[b](./new dir/b.md)` was text, not a link, and the run went green).

  The fix is also kept only when the new URL resolves to the file it names, so a folder name holding `?` or `%` gets no fix.

  Migration: a fragment on a PDF, an image or another file that is not text is now a finding; link the file without the fragment. An anchor on a text file that is not Markdown is one too; link it without the fragment, or as a line (`#L5`).

- 1eec67d: **Breaking (@nielspeter/eess-md):** a link only one reading of a line-1 `---` block holds is reported (bugs 0572, 0610, 0611, 0612; spike 0613). eess-md reads the block either as front matter, as GitHub and VitePress render it, or as Markdown, and examined only that reading's links, so a broken link the other reader follows passed: a body reference whose definition sits in the block, a body definition behind a block one of the same label, an `<a href>` in a YAML value, and a body link a fence, comment or `<pre>` opened in a YAML value would swallow. Each internal link only the other reading holds is now an unsuppressable `md/link-one-reading-holds` finding (exported as `ONE_READING_LINK`) on every `links()` rule whose predicates reach it, naming the link and which reading holds it; it is not an element, so no condition or `correspondence()` can pass on it, and `links().select()` refuses when it reaches one. An HTML link the other reading cannot read is `md/unread-link`. Ordinary front matter adds nothing (a URL in a YAML value is metadata); across 2,177 Markdown files measured, only test fixtures hold such a link. A link in that position is reported even where it resolves, since the two readers disagree whether it is there; each finding names its remedy (move the link or its definition out of the block, remove one of two definitions of a label, or close in the block what it opens), and each is measured to clear it. An unquoted `<a href=…/…>` in an otherwise valid YAML value is now an unread-link finding; quoting the value clears it for an external `href`, and an internal one then needs moving out of the block. The document's structure is unchanged.
- 7a6fecb: **Breaking (@nielspeter/eess-md):** a link's `#fragment` is checked (bug 0136). `links().should().resolve()` used to throw the fragment away, so `[x](./b.md#gone)` with `b.md` present, and `[y](#nowhere)`, passed. On a loaded corpus document, or on the linking document itself, a fragment that names no anchor is now reported (`broken fragment: … is no heading or anchor in docs/b.md under the GitHub anchor rule`, with the nearest anchors on the finding's `Fix:` line, so a baseline entry holds when the target's other headings change), and so is one whose percent-encoding does not decode. Every link form is judged, an `<a href="#…">` in raw HTML included. The comparison is exact after decoding, letter case included. A fragment naming the `id` of an element the rule does not count says so. A line fragment after `?plain=1` (GitHub's source view) is not judged.

  A document's anchors are every heading at any depth plus the HTML anchors its renderer keeps, under the linking document's renderer's rule, a new `LinkResolveOptions.anchorRule` (type `AnchorRule`). The default is the new export `githubAnchors`, github.com's renderer's: `github-slugger`'s heading ids (a new dependency of eess-md), each also reached as `user-content-…`, and `id` or `name` on an `<a>`. `resolveLink()`'s `document` and `self` targets carry the verdict as a new optional `fragment` field (type `FragmentVerdict`). `haveLiveTargets()`, `beLinkedBack()` and `mentions()` do not read it. `resolveLink()` throws `ArchConfigError` when an `anchorRule` gives other than one id per heading; no URL makes it throw.

  Migration: a corpus published by another renderer passes its rule as `anchorRule`; a static site whose ids differ from GitHub's would otherwise see false reds on correct links. Fix each reported fragment, or the heading it names. A fragment on a file the corpus did not load, or on a directory, is not judged yet; that ships in the same release (bug 0575).

- a86c772: **Breaking (@nielspeter/eess-md):** a mention inside a readable `<a href>…</a>` is linked to the tag's target (bug 0601). `mentions()` used to report it `md/unread-mention`, cause `html-link`, though `links()` reads that `href` since plan 0580: an unsuppressable finding asking the author to rewrite a link that works. It is now linked, as text in a Markdown link is, so `beLinked()` passes it, `areLinked()` selects it, and its `link` carries the tag's URL, the `<a>`'s text and where `resolveLink` takes it. An `<a>` its paragraph never closes is still reported unread. A rule that counted those unread findings sees fewer.
- 4aabc59: **Breaking (@nielspeter/eess-md):** a label's letters are Unicode letters (bug 0604). `## Größe: F7` used to end a record's header, because the field-heading shape read only ASCII letters, so a `fields()` rule over `region: 'header'` silently skipped every field below it, and a value continued over lines ran on into a plain `Größe: F7` below it. Both shapes now read Unicode letters and their combining marks (`\p{L}`, `\p{M}`), so a non-ASCII field heading continues the header and a non-ASCII plain label ends a value, as their ASCII twins do. `honestyAtClose` reads a record's state below such a heading too, so a closed record outside its done folder, which it passed, is now `ledger/state-folder-mismatch`. A rule over a corpus written in another language can newly go red: it now judges fields it used to skip.
- 8696718: **Breaking (@nielspeter/eess-md):** `pointers().should().resolve()` counts a file's lines as a pointer numbers them (bug 0561). A final newline ends the last line rather than starting one, and an empty file has no lines. It used to count one more line for every file ending in a newline, so a pointer to the line after the last passed, and the stale message gave the wrong count: a two-line file "has 3 lines". Now such a pointer is reported stale, with the file's real count, for files in the repository and under `externalRoots` alike. To migrate: a pointer this reports cited a line the file does not have; point it at the line you meant.
- fcb3951: **Breaking (@nielspeter/eess-md):** a reference-style link is a link (bug 0558). `links()` now reads `[text][label]`, `[label][]` and `[label]` wherever the label has a definition (`[label]: url`), with the definition's URL. A label matches its definition as the CommonMark spec says, by Unicode case fold, the first matching definition used. Each such link carries `.definition` (its label and line; a new optional field on `MdLinkRef`, with a new type `MdLinkDefinition`). Every `links()` rule sees them (its selectors, its conditions, `.select()` and so any `correspondence()` built on it, and `examined`), and four change visibly:
  - `.resolve()` reports a broken one once, at the definition's line, however many references use it ("… (the definition of [label])"), with at most one fix over the definition's URL. It used to pass them unread, and `examined` left them out.
  - `.beLinkedBack()` counts a link back written as a reference, which it used to report as missing; and a reference-style link in a declaration now needs its own link back, like an inline one.
  - `.areLabelled()` selects a declaration's reference-style links, and the declaration finding "holds reference-style links, which eess-md does not read", with its `(reference links)` element, is gone.
  - `sections().haveLink()` holds for a section whose only link is reference-style, in both its selector and condition form.

  A `.resolve()` or `.beLinkedBack()` finding about a reference-style link sits at its definition's line, and an exclusion comment for it goes above the definition, not the reference; every other rule reports a reference-style link at its own line, as it reports an inline one.

  To migrate: a broken reference this now reports was always broken; fix the definition's URL. An `.excluding()` that sanctioned a `(reference links)` declaration finding has nothing left to match; remove it.

- 1a2c181: **Breaking (@nielspeter/eess-md):** an HTML link eess-md cannot read (`md/unread-link`) is undecided
  evidence, not missing evidence (plan 0580, Phase 3). Where such a link is the only one that could
  answer:
  - `sections().should().haveLink()` reports the link as `md/unread-link` at its line, which nothing can
    suppress, instead of "section … holds no link";
  - `sections().that().haveLink()` reports it and neither selects nor drops the section, and its
    `.select()` refuses, as a configuration error naming the site. In this position the finding is
    the rule's own undecided finding (ADR-021), under the rule's id rather than `md/unread-link`, with
    the remedy in its message;
  - `links().should().beLinkedBack()` reports the target's unread link instead of "… does not link
    back";
  - `areLabelled()` no longer calls a label "empty" when its list holds only an unread link.

  Each site is reported once per rule (two sites on one line with the same remedy are one finding,
  cleared by the one remedy). To migrate: write the HTML link so eess-md can read it (the
  finding's remedy says how), or in Markdown. A rule that suppressed a "holds no link" or "does not link
  back" finding for such a section will now see an unsuppressable one.

- 7ba8bbe: **Breaking (@nielspeter/eess-md):** a line-1 `---` block is judged by what its own lines hold in the whole document's Markdown parse (bugs 0566, 0410, 0565). Not yet judged: a definition in the block that a reference in the body uses (bug 0572). It is front matter only when it is a valid YAML mapping holding no task box and no link into the repository, as before; a reference-style link now counts when its definition sits in the body, not only in the block. A broken reference in front matter whose definition is in the body used to pass unread; it is now checked. The same rule reads `tags: [adr]` as Markdown when the body defines `[adr]` with an internal URL, so such a document shows the block as a section and its link is checked.

  When the heading a `haveTitle()` finding names starts inside a block read as Markdown, the finding says why: "it is in the line-1 `---` block, read as Markdown, not as front matter, because" its YAML does not parse (the error and its line), it is not a YAML mapping, it holds no key, or it holds a task box or a link into the repository (its line). It used to name only the heading.

  To migrate: a document now reported this way holds front matter a Markdown reader would read as Markdown; fix the YAML, or move the link out of the block, or rename the body definition so the block's value is not a reference to it.

- 39ee7eb: **Breaking (@nielspeter/eess-md):** `links()` reads an `href` in raw HTML (plan 0580, Phase 2). Every
  `<a>` and `<area>` with an `href`, in an HTML block or inline, any letter case and any quoting, is a
  link at the line its `href` sits on, its value decoded: `.resolve()` checks it, `.beLinkedBack()`
  counts it, `sections().haveLink()` sees it, and `examined` counts it. It is read as GitHub renders it;
  `:href`, `v-bind:href`, `data-href` and `xlink:href` are not read. A broken one was green before and
  is now red. To migrate: fix the target, or the `href`. Also new: its `.text` is the text a reader sees
  in the element; an inline `href` is declared by `areLabelled()` and `areInSection()` as an inline link
  is, so a label whose only link is an `href` now declares it; and an `<a>` inside a Markdown link's
  text is a second link.

  An HTML link eess-md cannot read is now reported as `md/unread-link` (exported as `UNREAD_LINK`),
  which `.excluding()`, `.warn()` and a baseline cannot hide, wherever the rule's predicates reach it: a
  tag a blank line cuts inside its block (remove the blank lines), a tag that never closes in its block
  (close it), and an `<a>` the Markdown parser reads as text because an unquoted value holds a `/`
  (quote it). `.select()` on a `links()` rule that reaches one refuses, as a configuration error naming
  the site, rather than hand it to `correspondence()` without it.

  `sections().haveLink()` and `.beLinkedBack()` still read a section or a target whose only link is
  unread as having none; Phase 3 makes that undecided.

- a86c772: **Breaking (@nielspeter/eess-md):** `mentions().select()` refuses when its predicates reach a mention it cannot read (bug 0600): one inside a raw HTML block, an HTML link, a reference-style link's text, a definition's title or an image's alt or title. It used to return the selection without it, so a `correspondence()` built on it was short and said nothing. It now throws the kernel's undecided-selection error, naming each mention's line and where it sits, as `links().select()` does for an unread HTML link. A selection that reaches none is unchanged. Migration: move the mention out of the construct the error names, or narrow the selection with a predicate that leaves it out.
- 58b8f20: **Breaking (@nielspeter/eess-md):** eess-md reads HTML tags and attributes in one place now (plan
  0580, Phase 1). Three fixes, each of which can change a rule's verdict:
  - **`mentions()` decides which `<a>` is a link the way HTML does** (bug 0593). An `<a data-href>` or
    `<a title="see href=…">` is no link, so a mention in it is plain text and is judged linked or not,
    as any text is. An `<a title="a>b" href="…">` is a link, so a mention in it is reported as unread
    (`md/unread-mention`) instead of being called "not a link". `<a :href>` is not a link either,
    because GitHub removes the attribute.
  - **A rule over only unread mentions reports them and nothing beside** (bug 0602). Before,
    `.should().beLinked()` added the generic "this rule examined zero units" finding next to them, and
    `.should().notExist()` marked its receipt `declaredEmpty`.
  - **A block of only HTML comments is invisible to `mentions()` and to `sections().haveContent()`**,
    including two comments on one line and the `<!…>` and `<?…>` forms HTML treats as comments, such as
    `<!DOCTYPE html>`. Text between two comments is seen: before, `haveContent()` called
    `<!-- a --> text <!-- b -->` empty.

  To migrate, each of these can change a verdict:
  - A section that holds only a doctype or a processing instruction now fails `.should().haveContent()`,
    as a section of only comments did; text written between two comments now counts; a comment left
    open to the end of the document hides what follows it, so a section holding only `<!-- a` is empty
    and a mention in it is not read.
  - A mention inside `<a data-href>`, `<a v-bind:href>` or `<a xlink:href>` is now judged as plain
    text; one inside a bare `<a href>` (no value) or `<a title="a>b" href>` is now reported as unread.
  - `<!-->`, `<!--->` and a comment closed by `--!>` are comments, as in HTML, so a block of only those
    is invisible.

  eess-md now depends directly on `decode-named-character-reference`, which micromark already
  installed, to decode a reference in an attribute's value.

### Patch Changes

- d810227: A finding about a reference-style link names its definition's label as the source writes it, escapes and entities kept (`(the definition of [a\*b])`, not `[a*b]`), so an author can search for it (bug 0558). `MdLinkDefinition.label` holds that form.
- c7dbd2d: A link's autofix rewrites its URL, and is applied once however many rules propose it (bugs 0563 and 0564).
  - eess-md: an inline link's fix span starts where its destination does, after the `](` that closes its text. It used to be the last match of the decoded URL in the link, so a title holding the same text (`[x](./old.md "./old.md")`) got the fix and the URL stayed broken. A destination the source does not write as the parser reads it (an escape, an entity) now gets no fix rather than a guess, and an autolink (`<https://…>`) carries no URL span (`MdLink.urlStart`/`urlEnd` undefined), since no fix rewrites one.
  - eess (kernel): `applyFixes` treats identical fixes (one file, one span, one replacement) as one edit, applied once. Two rules that find one broken link, such as `resolve()` and `beLinkedBack()`, used to cancel each other's fix, so `--fix --apply` skipped both. Fixes that overlap and differ are still all skipped. `ApplyResult.applied` counts distinct edits.
  - eess-ts: `eess-ts check --fix --apply` applies such a fix, and reports it once.

- 0676e17: A local link with a query string resolves to its file (bug 0583). `./logo.png?raw=true` and `./a.md?plain=1` were reported as broken links beside `logo.png` and `a.md`, because the resolver cut a URL at `#` only. A URL's path now ends at its first `?` or `#`, as GitHub reads it; a URL that is only a query names the document itself, as a pure `#anchor` does; and a moved target's fix keeps the query and the fragment. A `?` that is part of a file name is written `%3F` and still resolves.
- Updated dependencies [c7dbd2d]
- Updated dependencies [4aabc59]
- Updated dependencies [efd91e5]
  - @nielspeter/eess@0.10.0

## 0.13.0

### Minor Changes

- 8e1c2b3: A mention's link says where it points (plan 0549): `link.text` is the link's whole text, `link.target` is where it resolves (`resolveLink`'s cases: external, self, document, not-in-corpus, directory, missing), and `link.offset` is where the mention starts in the text. `mentions(corpus, { pattern, resolve })` takes the resolve options a `links().resolve()` rule takes. `areLinked()` selects the mentions that sit in a link. With them, a `correspondence()` between your linked mentions and your records checks that a link opens the record it names; `areInTitleLinks({ linkPrefix, titlePrefix })` holds for a mention in a link whose text is its target's title, so a board row quoting another record can be left out of that join. `collectMentions` returns `MdMentionMatch`, with the link's URL only. None of this has been released before, so nothing that shipped changes.
- 10a7183: `beLinked({ fix })` fixes a plain mention (plan 0550): when exactly one record, across every source you declare, holds the mention's key, the finding carries a fix linking it there, which `eess-ts check --fix` lists and `--fix --apply` writes. Anything else is refused, and the finding says why: no record or several, an undefined key, inline code, a `!` or `]` before it, a target no link destination can hold or outside the repository, a mention whose source text is not as written, or `foreign`, your pattern for another project's name, matching in the text around it. `foreign` is required and checked when `beLinked()` is called. Two configuration findings, `md/mention-fix-config`, report a fix that could link nothing. New exports: `MentionFix`, `BeLinkedOptions`, `MENTION_FIX_CONFIG`, and `MdMentionSpan` for a mention's new `span`, its place in the source; the kernel's `Selection` type is re-exported.
- ad032aa: `docs().should().agreeWithPath({ path, title, normalize? })` (proposal 017, block 16): a value read out of a document's own path and the same value read out of its title agree, such as a record's number in its file name and in its H1. Each pattern's named group `value` is the value (a pattern without one is refused at the call), so an alternation reads either form of a title; a value that is not there or is empty is never a value, so two sides that read nothing do not agree. A document whose path, title or title's value cannot be read is reported, never skipped; a pattern that reads nothing across the selection is one finding that no suppression removes, not one per document. The rule's `examined` is the documents selected, as for `agreeWithFolder`. Additive: one method and one type, `AgreeWithPathOptions`.
- 75df1b7: `mentions(corpus, { pattern })`: every match of your pattern in a document's text, with `beLinked()` to say each one sits in a link (plan 0539). Inline code is read, so backticks do not hide a mention; a mention split by emphasis or a soft line break is found when your pattern allows it; a mention in a raw HTML block, a reference-style link, image alt text or a link title is reported as unread (`md/unread-mention`) where the rule reaches it. `areSelfMentions({ mention, document })` lets a record name itself. The pattern and the keys are yours: nothing about records is built in. Presence only: which file a link points at is not judged.
- 87f0643: **Breaking:** a `correspondence()` counts as examined only what its checks read (bug 0400). A one-way `beComplete()` counts the side it checks, a `beComplete()` in both directions counts both sides, and `preserveRelations()` counts the left elements it compared. It used to count both sides whatever the direction, so a `left-to-right` check whose left side was empty passed with `.expectNonEmpty()` declared, because the right side's elements counted as evidence; and `.expectEmpty()` on such a check expired when the side it never reads grew. Now `.expectNonEmpty()` reds over an empty checked side, and `.expectEmpty()` holds while that side is empty. Without a declaration, a one-way check over an empty checked side still passes, as an absence assertion satisfied by emptiness, and so does a `preserveRelations()` whose non-empty sides share no key: `.expectNonEmpty()` is the only protection in both. To migrate: a rule that declared `.expectNonEmpty()` on a one-way check may now report its checked side empty, which was always true; a `preserveRelations()` whose sides share no key now examines zero; a `correspondence()` with no check chained now fails, reporting that it examined zero units, where it used to pass over non-empty sides having asserted nothing. eess-ts and eess-md re-export `correspondence()`, so a rule built through either sees the same change; eess-crossvalidate's `adrCitationsResolve`, `diagramMatchesCode` (with a one-way `completeness`) and `embeddedDiagramsMatchCode` are one-way correspondences and count the same way; only `adrCitationsResolve` takes `expectNonEmpty` (the others: bug 0544). eess-mermaid and eess-gherkin are named, at minor, because they depend on the kernel and ship its break to whoever installs them; their own rules do not change.

  `adrCitationsResolve(corpus, project, { expectNonEmpty: true })` (eess-crossvalidate) declares that the ADRs cite at least one test: zero citations is then a finding. Without it, zero citations passes, as before.

  `mergeCollectResults` declares the merged receipt empty when every member that ran declared, and at least one ran: a `notRun` member is absent and is not asked to declare. It used to require every member to declare, so a merge of one rule switched off beside members that all declared empty reported a pass without evidence. A merge whose members all never ran still declares nothing. This is the kernel's rule for every merge, so any eess-ts preset with a rule switched off and every other member declared empty now passes where it used to report a pass without evidence.

### Patch Changes

- 8685289: Examples, comments, test fixtures and the eess-md README's localized-header example use German, and the locale-collation probes use Czech, in place of the language they used before. No behaviour changes; a patch so the published README and the shipped comments carry the change.
- 569a8e8: A text is parsed once per process (bug 0547). A second `corpus()` over the same files, and `findState` called without its tree, reused nothing and parsed every document again; this repository's `check:ledger` parsed 1,946 times for 502 texts and now parses 505 times, in 5.1 s instead of 12.5 s. Nothing you can observe changes: every document still gets its own tree, which you may edit without touching another document's. The memo holds up to 2^24 characters of text, least recently used dropped first, and eess-ts's `resetProjectCache()` clears it with the kernel's other caches.
- Updated dependencies [8685289]
- Updated dependencies [87f0643]
- Updated dependencies [cc82d23]
  - @nielspeter/eess@0.9.0

## 0.12.0

### Minor Changes

- 09befdb: **Breaking:** box marks beyond GFM's `[ ]` and `[x]` are now read, and an undeclared one is a finding (plan 0454, bug 0445). `- [~] half done` used to be an ordinary list item, so a closed record whose boxes were all `[~]` passed `honestyAtClose`.
  - `taskItems(corpus, { marks })` and `honestyAtClose(corpus, { marks })` take `marks`, e.g. `{ '~': 'open', '→': 'done' }`. A declared open mark is an open box; a declared done mark is a closed one. A declaration that is not one grapheme (one character as a reader sees it), is GFM's own space, `x` or `X`, is a bracket or whitespace, or is neither `'open'` nor `'done'` is refused. Declare the state a mark means: `'done'` claims the work is finished.
  - A box whose mark no one declared is `md/undeclared-box-mark` (once per document and mark); a near-GFM box (`[ x ]`, `[x]done`, an empty `- [ ]` or `- [x]`) is `md/malformed-box` (once per box). Both are configuration findings, so a `.warn()` rule that carries one now fails, and `.excluding()` does not hide them. A rule reports such a box only when its predicates could have reached it.
  - `MdTaskItemRef` gains two required fields, `mark` and `state`. `MdTaskItem` (a `taskItems()` element) no longer extends it: it carries `mark` and a `state` of `'open' | 'done'`. Either breaks a caller who constructs one.
  - `areOpen()` selects `state === 'open'` and `areChecked()` `state === 'done'`: the same boxes as before for GFM boxes.
  - `collectTaskItems(root, { marks, source })` requires the document's `source` (mdast resolves an escaped `\[` away) and returns more elements: undeclared marks, malformed boxes and empty `- [ ]` / `- [x]`, each with `state: 'undeclared' | 'malformed'` and `checked: false`. A caller that counted `!checked` as open sees its count rise.

  To migrate: declare each mark once, as a shared `marks` constant passed to `taskItems()` and `honestyAtClose()` (`{ '<mark>': 'open' | 'done' }`), or rewrite the box as `[ ]` or `[x]`; rewrite a `[ x ]` or an empty box; escape (`\[`) or code-span a bracket that is not a box; add `mark` and `state` to any `MdTaskItemRef` or `MdTaskItem` you construct; pass `source: doc.text` to `collectTaskItems`, and where you counted `!checked` from it, filter on `state`.

  New: `UNDECLARED_BOX_MARK`, `MALFORMED_BOX`, and the types `BoxMarkState` and `TaskItemOptions`.

  Plan 0456 ships a second eess-md break in the same release (a corpus that loaded no document is an empty source). Read both.

- 27e7542: `docs(c).should().agreeWithFolder({ field, groups, direction, normalize? })`: a document's labelled value and the folder it sits in agree (plan 0495, proposal 017 block 5). Each group binds its values to its folders, one group may bind `'rest'`, and the values are a closed set within the bound folders (add a `'rest'` group to close it everywhere): a value of another group is `wrong folder: … belongs in …` (or `belongs outside …` for a `'rest'` value), a value no group names in a bound folder is an unknown spelling, and a bound document with no value is reported under folder → value. `direction` is the kernel's `Direction` (value on the left, folder on the right) and is required. A dead folder glob, two groups binding one document, and a group whose folders hold no document are findings about the declaration that no suppression removes; malformed groups are refused when the rule runs. An agreement that selected documents and judged none is its own unsuppressable finding, whatever conditions sit beside it, naming its cause: it read no value (a misspelt label, the wrong forms or region), or the values it read sit in no group's folders and no group names them.

  New types: `AgreeWithFolderOptions`, `FolderGroup`, and `Direction`, re-exported from the kernel.

- 27e7542: New: `docs(c).should().beUniqueBy(key, what)` states that no two selected documents share `key`'s value, such as a record's number or a page's slug (plan 0459, proposal 017 block 13). Every document of a group is a finding at its line 1, named by its path and naming the others. Values compare exactly (`066` and `0066` differ): normalise in `key`, and select away a document without a value with `.that()` first.
- 73d062e: **Breaking:** a box's `text` is all of its own content (bug 0507): every paragraph of the list item and every sub-item that is not itself a box, with whitespace collapsed across lines. It used to be the first paragraph only, so `honestyAtClose` was green on a closed record whose `Deferred: none` contradicted a `deferred→` written on the box's second line or in a plain sub-bullet, and reported a box as undisposed when its disposition was on the second line. A nested box is still its own box; fenced code and HTML inside an item are not read. To migrate: a closed record whose deferral sits below its box now reds `ledger/deferred-none-lie` until its `Deferred:` line names it; a rule over `taskItems()` that tested `text` sees the box's other lines, joined by single spaces where they used to keep their line breaks. Measured on this repository: `check:ledger` reads the same 444 records and 197 done-items, with 0 findings, before and after.
- 27e7542: New: `corpusFromText(files, options?)` and its `TextCorpusOptions` (plan 0455). A test can build a corpus from a map of repo-relative path → text instead of a directory on disk. It is `corpus()` with the walk swapped out, so links and pointers resolve as they would over the same files: a pointer's line count reads the map, and why an existing file was not loaded is answered as `corpus()` answers it. `roots` defaults to every `.md` key; `frozen` keeps `corpus()`'s default.

  What cannot behave as on disk is refused with an `ArchConfigError`: a waiver directive in a loaded document (the kernel reads waivers from disk, so it would not apply), a key that is not one canonical repo-relative POSIX path, a key that is also the directory of another, two keys that differ only in letter case, a key under a directory `corpus()` never walks, and a `root` that exists on disk. A pointer rule with `externalRoots` over a text corpus is refused too: those roots are read from the real disk.

  `expectEmptyRoots` and `expectEmptyFrozen` keep `corpus()`'s meaning, and the frozen globs you pass are judged as `corpus()` judges them (bug 0499, shipped beside this): an explicit `frozen` glob that marks none of the map's documents is refused unless named in `expectEmptyFrozen`.

  Additive: `corpus()` and the `Corpus` interface are unchanged.

- 4ced684: `corpus()` takes `expectEmptyRoots`, naming roots that are empty on purpose, such as a lane with no records yet or a test fixture that writes only the folder its rule reads (bug 0475). A named root that loads no Markdown document is not refused. The declaration expires: a named root that loads documents is refused, and so is a name that is not one of the roots.

  **Breaking:** `honestyAtClose` reads a state written as a heading in a record's header, `## Status: Done`, under the labels in force (bug 0476). A run of `## Label: value` headings is one header. A record written that way used to go unread, so its state/folder check never ran. It may now report a mismatch or an open box. Under a label not in force, it is reported as `ledger/state-under-another-label`. An out-of-vocabulary heading value is reported as an unknown state. To migrate, pass the label your records use: `label: 'Status'`, or `label: 'Status', aliases: ['State']` if your records mix forms.

- 73d062e: New: a field read inside a named section (plan 0505). `FieldOptions.region` accepts `{ section, depth? }` beside `'header'`, in `fields()`, `docs().haveField()` and `predicateHaveField()`: the value is read only in the body of every section whose heading matches `section` (as `haveSection` matches; `depth` optional), subsections included, and the unnamed-form scan reads the same lines. `haveField` reports a document with no such section as `no section "Status" to read State from (region)` (naming a heading of the name at another depth or inside a list item), never as "no field", and a structured value outside every matching section as `State at line 9 is outside the "Status" section (region)`. A region that is neither `'header'` nor `{ section }`, or a depth that is not 1 to 6, is refused with an `ArchConfigError`. The section name is scanned as every section name a rule reads is (plan 0496). Type: `FieldRegion`.
- 27e7542: New: `fields(c, { label, forms }).should().beUniqueBy(key, what)`, and the same on `terms()`, states that no two occurrences of a labelled value share `key`'s value: "no two records carry the same Id" without a hand-written reader (plan 0459's addendum, proposal 017 block 13). Each occurrence is a finding at its own line, naming the others. Values compare exactly, so normalise in `key` (`(f) => f.value.replace(/^0+(?=\d)/, '')` makes `066` and `0066` collide). A value the rule cannot read is reported on its own, never grouped.
- 128dfc6: **Breaking:** `MdTerm` gains two required fields, `label` and `form` (plan 0468). A test or helper that builds an `MdTerm` literal stops compiling; add `label` (the label as written, without its colon) and `form` (`'pattern'` for a `terms()` element).

  **Breaking:** `TermRuleBuilder`'s constructor takes a different argument. Build one with `terms()` or `fields()`; a subclass or a direct `new TermRuleBuilder(corpus, options)` stops compiling.

  The shared label grammar (`honestyAtClose`, `links().areLabelled()`) now also reads a label after a numbered list marker (`1. **State:** Done`), as it read one after a bullet.

  New: `fields(corpus, { label, aliases?, forms, value?, split?, region? })` reads a labelled value in the forms you name (`'bold'`, `'heading'`, `'bold-line'`, `'plain'`; no default). `resolveAgainst` now takes a `Vocabulary` or a `RegExp`, which must match the whole value; a field's finding names the value, the label and the line. A line in your rule's selection that names the label with markup it does not read is reported (with the form to add, or a rewrite), and a value that is empty after cutting is a finding; plain prose is never taken for a label. CRLF files read as LF ones. Helpers for cutting a value: `cleanValue`, `untilDelimiter`, `longestOf`. Types: `FieldForm`, `FieldOptions`.

  `terms()` reads exactly what it read before.

- 27e7542: **Breaking:** `corpus()` now judges the `frozen` globs you pass it (bug 0499). One that can never match a path under `cwd` (a leading `/`, a `../` segment, a `./` after the first) is refused with an `ArchConfigError` that gives the corrected glob, and one that marks none of the documents the corpus loaded is refused, naming it. Before, either emptied `areFrozen()`, so an absence rule such as `taskItems(c).that().areOpen().satisfy(inDocuments(areFrozen())).should().notExist()` was green with nothing examined. A corpus that loads no document is left to the empty-source report, as a dead root is.

  The same judgement applies to `corpusFromText` (plan 0455, shipped beside this), which shares `corpus()`'s assembly: its explicit `frozen` globs are judged against the map's documents, and it takes `expectEmptyFrozen` too.

  New: `corpus({ expectEmptyFrozen })` names frozen globs that mark nothing on purpose, such as a lifecycle folder with no record yet. Each name must be one of `frozen`, and the declaration expires: once its glob marks a document, `corpus()` refuses until you drop it from `expectEmptyFrozen`.

  To migrate: correct a faulted glob as the message says. For a lifecycle glob whose folder holds no record yet (`'**/wont-do/**'` before anything is filed there), name it in `expectEmptyFrozen`. Do not remove it: removed, a record filed there later is read as live, and an absence rule over the frozen documents never sees it, which is the false green this fix closes. Writing the default list out makes it yours, and it is judged; the omitted default is not, so if you passed `frozen: ['**/completed/**', '**/archived/**']` and lack one of those folders, omit `frozen` or declare the missing one.

- da311ea: New: `docs(c).haveField({ label, forms, value?, split?, region?, oneOf? })`, dual-use like `haveSection` (plan 0469). After `.that()` it selects the documents whose labelled value resolves (and, with `oneOf`, is allowed); after `.should()` it asserts every selected document has one. One value per document: a structured form beats plain prose, two structured values are a conflict. A document whose value cannot be read (a conflict, a form the rule does not read, a value outside the header, an empty value, a value after a code fence that never closes) is reported in either position, and so is prose that disagrees with a resolved value. As a selector, a document with no field at all is left out like any document the filter does not keep: pair it with a `.should().haveField()` rule over the same documents. Type: `HaveFieldOptions`. Also exported as a predicate, `predicateHaveField(options)` (ADR-023 clause 2: a twin of the `docs().haveField()` method takes the prefix), for `satisfy()`, the combinators and a lift onto a document's elements (ADR-021, plan 0486): a document whose value cannot be read is undecided, neither selected nor dropped, and each cause is one unsuppressable finding wherever the rule's verdict depends on it; a value that resolved is decided. `.select()` over an undecided document throws, naming the cause. `fields()` and `taskItems()` report an undecided document's causes beside their own findings. Type re-exported: `Undecided`.
- 7ef7a1d: New: `inDocuments(p)` lifts a document predicate onto any element that carries its document (boxes, links, pointers, rows, terms, code blocks), through `satisfy()`: `taskItems(c).that().areOpen().satisfy(inDocuments(areLive())).should().notExist()`. A document the predicate cannot judge (`predicateHaveField` over a Status given twice) leaves its elements undecided and is reported, never dropped (ADR-021). On a positive rule, a scope that matched no document is named in the zero-examined finding, with the corpus's document count; a live scope whose documents hold none of the selected elements says how many documents it matched. On a `notExist()` rule a scope that matches nothing is green, as an absence rule over nothing is: guard it with a positive rule (the docs show the pair).

  New: `areFrozen()` and `areLive()`, document predicates over the `frozen` globs passed to `corpus()`, and `predicateHaveSection(name)`, the predicate twin of the `haveSection` condition (ADR-023: a twin takes the prefix).

  New: `ParsedCodeBlocks.documents`, every document the corpus loaded. A hand-built object typed as `ParsedCodeBlocks` needs the field to compile; `codeBlocks()` refuses such an object anyway.

  The kernel's change is a docstring (`deadGlobDiagnosis()`), so it ships nothing.

- 73d062e: New: `inSections(p)` (plan 0503) lifts a section predicate onto any element on a line of its document (boxes, links, pointers, rows, terms, fields), through `satisfy()`: `taskItems(c).that().satisfy(inSections(sectionsNamed('Acceptance criteria'))).should().notExist()`. An element is under every section that contains its line, so a box under a subsection of the named section is under it. Membership is decided across the enclosing sections, and a section the predicate cannot judge leaves the element undecided and reported, never dropped (ADR-021). A finding about such an element names the innermost selected section in its message, `(under "Acceptance criteria", line 5)`, never in its element, so `.excluding()` keys do not change. On a positive rule a section scope that selects no section is named in the zero-examined finding, with the corpus's section and document counts; a live one that holds none of the selected elements gives its counts. On `notExist()` an empty scope is green: guard it with a positive rule reading the same `const` (the docs show the pair). A section predicate wrapped in the kernel's `not()`, `and()` or `or()` inside `inSections` is not read by the section-name scan (bug 0512): under `and()` a near miss goes unreported and an absence rule stays green.

  New: the section predicates for it, `sectionsNamed(name)`, `sectionsAtDepth(depth)`, `sectionsInSection(name)` and `sectionsWithSubsection(name, { depth? })`, and `predicateHaveTextMatching(re)`, a predicate over any element with a `text`; `taskItems().haveTextMatching(re)` is its method, in both phases (as a condition, every selected box's text must match). ADR-023 clause 2: the method keeps the plain word, the free predicate takes the prefix. Patterns are read without `g` and `y`. No existing rule changes verdict.

- 73d062e: **Breaking:** `links().areInSection()` reads the sections every other reader reads (bug 0502). A heading inside a list item or a blockquote used to enter a link's section path, replacing the real headings at its depth for the rest of the document: a link under `### Sub` that came after `- ## Listed` was not selected by `areInSection('Sub')` (a rule green on a link it never examined), and was selected by `areInSection('Listed')`. Now a link's `sectionPath` is the sections that contain its line, as a table's is, and a heading in a container scopes no link, inside its container or after it. A rule that names such a heading reports it (`the heading "Listed" at line 7 is inside a list item, which does not start a section`). To migrate: a rule that relied on a heading inside a list or blockquote to scope links moves the heading to the top level; a rule over a real section may now examine, and report, links it used to drop.
- 94685a7: **Breaking:** a corpus that loaded no document is now an empty source (plan 0456). A rule over it reports "this rule's source loaded zero units", which `.expectEmpty()` cannot declare away, and an absence rule over it no longer passes. `honestyAtClose` over such a corpus reports it once, even with `expectEmptyHeaders`. To migrate: if a rule over a corpus that loads nothing relied on `.expectEmpty()`, fix the corpus's `roots`. A `honestyAtClose` lane whose roots match no file now fails; create the folder with its board file, or remove the lane.

  New: `.should().notExist()` on `docs()`, `links()`, `pointers()`, `rows()`, `terms()`, `taskItems()` and `codeBlocks()`. Each selected element is a finding at its own line. On `docs()` and `terms()`, an absence rule whose folder or file glob is broken is reported, naming the call (on `codeBlocks()`, for the glob's text only; on the other builders, only for a predicate that declares its glob): a glob that can never match a path relative to the corpus's `cwd` (a leading `/`, a `../`, a `./` after the first segment), a glob naming Markdown the corpus did not load (outside its `roots`, or `ignore`d), or a `\` written as a path separator. A glob naming nothing in the repository stays green, since that is also what a holding ratchet looks like.

  New on the root: `resideInFolder`, `resideInFile` and `haveNameMatching` as predicates for `satisfy()`, `and` and `or` beside `not`, `globNode`, and the `GlobNode` and `GlobSite` types. eess-md's `resideInFolder('guides/**')` is relative to the corpus's `cwd`; eess-ts's predicates of the same names match absolute paths.

  Plan 0454 ships a second eess-md break (undeclared box marks). If both land in one release, read both.

- 73d062e: New: the rest of proposal 017's blocks 3 and 14 (plan 0522). `docs().haveTitle(name?)`, dual-use, and the root condition `haveTitle`: a document's title is its first heading not inside a list item, blockquote or footnote, which must be at depth 1 and match `name` when given (a string exactly, or a `RegExp`); a document with no heading, or whose first heading is at another depth, is a finding naming which. On `sections()`, dual-use: `haveContent()`, `haveCodeBlock({ lang? })` (the tag compared in any letter case), `haveListItem()`, `haveLink()` and `haveCodePointer()`, each read from the section's heading through its last line, subsections included (a link or pointer in the heading's own text counts, as `inSections` places it). Type: `SectionCodeBlockOptions`. A live code pointer under a named section is `haveCodePointer()` beside `pointers().satisfy(inSections(…)).should().resolve()`.
- 73d062e: New: `sections(corpus)`, a rule over sections (plan 0496). Each heading not inside a list item, blockquote or footnote, at any depth, is an element, `MdSectionElement`: its `name`, `depth`, `line`, the headings that enclose it (`sectionPath`) and `endLine`, the line before the next heading at its depth or shallower. Selectors `areNamed(name)`, `areAtDepth(depth)` and `areInSection(name)`; `haveSubsection(name, { depth? })` in both phases; `haveTable({ columns })`, every selected section holds such a table (a `section` option is refused); `notExist()`. A heading inside a list item, a blockquote or a footnote definition does not start a section, and a rule names it rather than reading past it. Types: `MdSectionElement`, `SubsectionOptions`, `SectionTableOptions`, `SectionRuleBuilder`.

  New: `haveSection(name, { depth })`, on the condition, `docs().haveSection()` and `predicateHaveSection()`: only a heading at that level counts, and a heading of the name at another level is named in the finding. A depth that is not an integer from 1 to 6 is refused with an `ArchConfigError`. Type: `HaveSectionOptions`. Without the option, verdicts are unchanged; a `missing section "X"` finding gains a note when a heading of the name sits in a list item or blockquote, or differs from it only by case or spacing.

  New: one section-name scan for every corpus builder. Every section name a rule reads (`sections()`' selectors and `haveSubsection`, `links().areInSection()`, the `haveSection` condition with a `depth`, and `predicateHaveSection`, which `docs().that().haveSection()` uses, with or without one) is scanned in the documents the rule can see (those its `inDocuments` scopes admit, leaving out a scope that itself reads a section name; every document when it has none): a heading that misses a string name only by case or spacing, a heading of the name inside a container, or present only at other depths. A condition's finding names such a heading itself, and the scan does not repeat it. `links().areInSection()`'s case/spacing findings are unchanged for a rule with no `inDocuments` scope; a scoped one no longer reports a near miss in a document its scope excludes.

  **Breaking:** a section name given as a `RegExp` with the `g` or `y` flag is read without it (bug 0506's eess-md half). The flag made `.test()` carry `lastIndex` from one heading to the next, so `docs().haveSection(/^Phase \d/g)` skipped every other document, and a table's `section` and `links().areInSection()` likewise. A rule that skipped documents can now report them. To migrate: drop `g`/`y` from section names; nothing else changes. Crossvalidate's own section matcher drops `g`/`y` too since #251; it takes eess-md only as an optional peer, for types, so it does not move because of this change.

- d6978d3: **Breaking:** `honestyAtClose` reports records whose state it cannot read (bug 0444). It used to skip them, so their state/folder check never ran and nothing said so. There are two new findings:
  - `ledger/state-under-another-label`: a record with no `State:` line whose header holds a state from your vocabulary under another label, such as `**Status:** Done`. Pass `aliases: ['Status']`, or `label: 'Status'`, so it is read.
  - `ledger/no-readable-state`: a call in which no document has a state line at all. It is raised once per call. Usually the call covers folders that hold no records (drafts, extractions): narrow the corpus you pass to the record folders, or pass `ignore`.

  `honestyAtClose` and `ledgerStats` take `label` (default `State`) and `aliases`; a blank label is refused. `findState` takes an optional fourth argument, the label names.

  **Breaking:** `corpus()` refuses a root that matches no file, or only ignored files, when another root does load (bug 0465). It throws an `ArchConfigError` naming each dead root. A mistyped root among several used to be dropped without a word, so every rule over the corpus judged less than you named. To migrate, correct the glob or remove the root. A corpus whose every root is dead still loads, and its rules report zero examined units. A root that matches files but no Markdown, such as a code glob, is not refused.

- 7ef8e39: A box mark can be declared `'unjudged'` (bug 0525): `taskItems(c, { marks: { '?': 'unjudged' } })`, and the same for `honestyAtClose()`. An unjudged box is neither open nor done: `honestyAtClose` does not report it as a silent open box, it does not count as finished work, and `areOpen()` and `areChecked()` do not select it. It is still a `taskItems()` element, so a rule selects it by its mark or by `state === 'unjudged'`. Use it for a mark your records use, on purpose, for a box nobody should judge, where `'open'` would demand a disposition and `'done'` would claim work that was never done.

  Only a declaration makes a mark unjudged; an undeclared mark is still `md/undeclared-box-mark`, whose remedy now names `'unjudged'` beside `'open'` and `'done'`. A declaration whose state is not one of the three, `undefined` included, is refused, and `collectTaskItems()` now refuses one too. Additive against the published release: `BoxMarkState`, and the `state` of a `taskItems()` element, gain `'unjudged'` beside the `'open' | 'done'` that `box-marks-are-the-callers` introduces in this same release.

  The remedy states what `'unjudged'` costs: declare it only if the box never blocks a close in any record, because it then leaves every close rule for good. It is never the declaration for unfinished work such as `[~]`, which is `'open'`.

  `collectTaskItems()` reads only the own keys of `marks`, the ones it validated, so a state inherited from the object's prototype is not read: such a mark is undeclared.

### Patch Changes

- 27e7542: A preset given a `report` mode other than `'throw'`, `'return'` or `'warn'` now throws `ArchConfigError` naming the value (bug 0508). It used to print the violations and pass, so a JavaScript rule file or a mode read from config that misspelt `'throw'` exited 0 over real violations. Omitting `report`, or passing `undefined` or `null`, still means `'throw'`.
  - eess-ts's presets (`recommended`, `agentGuardrails` and the rest) refuse the same way, and their message lists `'builders'` beside the other three, since they take it too.
  - eess-md's presets `honestyAtClose` and `adrEnforcement` finish through `finishPreset`, so a misspelt mode now throws there too (`honestyAtClose(c, { report: 'thorw' })` is this bug's reproduction).
  - eess-crossvalidate's bindings that finish through the kernel's `finishPreset` (`scenarioTestsResolve`, `scenariosCovered`, `scenarioExemptionsCurrent`, `scenarioCitationsResolve`, `tableErAgree`) refuse a misspelt mode the same way.

  TypeScript already rejected these values, so a caller whose rule file type-checks sees no change.

- Updated dependencies [e80aeb8]
- Updated dependencies [d6978d3]
- Updated dependencies [94685a7]
- Updated dependencies [9675402]
- Updated dependencies [27e7542]
- Updated dependencies [27e7542]
- Updated dependencies [7ef7a1d]
  - @nielspeter/eess@0.8.0

## 0.11.0

### Minor Changes

- ec60dd4: `parseCodeBlocks` reads a code block's language tag in any letter case

  **Breaking (@nielspeter/eess-md) — a block that was only disclosed is now checked, and an export is
  gone.** Fixes [bug 0426](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0426-parsecodeblocks-and-md-mermaid-read-the-mermaid-tag-differently.md),
  under [ADR-019](https://github.com/nielspeter/eess/blob/main/adr/019-a-code-blocks-language-tag-is-read-in-any-letter-case.md).

  A fence tagged ` ```Mermaid ` or ` ```MERMAID ` is now read as `mermaid`, as eess-crossvalidate
  already read it. Nothing else in the tag is normalised: ` ```mmd ` is not `mermaid`, and
  ` ```json5 ` is not `json`. The caller's side is folded too, so `language: 'JSON'` selects
  ` ```json ` blocks; `ParsedCodeBlocks.language` and `summary()` keep the caller's spelling.

  What changes for you:
  - A block whose tag differed only in letter case used to be skipped and named in `summary()` or the
    zero-examined finding as a near miss. It is now parsed, so a green build can go red on it.
  - A rule that declared `.expectEmpty()` because its corpus's only blocks were capitalised now has
    blocks, and the declaration is reported as expired. Remove it.
  - `NearMissTag` and `ParsedCodeBlocks.nearMisses` are removed, with the near-miss text in
    `summary()` and in the zero-examined finding.

### Patch Changes

- a7420c2: The family loads under Bun again

  Fixes [bug 0439](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0439-the-family-fails-to-load-under-bun-from-eess-0-5-1.md).
  From eess 0.5.1 on, importing most entries under Bun failed at link time with
  `SyntaxError: Export named 'registerHooks' not found in module 'node:module'`, including eess-md's
  `corpus()`, which has nothing to do with the CLI: the kernel imported `registerHooks` by name for the
  CLI's resolve hook, and Bun's `node:module` has no such export. The kernel now imports `node:module`
  as a namespace. All 28 published entries and both CLIs load under Bun 1.4.3, and CI checks that on
  every change (plan 0448). This is a load guard, not a claim: no package claims Bun support yet
  (ADR-020), and Node stays every package's runtime.

- Updated dependencies [a7420c2]
  - @nielspeter/eess@0.7.1

## 0.10.0

### Minor Changes

- b32426a: Add `parseCodeBlocks()` and `codeBlocks()`: every fenced block of one language is checked with a
  parser you name.

  `parseCodeBlocks(corpus, { language, parser, budget })` parses the language's blocks in one batch and
  returns a frozen `ParsedCodeBlocks`. `codeBlocks(parsed)` returns a `CodeBlockRuleBuilder`, and its
  `.should().parse()` is an ordinary synchronous rule over what was parsed. `.that()` narrows it with
  `resideInFile` or `resideInFolder`. eess-md loads no parser itself.
  - **The port.** A `CodeBlockParser` is `{ name, version, canaries, parse(texts, { signal, budgetMs }) }`.
    It returns one `CodeBlockVerdict` per text, `valid`, `invalid` or `unrecognised`, synchronously or
    as a promise. Its `CodeBlockCanary` entries are blocks it must reject.
  - **Failures are never a pass.** Each of these is one unsuppressable finding per rule, with the rule
    id `eess-md: code-block parser`, exported as `CODE_BLOCK_PARSER_INSTRUMENT`:
    - the parser throws;
    - it runs past its `CodeBlockBudget`;
    - it returns a malformed or missing verdict;
    - it answers one of its own canaries wrongly.
  - **Configuration errors throw `ArchConfigError`:**
    - a parser with no name, no version or no canaries;
    - a canary that allows a pass;
    - an empty `language`;
    - a budget a timer cannot hold.
  - **`summary()`** gives "N json blocks parsed with …". After a failure it gives "0 of N … checked"
    with the cause. A tag that matches only when case-folded (`Json` for `json`) is not read. It is
    named there, and in the zero-examined finding when it is why nothing was examined.
  - **The default budget** is `DEFAULT_CODE_BLOCK_BUDGET`: 10 s plus 250 ms a block.
  - **Also exported:** the types `ParseCodeBlocksOptions`, `ParsedCodeBlock`,
    `CodeBlockInstrumentFailure` and `NearMissTag`.

  Additive: nothing that exists changes.

- 9287323: `codeBlocks` holds every code block at any depth, a block in a list item or a blockquote included

  **Breaking (@nielspeter/eess-md) — a check that missed a diagram now reads it.** Fixes
  [bug 0290](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0290-a-code-block-nested-in-a-list-is-never-checked.md).

  `MdDocument.codeBlocks` held the document's top-level code blocks only. A `mermaid` diagram inside
  a list item or a blockquote never reached `eess-crossvalidate`'s `embeddedDiagramsMatchCode` or
  `tableErAgree`: a diagram naming a class the code does not have passed, and the document did not
  count in `embeddedDiagramStats`.

  Now `codeBlocks` lists every code block, in document order, with its fence line. A nested block's
  `value` has the container's markers (`> `, the list indent) removed. If you use the md↔mermaid
  bindings, you may see findings on nested diagrams you were not seeing before; they are real. If you
  read `codeBlocks` yourself, expect the nested blocks too.

  An illustrative diagram you put in a list now counts too. Nesting does not mark a diagram as an
  example. For `tableErAgree`, an earlier `erDiagram` in the document can supply the entity match or
  the line a finding is reported at, as a top-level one already could.

  `@nielspeter/eess-crossvalidate` is named so its changelog records the break: its rules are where
  the new findings appear. Its own code does not change.

- 16a5aec: **Breaking (@nielspeter/eess):** an exclusion comment (`eess-exclude`, `eess-exclude-start` /
  `-end`) is now read only in files the kernel can lex: JavaScript and TypeScript (including Vue and
  Svelte) and Markdown. In any other file, such as `.feature`, `.yml`, `.py`, `.mmd` or `.graphql`, no
  directive is read.

  This fixes a false green (bug 0419). Such files used to be read as if they were JavaScript, so `//`
  text inside a Gherkin doc string or a YAML block scalar, which is data and not a comment, was taken as
  a waiver and suppressed a real finding. Gherkin's own `#` comment was never read either.

  If a build relied on a waiver in one of these files, written with `//` or as `<!-- eess-exclude … -->`, its
  finding now reports again. There is no
  supported waiver syntax for these file types yet. Fix the finding, or narrow the rule's selection.

  Every dialect that reads exclusion comments through the kernel ships this break to its adopters,
  so each takes a minor bump: `@nielspeter/eess-ts` (for findings in files other than code), `@nielspeter/eess-gherkin`
  (findings in `.feature` files, fixed by this), `@nielspeter/eess-mermaid` (`.mmd` files) and
  `@nielspeter/eess-crossvalidate`. `@nielspeter/eess-md` reads only Markdown, which is unaffected; it
  is bumped only because it depends on the kernel.

### Patch Changes

- Updated dependencies [16a5aec]
  - @nielspeter/eess@0.7.0

## 0.9.0

### Minor Changes

- cb336f4: `honestyAtClose` reads a closed state the same way in both of its checks

  **Breaking — a finding that went missing now fires.** Fixes
  [bug 0379](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0379-a-case-variant-across-the-vocabulary-pair-drops-the-placement-check.md).

  With the same token spelled differently in the two lists — `states: ['Draft', 'done']`
  beside `terminalStates: ['Done']` — the placement check read a record's `State: Done` as
  `done`, compared it to `Done` case-sensitively, and treated the record as open. A closed record
  left outside a done-folder lost its `ledger/state-folder-mismatch` finding; one inside a
  done-folder got a false one. The box checks, which read the state against the terminal set
  alone, already answered correctly, so the two halves of the preset disagreed about the same
  record.

  Now the state is read once, against both lists, longest token first, and compared to
  `terminalStates` with case and apostrophe glyph folded — by both checks and by `ledgerStats`.
  That also fixes a declared multi-word state that begins with a terminal token
  (`Done pending review` beside a terminal `Done`), which the box check read as closed.

  If your lists spell a token differently, you may see an orphaned-close finding you were not
  seeing before; it is real. If you use a multi-word state like the one above, a record of it no
  longer has its open boxes checked as a closed record's.

- 8677fd8: `honestyAtClose` and `ledgerStats` refuse `states` without `terminalStates`, and the reverse

  **Breaking.** Fixes
  [bug 0284](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0284-a-declared-vocabulary-disjoint-from-its-terminal-set-turns-the-gate-off.md).

  The two options defaulted independently. Pass `states` alone — which is what
  `ledger/unknown-state`'s advice leads to, "declare the token" — and the default
  `terminalStates` stayed in force, so a closing token you added (`Promoted`, say) was readable
  but never terminal. Its records were never treated as done, their open boxes were never
  checked, and the gate reported a clean pass with a denominator: no finding at all. Pass
  `terminalStates` alone and the mirror happened: the default `Done` stayed a known state that
  no longer closed.

  Now either one alone throws an `ArchConfigError` naming both options and how to keep the
  defaults while adding your own:

  ```ts
  honestyAtClose(corpus, {
    states: ['Draft', 'Ready', 'Open', 'Done', "Won't-do", 'Promoted'],
    terminalStates: ['Done', "Won't-do", 'Promoted'],
  })
  ```

  `docs/markdown.md`'s own example passed `terminalStates` alone, so a config copied from the
  guide is the likeliest to be caught; it passes both now.

  What this removes is the route where a default chose for you. If you pass both and leave a
  closing token out of `terminalStates`, its records are still never treated as done — the tool
  cannot tell that from a token that really does not close, so declare closing tokens there.

  Passing neither, or both, behaves as before — including `terminalStates: []` for a lane where
  nothing is ledger-closed by design. If your config passes only one of the two, it now fails on
  the first run; add the other.

- 2b6f491: `links()` gains `areLabelled(label)` and `areInSection(name)`, which select the links a record
  declares under a label or under a heading:

  ```ts
  links(c).that().areLabelled('Related to').should().resolve().check()
  ```

  A label is read in any of four forms (`**Label:**`, `**Label**:`, `__Label__:`, `Label:`), after a
  list marker, task box or blockquote marker. Walking out from a link through the blocks enclosing it,
  the nearest label decides, so an annotated item (`bug 0402: [b](b.md)`) stays in its declaration. A rule built with either
  selector also reports what it cannot read: a label or heading that misses the declared spelling by
  case or spacing, a different label nested inside the declaration, the label where no block starts
  (mid-paragraph, in a table cell or heading) or in a form it does not read, a declaration holding reference-style links, and a
  correctly spelt label with nothing under it. Each finding names its kind in its element, so one `.excluding()` sanctions one
  kind, and carries its remedy as the suggestion. `MdLink` gains the optional `block`, `blockPath`
  and `sectionPath` fields; the block type `MdLinkBlock` is exported. The ledger's `State:` reader shares the same
  label grammar, with no change in what it reads.

- 3057a31: `links()` gains `beLinkedBack(options?)`, a condition that each selected link's target links back to
  the record that declared it, and `haveLiveTargets(options?)`, a selector that leaves out links into
  frozen records, which cannot answer:

  ```ts
  links(c).that().areLabelled('Related to').and().haveLiveTargets().should().beLinkedBack().check()
  ```

  Any link back answers. A target that cannot — frozen, outside the corpus, missing, a directory, the
  record itself, or an external URL — is one finding naming its cause, with its remedy as the
  suggestion. An empty selection fails with the zero-examined finding. Both take the options
  `resolve()` takes.

- 16f2c1a: `adrEnforcement` no longer resolves cited `it('…')` titles — only cited file paths

  **Breaking.** Fixes
  [bug 0111](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0111-md-adr-citations-resolve-by-prefix.md).

  `adr/citations-resolve` read test files as text and matched a cited title as a **prefix**:
  `it('r')` resolved against any test whose title began with `r`, so a renamed test kept its
  citation green. Making it exact was not enough — read as text, a title in a commented-out
  test, a string or `submit('…')` still resolved, and telling those apart needs a TypeScript
  lexer that a markdown dialect should not carry.

  So `eess-md` now checks only that the file paths a Mechanism cell cites exist. Whether a cited
  title names a real test is answered by `eess-crossvalidate`'s `adrCitationsResolve`, which
  reads the test AST.

  **If your ADRs cite test titles, run `adrCitationsResolve` as well.** With `eess-md` alone,
  nothing verifies a title. Previously something did, wrongly; a citation that only resolved by
  prefix was never checked at all.

- 47236ee: `resolveLink(link, corpus, options?)` is exported: the one resolver `links().resolve()` uses, so a custom rule over links can ask where a link points without re-implementing resolution. It returns a named case — `document`, `not-in-corpus` (with every reason: `not-markdown`, `ignored`, `outside-roots`), `directory`, `missing` (with every candidate tried), `self` or `external` — and never throws. `.resolve()` behaves as before, except that a link with malformed percent-encoding is now reported as broken instead of aborting the run. Plan 0404.

### Patch Changes

- 0660234: YAML front matter is no longer read as a section. A document opening with `---` front matter used
  to report a depth-2 section named with the YAML's own text, which `docs().haveSection()` could
  match and a table's `sectionPath` inherited (bug 0087). Now a line-1 `---` block is front matter —
  a `yaml` node, not a section — when it is a YAML mapping that parses without error and holds no task
  box and no link into the repository. Any other `---` block is read as Markdown, as before, so a
  document that merely opens with a horizontal rule keeps every box and link checked, and front matter
  that is not valid YAML still shows its old phantom section. `terms()`, `pointers()` and the ledger
  read front-matter lines either way. Adds `micromark-extension-frontmatter`, `mdast-util-frontmatter`
  and `yaml`.
- Updated dependencies [b1335f5]
  - @nielspeter/eess@0.6.1

## 0.8.0

### Minor Changes

- 22bd95d: A path glob can name segments above the tsconfig root

  **Breaking (@nielspeter/eess, @nielspeter/eess-ts):** a path glob led by `**/` is now
  matched against a third spelling of each path — the path named from your **repository
  root** (the nearest `.git` or workspace marker above the tsconfig) — as well as the
  absolute path and the tsconfig-relative one.

  **Are you affected?** Yes if your checkout path contains a dot-segment
  (`~/.worktrees/…`, a cache directory, some CI workspaces) **and** any rule spells a
  `**/` glob naming a package directory, such as `'**/apps/api/src/**'`.

  **Find out before you upgrade.** Run your gates on the version you have and count the
  selectors reporting "can never match anything in this project". Those are the rules
  that go live. An adopter measured 61 of them in a dot-directory worktree against 0 in
  a plain one — and, worse, one rule that caught a planted import in the plain run and
  **passed** in the dot run.

  **When you upgrade:** run your gates and **read the new findings before you regenerate
  a baseline.** Regenerate first and you bake the vacuous pass in permanently.

  Fixes [bug 0348](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0348-a-glob-naming-segments-above-the-tsconfig-root-still-dies-under-a-dot-directory.md).
  `'**/apps/api/src/**'` — how a monorepo addresses its own packages — selected
  **nothing** under such a checkout, and the rule **passed**. Neither existing spelling
  could express it: the absolute path carries the checkout's dot-segment, which
  picomatch's default `dot: false` will not let `**` cross, and the tsconfig-relative
  path has `apps/api/` stripped off the front — the very segments the glob names.
  eess-ts 0.8.0 shipped
  [0339](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0339-globs-match-nothing-when-the-project-sits-under-a-dot-directory.md)
  as the fix for this symptom and covered only globs written relative to a package root.

  **What changes for you.** Under an ordinary checkout, nothing: the repo-relative path
  is a suffix of the absolute path and `**` crosses any dot-free segment, so the third
  spelling selects nothing the first did not — measured over a fixture rather than
  argued. Under a checkout with a dot-segment above the repository root, globs that
  silently matched nothing now match, so **a rule that was passing vacuously can start
  failing and a baseline can gain entries.** That is the defect being fixed, and it is
  why this is a break rather than a patch.

  A **project-relative** glob (`'src/**'`) is deliberately unchanged: that spelling means
  "relative to the project root", the project root is the tsconfig's directory, and giving
  it a second root would make one glob name two different directories in a monorepo. Only
  the `**/` spelling, which says "anywhere", reaches above the tsconfig.

  The third spelling is only as stable as your repository root. `.git` absent and no
  workspace marker — a Docker build, a `git archive` tarball, some CI source artifacts —
  resolves the package instead, and the spelling collapses onto the tsconfig-relative
  one. It is only ever additive, so nothing breaks; a rule can select differently in CI
  than locally.

  **API, for anyone building on the kernel:** `PathUniverse` gains two **required**
  fields, `repoRelativeFilePaths` and `repoRelativeParentDirs`, and `viewsFor` gains a
  **required** third parameter saying whether the matcher reads them. Both are required
  rather than optional on purpose — a caller that forgets would get the generous union,
  and a view the matcher has and the universe lacks reports a working rule as one that
  "can never match anything in this project". `viewsFor` ships from
  `@nielspeter/eess/internal`, so an external two-argument call no longer typechecks.

  The four sibling dialects are named at `minor` because they re-export the kernel and an
  adopter may install one of them holding no range on `@nielspeter/eess` at all — a break
  announced only where it happened would reach them as an inherited patch, under a
  changelog reading "Updated dependencies". Nothing in their own behaviour changes.

### Patch Changes

- Updated dependencies [22bd95d]
  - @nielspeter/eess@0.6.0

## 0.7.0

### Minor Changes

- 3ec8082: **Breaking (@nielspeter/eess-md):** `honestyAtClose` reads a record's own `State:` and `Deferred:` lines
  the way CommonMark reads the document, through the markdown parser its task-box pass already uses (bug
  0286). An example of a State line in a code block — fenced with any run of backticks or tildes, or
  indented — is no longer read as the record's own. Before, a closed record showing an example of an open
  one in a four-backtick or four-tilde fence, or an indented block, was not classified done, and every
  silent box on it went unreported. HTML blocks are read as before.

  Two new findings report a record whose State line the parser reads as code, which would otherwise pass
  with nothing checked:
  - `ledger/unterminated-fence` — a fenced code block that never closes and runs to the end of the
    document, so the State line and boxes below it are code. Before, the State line after it was read but
    the boxes, code to the parser, were not, so the record passed with nothing checked. Close the fence
    where the example ends.
  - `ledger/state-in-code` — a document whose header has a `State:` line only inside a code block. Four
    spaces of indent make one: a `State:` line indented that way was read before and is code now, so it is
    reported rather than silently dropped. A `State:` line in a three-backtick fence was already skipped
    before, and the document read as no item; it is reported now too. The gate cannot tell a record from a
    document that only shows the template, so a guide in the lane with a State line in a code block in its
    header reds where it was green: name it in `boardFiles`.

  A green gate may report new findings: silent boxes on records the misreading hid, and the two above.
  Messages of the existing findings are unchanged. `findState(text, vocabulary)` keeps its form and takes
  the parsed tree as an optional third argument; it returns `null` for a State line found only in code.

- 78974f8: **Breaking (@nielspeter/eess-md, @nielspeter/eess-crossvalidate):** `terms()` and
  `scenarioCitationsResolve` set fenced examples aside with the markdown parser instead of a regex (bug
  0287). The regex read a triple-backtick run inside a longer fence as a closer, so it blanked the real
  reference or citation below such an example and read the ones written inside it. Both are corrected, so a
  green rule may report a reference it could not see, and a red one may lose a finding that was an example.

  A fenced example inside an HTML block is set aside however far the block's body is indented, and whatever
  the length of its fence — where the regex set aside a simple one and mis-read a longer one; an indented
  example outside an HTML block is read, as before.
  unclosed, or ended by its list item or blockquote — is read past\*\*, where the regex's behaviour depended
  on whether a later fence happened to pair with it: for `terms()` and `scenarioCitationsResolve` that
  means a reference or citation under such a fence is now checked rather than silently dropped, which can
  add a finding.

  `@nielspeter/eess-md/internal` is a new entry point: family plumbing for eess-crossvalidate and for
  gate scripts, not public API, as the kernel's `/internal` is (ADR-011).

  eess-crossvalidate's `md-gherkin` entry imports `@nielspeter/eess-md/internal` at runtime, so it needs
  the eess-md release that ships it. Its peer floor on eess-md is raised to that release in the release
  commit (`RELEASING.md` step 3a).

## 0.6.1

### Patch Changes

- 14137a6: **Correction: two names on the `@nielspeter/eess-ts` removal list are back.**

  The `0.5.0` entry in this changelog published a list of nineteen
  `@nielspeter/eess-ts` symbols removed from that package's barrel. Two of them —
  `isStrictFamily` and `resolveFlag` — were removed by mistake and are restored.
  The other seventeen are still gone.

  This package itself is unchanged; the bump exists so the correction reaches the
  readers the claim reached. A removal list published in a sibling's changelog has
  no other way to be corrected, because only the package that shipped the fix would
  otherwise bump — the reverse of the rule that makes a breaking change name its
  dependents.

  The full, current list of what left each barrel in `0.5.0`, and which symbols
  still resolve from `@nielspeter/eess/internal`, is in the
  [0.5 migration guide](https://github.com/NielsPeter/eess/blob/main/docs/migrating-to-0.5.md).

- Updated dependencies [bc38ee1]
  - @nielspeter/eess@0.5.1

## 0.6.0

### Minor Changes

- ca4e19b: **Breaking (behavioural):** an ambiguous code pointer is now a violation instead of being skipped

  `pointers().should().resolve()` in `suffix` mode classified a pointer matching
  two or more files as `ambiguous` and returned no violation for it — the source
  comment read "reported elsewhere, never failed". There was no elsewhere: nothing
  counted, printed or surfaced an ambiguous pointer, and it stayed inside the
  denominator the caller reports. In this repo's own corpus that was **16 of 463
  live pointers** sitting inside a summary line reading "all ground in code",
  having grounded in nothing. Two resolved by hand were pointing at the wrong
  file's line and could not have failed.

  An ambiguous pointer now produces a violation naming every candidate and the
  remedy:

  ```
  ambiguous code pointer: "rule-builder.ts:1" matches 2 files
  (packages/core/src/rule-builder.ts, packages/ts/src/core/rule-builder.ts)
  — cite a longer suffix so it names one
  ```

  This matches `@nielspeter/eess-crossvalidate`, which has always reported an
  ambiguous citation as a violation with the same remedy.

  **Why this is marked breaking on a `0.x` minor rather than a patch:** it can turn
  a green build red without the consumer changing a line. If your corpus has bare
  filenames that match several files, `check()` will now fail on them. Three ways
  out, in order of preference:
  1. **Cite a longer suffix** — the message names the candidates, so the shortest
     disambiguating prefix is visible without opening either file.
  2. **Sanction the region** where the citation is deliberately historical:
     `<!-- eess-exclude-start <rule-id>: reason -->` … `<!-- eess-exclude-end -->`.
     **This requires `.rule({ id })` on the chain**, because an exclusion comment
     matches a violation by rule id and a chain without `.rule()` has none — the
     comment is then silently inert, with no diagnostic. So
     `pointers(c).that().areLive().should().resolve().check()` (the form this
     README shows) must become
     `pointers(c).that().areLive().should().resolve().rule({ id: 'my/pointers' }).check()`
     before any sanction takes effect. This prerequisite is not new, but it was
     only ever written down in `docs/violation-reporting.md`, far from the place
     you need it.
  3. **Move that rule to `.warn()`** while you work through them — reports without
     touching the exit code.

  No autofix is attached, deliberately — choosing among the candidates is a
  judgement, and a deterministic rewrite would pick whichever sorted first.
  `exact` mode is unaffected — it never consulted suffix matching, so it cannot
  produce an ambiguity.

  With `externalRoots` configured, a root that **resolves** the pointer still wins:
  an in-repo ambiguity is not evidence about an external checkout. If the roots do
  not resolve it — including when none of them is present on disk — the ambiguity
  is reported, naming the roots that were searched. Those two exits used to skip
  silently and to report a false `not in the repo` respectively; both are fixed
  here and both now have tests.

  `@nielspeter/eess-crossvalidate` is named as a courtesy, not because the gate
  required it: its dependency on `eess-md` is an **optional peer**, and every
  import is `import type`, so `check:release`'s dependents graph (which is scoped
  to real `dependencies`) never asked for it. Its own ambiguous-citation handling
  is separate, pre-existing code. **Nothing about its behaviour changes** — if you
  use crossvalidate, there is nothing here to migrate.

- 48bf698: **Breaking (@nielspeter/eess):** an empty source can no longer be declared away, and it gets its own finding

  ADR-014 §4 states the precedence: "an empty source (`sourceEmpty`) outranks any declaration and names
  the source." The evidence gate honoured `declaredEmpty` before it ever read `sourceEmpty`, so a
  hand-assembled receipt could set both and pass. Measured before this change:

  ```js
  finishPreset(collectResult([], { examined: 0, sourceEmpty: true, declaredEmpty: true }))
  // -> green
  ```

  That is a verdict declaring away a source that loaded nothing — the escape hatch the comment beside
  that branch claimed this ADR had closed. It now reds, and so does the same receipt with `notRun`.

  **New finding id: `emitter/source-empty`.** An empty source previously produced the generic
  `emitter/pass-without-evidence`, whose remedy is "widen the selection, or declare it" — both wrong
  here, because no declaration can make an absent source into evidence. The new finding names the
  source and says so: fix the project, the tsconfig, or the glob. If you match on `ruleId`, this case
  moves from `emitter/pass-without-evidence` to `emitter/source-empty`.

  **The zero-examined message no longer names a preset's option.** It said `expectEmpty: true in a
preset's report options`, which ADR-014 §4 forbids at a seam that is frequently not a preset — the
  same defect that made `checkAll([])`'s remedy unreachable. It now names what a hand-assembled receipt
  can actually do: `collectResult(violations, { examined, declaredEmpty: true })`, or `.expectEmpty()`
  on a builder.

  **Every dialect is named at `minor` because every dialect ships this break.** They depend on the
  kernel, so an adopter installing one of them takes the new precedence without asking — and
  changesets propagates a dependency bump as a patch regardless, which is the release a `^0.x` range
  accepts silently (bug 0185's shape).

  **Both seams, not just one.** `mergeCollectResults` exempted a `sourceEmpty` member from its
  dead-member filter — correct for "did this member say why it contributed nothing", wrong once §4
  makes that answer a fault. Fixing only the gate left the two doors disagreeing about one receipt:
  `finishPreset` reddened it while `mergeCollectResults([thatMember, aHealthyOne])` stayed green. The
  merge names an empty-source member now.

  **`sourceEmpty` can now be contradicted, like every other flag that quiets a zero.** A source that
  loaded nothing cannot have yielded units to examine, so `{ examined: 900, sourceEmpty: true }` is
  `emitter/contradictory-evidence` — it used to be silent. `notRun` and `declaredEmpty` beside evidence
  already reddened; this was the one flag in the vocabulary with no falsifier.

  **The contradiction names the flag it contradicts.** `emitter/contradictory-evidence` hardcoded
  `notRun` in its message, so a contradicted `sourceEmpty` told you to "drop the notRun flag" — one you
  never set. It names the actual flag now, with the matching remedy.

  **Not affected:** every builder-produced verdict. A terminal that loaded nothing already carried its
  own source finding and exits before this gate. The population this changes is the hand-assembled
  receipt, which is what ADR-014's gate exists for.

- 725281f: **Breaking** — the published barrels stop re-exporting 37 internal helpers.

  These were on the entry point but were never API: nothing outside their own
  package's `src/` referenced them, no `docs/` page or README taught them, and every
  test that used one reached past the barrel into the source module already. Measured
  before the change: 253 of 664 exported symbols appeared in no documentation at all,
  and these 37 were the subset that no reader could have found and no consumer could
  have learned to use.

  `eess-mermaid` loses the free predicate/condition functions — `haveNameMatching`,
  `areAbstract`, `notDependOnStereotype` and the rest of that block. The documented
  surface is the fluent builder that wraps every one of them
  (`classes(d).that().areAbstract()`), per ADR-003; the free functions were the
  plumbing behind it. Names like `haveNameMatching` looked documented only because
  `docs/classes.md` and `docs/api-reference.md` are the **TypeScript** dialect's pages
  and the names collide.

  `eess-ts` loses glob-evaluator, disk-set, project-registration and diagnosis
  internals. `eess-md` loses nothing (`presentExternalRoots` was removed and then
  restored — see below).

  Kept deliberately, because "unreferenced in this repo" is not the same as
  "accidental" for a library: `taskItems()` and `TaskItemRuleBuilder` are a builder
  entry point exactly like `docs()` and `links()`, `RowMatchOptions` is a **required**
  argument to `rows()`, and `parseClassDiagram` throws the already-documented
  `MermaidUnitParseError`. Seven more went back on the barrel because removing them
  turned them from undocumented API into dead code, which is a different decision than
  this one — they stay visible as undocumented surface in `check:docs-code` rather
  than being quietly deleted.

  `eess-crossvalidate` is named here because it peer-depends on all three dialects.
  It imports none of the removed symbols and needs no change — but a consumer reading
  its changelog should see the break named, not "Updated dependencies" (bug 0185).

  ## Removed with no replacement — the full list

  These 37 are dialect-local. They were never kernel symbols, so
  `@nielspeter/eess/internal` does **not** have them and no import path reaches them any
  more. If you used one, the fluent builder is the supported route.

  **`@nielspeter/eess-ts` (19)** — FAULT_ADVICE, ON_DISK_ADVICE, buildDiskSet, collectCalls, collectObjectLiteralFunctions, diagnoseGlob, emptyProjectAdvice, fromObjectLiteralFunction, globSitesOf, isDeadGlobTree, isDeadSite, isStrictFamily, isTypeOnlyReExport, loadedNothing, registerProjectRoots, registerRootCompilerOptions, resolveFlag, splitGlobArgs, verbatimModuleSyntaxFor

  **`@nielspeter/eess-mermaid` (18)** — areAbstract, conditionHaveStereotype, dependOn, extendClass, extendName, haveAtLeastOneMethod, haveMemberNamed, haveMethodNamed, haveNameEndingWith, haveNameMatching, haveNameStartingWith, haveNoMembers, notDependOn, notDependOnStereotype, notExist, notExtendStereotype, notHaveStereotype, predicateHaveStereotype

  The mermaid list is the free predicate/condition block in full. Every one is available
  as a builder method (`classes(d).that().areAbstract()`, `.should().notHaveStereotype(x)`)
  — that is the documented surface per ADR-003, and it is unchanged.

  Two eess-ts entries are worth calling out because their siblings survived:
  `collectCalls` went while `fromCallExpression` from the same module stayed, and
  `fromObjectLiteralFunction` went while `fromFunctionDeclaration` and
  `fromMethodDeclaration` stayed. In both cases the survivor is reachable from a
  documented path and the removed one was not.

- 725281f: **Breaking** — the kernel splits into two entry points. Family plumbing moves from
  `@nielspeter/eess` to `@nielspeter/eess/internal` (ADR-011).

  `@nielspeter/eess` had never declared what its public API was. It was implied — the
  union of whatever the five dialects happened to import — so nothing could check the
  boundary, and 78 engine internals sat on the published surface: `shallowClone`,
  `isRecord`, `resetEdgeCoverage`, the glob-tree vocabulary, the suppression and
  edge-coverage counters. Because `check:family` required each dialect to re-export
  every kernel symbol its own source imports, each of those was published again by
  every dialect that touched it.

  **What moved.** 71 symbols now live at `@nielspeter/eess/internal`. If you import one
  from `@nielspeter/eess`, change the specifier — nothing was deleted or renamed.

  If you consume a DIALECT and hit one of these, note that `@nielspeter/eess/internal`
  resolves for you only if the kernel is hoisted to your `node_modules` root. Under
  pnpm's isolated layout or Yarn PnP it will not: add `@nielspeter/eess` to your own
  dependencies. That is a direct dependency the family otherwise does not ask of you,
  and it is the honest cost of reaching plumbing.

  **What did not move**, because "unreferenced in this repo" is not "not API":
  `correspondence` and `CorrespondenceBuilder` (documented on six pages, and the public
  surface of eess-md and eess-crossvalidate), `reportViolations` and `finishPreset`
  (named seams in ADR-008), and the `ArchJson*` types, which describe the `--format
json` output that `docs/agent-integration.md` teaches.

  Also still on the root, and worth naming because an earlier draft of this changeset
  said otherwise: `globNode` and `globAnyOf` (the constructors a user-written
  `definePredicate` needs to declare its globs — a documented extension point), and
  `CorrespondenceOptions`, `RelationSpec` and `KeyBy` (the parameter types of
  `correspondence()` and `preserveRelations()`, both public). **Do not rewrite imports
  of those five to `/internal`** — they are not there.

  **The dialects' surfaces shrink too.** A dialect no longer re-exports kernel plumbing
  it only uses internally, so `eess-ts`, `eess-md` and `eess-mermaid` each drop what they
  used to forward. For those, the rule above applies — the symbol is a KERNEL symbol and
  `@nielspeter/eess/internal` has it.

  **That rule does not cover the 37 dialect-local symbols removed in the same release.**
  Those were never kernel symbols, so `/internal` does not have them and there is no
  replacement path; see the companion changeset for the list and the reasoning.

  Measured at release: the kernel root goes 156 → 86 exports, with 673 scanned across
  the family's published entry points. All 86 root exports are documented; 116
  dialect-side exports are still undocumented and are reported rather than gated — ADR-011 clause 1
  covers the kernel root, and no ruling covers the dialects yet (bug 0220).

  `@nielspeter/eess/internal` is a published, versioned contract — breaking it still
  needs a changeset. What it is not is API: nothing there is taught by `docs/` or a
  README, and a consumer writing rules never names it. That boundary is enforced inside
  this repo and is convention outside it, which ADR-011's Enforcement table records as
  `manual` rather than claiming otherwise.

  **Also in this release, and narrower than it sounds:** `@nielspeter/eess-crossvalidate`
  raises its peer floors on the four dialects from `>=0.1.1` to the versions current at
  release. `>=0.1.1` admitted any dialect ever published, which since the kernel split can
  resolve **two copies of `@nielspeter/eess`** — and the kernel holds module-level state
  (coverage counters, suppression counters, identity collisions, the cache registry), so
  that state splits silently. If you pin an older dialect alongside crossvalidate you will
  now get an `ERESOLVE` instead, which is the point.

- 4fa5e84: **Breaking (@nielspeter/eess):** every builder's `violations()` returns a
  receipt, and the emitters take one.

  [ADR-014](https://github.com/nielspeter/eess/blob/main/adr/014-the-emitter-refuses-a-verdict-without-evidence.md):
  evidence is required at every seam where a verdict leaves eess, not only at the
  terminal. `CollectResult` is now an `ArchViolation[]` carrying `examined`,
  `sourceEmpty` and `declaredEmpty` as own properties. `finishPreset`,
  `reportViolations` and `throwIfViolations` accept and return it.

  **Why this break exists.** A consuming project shipped four corpus gates as
  hand-rolled loops, importing eess's types and its printer and never a
  `RuleBuilder`. Three went inert in one week — a `continue` on a malformed row, a
  counter that fell from 38 compared against 0, a header count compared against
  nothing. Each printed green. The agent that wrote them had been told to use eess
  properly and had a working rule file in the same directory, so neither
  documentation nor example reached it. The seam had to refuse.

  **What breaks for you.**
  - `.violations()` returns `CollectResult`, not `ArchViolation[]`. It is still an
    array — `.length`, iteration, `map`, `filter` and `for…of` are unchanged — so
    most call sites keep compiling. Across this whole workspace the retype produced
    **15 type errors**, which is the measured size of the migration.
  - **`expect(x.violations()).toEqual([])` now fails.** A deep-equal against a bare
    `[]` compares the receipt's own properties too. Use `toHaveLength(0)`, or
    `expect(v.map((x) => x.ruleId)).toEqual([])` to keep asserting identity.
  - A custom builder's `collectViolations()` must return `collectResult(violations,
{ examined })` instead of an object literal. You get one compile error naming
    the member.
  - Handing an emitter a bare array is now a type error, and at runtime a
    configuration finding — `emitter/no-receipt`.

  **Three new unsuppressable rule ids**, the kernel's first hardcoded ones:
  `emitter/no-receipt` (no evidence at all), `emitter/pass-without-evidence` (zero
  examined, zero violations, no declaration) and `emitter/expired-declaration`
  (declared empty, then examined something).

  **A preset that examines nothing now says so**, which is the point and the part
  most likely to redden an existing build. If your corpus legitimately has none of
  a preset's subject — no ER diagrams, no exemptions — declare it with
  `expectEmpty: true`, now on `PresetReportOptions` and therefore on every preset
  in the family. The declaration **expires**: the day the subject appears, it reds
  with `emitter/expired-declaration`. That expiry is what makes it a declaration
  rather than a mute button, and it is why `overrides: { id: 'off' }` is not
  accepted as one — an instruction eess would have to read intent into, and a claim
  nothing can contradict.

  `--format json`'s `summary` gains `examined` (`null` when the caller supplied no
  evidence), because `JSON.stringify` drops an array's own properties.

  The five dialects are named because the break is the kernel's and their
  changelogs should say what changed rather than "Updated dependencies"
  (bug 0185). The four with a barrel — `eess-ts`, `eess-mermaid`, `eess-md` and
  `eess-gherkin` — also re-export the receipt seam, so a standalone consumer of one
  of them never needs a second kernel install to build, merge, report or finish
  one. `eess-crossvalidate` is the exception: it ships flat entry files rather than
  a barrel, and each carries only what its own bindings use, so reaching the
  constructors from there may still need the kernel directly.

- 4fa5e84: **Breaking (@nielspeter/eess):** `presetConstructsNothingViolation` is removed
  from `@nielspeter/eess/internal`.

  It had **no call site anywhere**: not in any of the five dialects, not in this
  repo's scripts, not in a test. Measured before removal — the only occurrence of
  `presetConstructsNothingViolation(` in the workspace was its own definition. It
  was a constructor for a finding nothing constructed, which is
  [bug 0190](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md):
  an id with no producer reads as coverage while certifying nothing.

  **Deleted rather than wired**, and that is the decision worth naming. The obvious
  fix was to give it a caller. It was rejected because the finding it produces
  names `(presetName, optionsHint)` — dialect vocabulary the kernel emitter cannot
  know — and because
  [ADR-014](https://github.com/nielspeter/eess/blob/main/adr/014-the-emitter-refuses-a-verdict-without-evidence.md)
  makes the emitter refuse an evidence-free verdict directly, which reaches every
  hand-assembler rather than only the presets someone remembered to guard. A
  finding with an id and no producer is bug 0190's shape with a label on it.

  The preset-shaped diagnosis it was meant to carry already exists dialect-side and
  is unchanged: `eess-ts`'s `assertEnabled` builds it with its own `ruleId`,
  `bypassFilters` and remedy.

  **Nothing that ran before stops running.** `dispatchRule`, `validateOverrides`,
  `throwIfViolations` and `finishPreset` are untouched, and the `'off'` /
  `'warn'` / `bypassFilters` precedence in `dispatchRule` is unchanged — the test
  pinning it still passes.

  The five dialects are named because they depend on the kernel and this is a
  removed export, so their changelogs should say what changed rather than
  "Updated dependencies" (bug 0185). None of them imported it; none needs a source
  change.

  **New (@nielspeter/eess, @nielspeter/eess-ts):** `EMITTER_CONTRADICTORY_EVIDENCE`
  (`emitter/contradictory-evidence`) joins the three emitter rule ids on both roots.

  It fires when a receipt marked `notRun: true` carries a non-zero `examined` or a
  violation — a rule that never ran can have neither. `notRun` is the flag that
  exempts a member from `mergeCollectResults`'s dead-member filter, so without this
  it was the one thing in the evidence vocabulary that could quiet a zero and could
  not be contradicted. `declaredEmpty` always had its expiry; this is the same
  property for the third state.

  Additive: nothing that was green goes red unless it was already claiming both
  that a rule did not run and that it examined something.

- 99a00d4: **Breaking (@nielspeter/eess, @nielspeter/eess-ts): `throwIfViolations` is removed from the public surface.**

  It is gone from three barrels: the kernel root (`@nielspeter/eess`), the
  `eess-ts` root, and the `@nielspeter/eess-ts/presets` subpath.

  **What to do instead.** The call was a one-line alias for `finishPreset` in its
  default mode, and always had been. Replace

  ```ts
  throwIfViolations(violations)
  ```

  with

  ```ts
  import { finishPreset } from '@nielspeter/eess-ts/presets'

  finishPreset(violations, { report: 'throw' })
  ```

  It is on all three barrels, so the import line does not move wherever you took
  the old one from:

  ```ts
  import { finishPreset } from '@nielspeter/eess'
  import { finishPreset as fromTsRoot } from '@nielspeter/eess-ts'
  import { finishPreset as fromPresets } from '@nielspeter/eess-ts/presets'
  ```

  Behaviour is identical — emit to stderr, then throw one aggregated
  `ArchRuleError`. Taking the option explicitly is the point: you can choose
  `report: 'return'` or `'warn'` at the same seam, which the alias hid.

  On `@nielspeter/eess-ts/presets` that became true in this release: the alias was
  published on that subpath and its replacement never was, so `finishPreset` is
  added there now. If you import from `/presets`, you need this version or later
  for the migration to resolve.

  **Why an alias was worth removing.** Not because it was unsafe — your current
  call is type-correct and always has been. It goes because it was a second name
  for one door, and the name hard-coded a choice that belongs to you: whether a
  preset throws, returns its violations, or warns. `finishPreset` makes that an
  argument you pass rather than a decision baked into which function you call.

  The four dialects take a **minor**, not a patch. They do not use the symbol, but
  they depend on the kernel, so this break reaches an adopter through whichever
  dialect they installed. A patch would not be enough: changesets propagates an
  inherited bump as a patch whatever the config says, and a patch is the release
  your caret range takes without asking, under a changelog reading "Updated
  dependencies". Naming them at minor is the only way you get told.

### Patch Changes

- 725281f: Every package removes `dist/` before it builds.

  `tsc -p` overwrites; it never deletes. A source file that is deleted or moved left
  its `.js` and `.d.ts` behind forever, and `dist/` is gitignored, so nothing showed
  it. Measured before the fix: **36 orphaned `.d.ts`** across the workspace — 34 in
  `eess-ts` — the oldest from plan 0165's engine copy, whose `src/` counterparts no
  longer exist.

  That is shipped output, not a local artifact: `dist/` is what a consumer installs.
  It also silently corrupts any measurement that reads the emitted types — a survey
  of the dialects' public type surface was run against `dist/` during this work and
  answered from files whose source had been deleted.

  `check:integrity` now requires every package that builds to clean first. It checks
  the mechanism rather than scanning for stale files: after this change there are
  never any, and a check that cannot fail is worth less than no check (ADR-009). What
  can still regress is a package added later with no `prebuild`, and that is what it
  catches.

- 8247a3c: Document how to resolve a citation form `adrEnforcement` does not know.

  The preset's citation check recognises a backticked file path and an `it('…')`
  title. A Mechanism cell citing a rule id from your own architecture tool matches
  neither, and three places — the docs page, this README and the preset's own
  docstring — said "compose your own gate" without showing how. A consuming project
  read all three, concluded the dialect could not do it, and wrote fifty lines of
  its own.

  The compose path is two primitives that already ship: `rows()` over the Mechanism
  column, and `correspondence().beComplete({ direction: 'both' })` against the set
  you hold. The docs page gains the worked recipe; `adrEnforcement`'s docstring and
  the README point at it. No code changes. The docstring ships in the published
  types, which is why this is a patch rather than `none`.

- 488931a: Document the corpus listing surface.

  `corpus()` returns a `Corpus` you can inspect — `documents()`, `root`, `fileIndex` — and
  `features()` returns a `FeatureSet` with `root`, `features()` and `scenarios()`. Both were
  public API and documented nowhere: measured before this change, `documents()`, `root` and
  `fileIndex` appeared in **0** files under `docs/` and **0** package READMEs.

  This is what you reach for when a gate passes and you want to know what it passed _over_ —
  a `0` from `documents().length` means the globs matched nothing, not that all is well.

  No code changes; the README that ships with each package gains a section, which is why
  this is a patch rather than `none`.

- 00b7720: Correct the `frozen` documentation: pointers in frozen documents are not examined at all

  `CorpusOptions.frozen` and `MdDocument.frozen` both documented frozen documents
  as ones "whose drift is reported but never failed", and the package README said
  the same in a copy-pasteable example. Measured: the pointer rule selects
  `.areLive()`, so a frozen document's pointers are filtered out before evaluation
  — nothing is reported. Links in frozen documents _are_ still gated, which is the
  half that was always true.

  No behaviour changes. The docs now say what the code does, and point at the
  one-line recipe for the report the old wording implied you already had:

  ```typescript
  pointers(c).that().areFrozen().should().resolve().warn()
  ```

  `.areFrozen()` and `.warn()` both already shipped; they were undocumented, which
  is why the capability read as missing.

- 39517a3: One path-suffix resolver, shared by the dialects that had written it twice

  `eess-md` resolved `path:line` code pointers against the repo's file index;
  `eess-crossvalidate` resolved `.feature` citations against a feature set. Same
  algorithm, same three-way answer (exact / unique suffix / ambiguous), same
  exact-wins precedence — and, after the ambiguity work in bug 0254, the same
  "cite a longer suffix" remedy. Two implementations of one idea.

  `pathSuffixIndex` now lives in the kernel behind `@nielspeter/eess/internal`, and
  both dialects call it. It is pure string work over a list of paths — no
  `ArchProject`, no ts-morph — which is the same argument `PathUniverse` already
  makes for living there.

  **No behaviour changes.** Both dialects' existing tests pass unchanged (119 and
  89, none edited — no test file under either package is in the diff), and the
  messages were already identical. Confirmed independently by differential fuzzing
  old against new over 20,000 generated citations. `eess-crossvalidate`'s
  internal `resolveFeature` is deleted; it was not reachable through the package's
  `exports` map, so nothing an adopter could import has moved.

  One small improvement rode along: `resolveFeature` rebuilt its path list on every
  citation, and the index is built once per binding.

  `@nielspeter/eess` takes a `minor` because `/internal` is a published subpath and
  this adds an export to it. The dialects take a `patch` — they lost private code
  and gained nothing an adopter can observe.

- Updated dependencies [48bf698]
- Updated dependencies [3a68b5c]
- Updated dependencies [8934365]
- Updated dependencies [725281f]
- Updated dependencies [abc5957]
- Updated dependencies [e82c27d]
- Updated dependencies [95bedfb]
- Updated dependencies [725281f]
- Updated dependencies [725281f]
- Updated dependencies [d4e586c]
- Updated dependencies [3c58845]
- Updated dependencies [39517a3]
- Updated dependencies [4fa5e84]
- Updated dependencies [4fa5e84]
- Updated dependencies [99a00d4]
  - @nielspeter/eess@0.5.0

## 0.5.0

> **Upgrading from 0.3.0? Read the 0.4.0 section below as well.**
> 0.4.0 was versioned but **never published to npm** — the last release
> of this package was 0.3.0, so this release carries two minors' worth of
> changes. A `## 0.4.0` heading normally means "a version you already
> have"; here it does not, and some of the changes that will affect your
> build are in it.

### Minor Changes

- 7031427: A rule that selects subjects and asserts nothing about them now fails — bug 0155.

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):** a rule
  written as `.that().<predicate>.should()` with no condition after it used to
  pass in **total silence**. It now produces an unsuppressable configuration
  finding, so a build that was green on such a rule will go red on upgrade with
  no code change of its own.

  That is the fix working. Such a rule cannot fail, so it certifies nothing while
  reading as coverage — the false-green class ADR-009 and ADR-010 exist to make
  unrepresentable.
  - **The guard was unreachable, not merely quiet.** It tested
    `_conditions.length === 0 && _phase === 'predicate'`, and `should()` sets the
    phase to `'condition'` — so for every rule shape the DSL documents it could
    never fire. Even the stderr warning it was routed to never appeared. The
    `_phase` term is gone.
  - **A finding, not a warning**, per ADR-009 rule 1's discriminator: the remedy
    is not optional. There is no state in which "keeps asserting nothing" is
    correct — add a condition, or delete the rule. (`no-silent-catch` and
    `no-empty-bodies` stay `warn` precisely because they carry suppressible false
    positives a reader must judge one by one. This carries none.)
  - **`bypassFilters`**: `error` regardless of `.asSeverity('warn')`, refused by
    `.excluding()`, skipped by diff and baseline. It reports that the rule's own
    instrument is broken, not a fault in what was examined.
  - **A dead selector still reports as a dead selector.** This finding fires only
    when subjects were actually selected; a rule with a dead glob and no
    condition reports the dead glob, the more useful root cause.
  - **Every builder gives the same answer.** `slices()`, `schema()`,
    `schemaFromSDL()` and `resolvers()` carried the identical branch as a stderr
    warning and now fail too, each with its own remedy. Fixing only the kernel
    would have left one DSL with four different answers to the same mistake.

  **Every dialect is named deliberately.** The behaviour change is in the kernel,
  but an adopter installs `eess-ts` (or `-md`, `-mermaid`, …) and reads _that_
  package's changelog. Declaring only the kernel would route this text to a
  package they may not know exists, while their own changelog said "Updated
  dependencies" — the standalone-sufficiency failure `check:family` exists to
  prevent, in documentation rather than code.

  **Migration:** each finding names the rule and both remedies. Add the condition
  you meant to assert, or delete the rule. If a rule was deliberately held as a
  reusable _selection_, keep holding it — the finding fires only when a rule is
  actually executed, not when a selection is derived from.

  Measured before landing: **zero** assertion-less rules across this repo's own
  five gate files, and one affected test — a kernel contract test that was green
  for the wrong reason and is rewritten here to prove its contract directly.

- 5c4a3ec: New kernel re-exports closing real standalone-sufficiency gaps — plan 0089 Phase 1.

  **Fixed (0.x — minor signals the addition, not a 1.0 stability claim):** each
  sibling dialect promises to be a complete tool on its own — a user installing
  only one package gets everything they need, with no second, direct
  `@nielspeter/eess` install. A new `family.rules.ts` dogfood gate
  (`check:family`) now asserts this mechanically, and running it against the
  real repo for the first time surfaced genuine gaps in every dialect:
  - **`@nielspeter/eess-mermaid`** was missing `marksAssertsCardinality` — the
    one kernel symbol `conditions/class.ts` used internally that its own
    `core/index.ts` barrel didn't carry.
  - **`@nielspeter/eess-gherkin`** had **zero** kernel re-exports before this
    fix, despite its own `builder.ts` importing `RuleBuilder`, `Condition`,
    `Predicate`, and `ArchViolation` directly. All four are now re-exported.
  - **`@nielspeter/eess-crossvalidate`** — the family's binding tool, and the
    one dialect with no allowlist exception — had none of its 7 flat entry
    files (`mermaid-ts`, `md-ts`, `md-mermaid`, `files`, `md-gherkin`,
    `gherkin-ts`, `md-mermaid-er`) re-exporting the kernel symbols each one
    imports (`correspondence`, `finishPreset`, `ArchViolation`, `Direction`,
    `Selection`, `ElementInfo`, `PresetReportOptions`). Each subpath now
    re-exports exactly what it itself imports.
  - **`@nielspeter/eess-md`** had **zero** kernel re-exports before this fix,
    despite `rules/ledger.ts`/`rules/adr.ts` using `RuleBuilder`, `Predicate`,
    `Condition`, `ConditionContext`, `ArchFix`, `PresetReportOptions`,
    `PresetBaseOptions`, `finishPreset`, `generateCodeFrame`, `not`,
    `dispatchRule`, `validateOverrides` internally. All now re-exported. Also:
    `correspondence`/`CorrespondenceBuilder` — required by this package's own
    README example (`rows()` + `correspondence()`, the flagship way to bind a
    markdown table to code) but never actually re-exported, so that documented
    example did not compile against `@nielspeter/eess-md` alone; found in
    review, fixed the same way.
  - **`@nielspeter/eess-ts`** gained its whole preset-authoring toolkit
    (`reportViolations`, `dispatchRule`, `validateOverrides`,
    `throwIfViolations`, `finishPreset`, `presetConstructsNothingViolation`,
    `RuleSeverity`, `PresetBaseOptions`, `PresetReportOptions`, `ReportMode`,
    `ReportOptions`) at the package root — a convenience, not a gap fix: these
    were already reachable via the `/presets` subpath, and 0088 already
    ratified "root or presets" as satisfying standalone sufficiency for this
    package. No second install was ever required here.

  **Migration:** none needed — every change here is a new, additive re-export.
  Nothing that worked before stops working.

- 7031427: **Breaking (@nielspeter/eess)** — a second `.should()` no longer discards the
  first assertion (bug 0156, the kernel half). 0.x, so a minor signals it.

  The kernel's `RuleBuilder.fork()` cleared the condition list, so
  `.should().X().should().Y()` silently dropped `X`. A rule that asserted two
  things asserted one, and nothing reported the loss — a false green in the
  engine itself.

  **Read this if you write rules with `eess-md`, `eess-mermaid` or
  `eess-gherkin`.** All three extend the kernel's `RuleBuilder`, so all three
  carried this. On upgrade, a rule spelled with two `.should()` calls starts
  enforcing the assertion it was silently dropping, and **can report violations it
  never reported before**. Those findings were always real; they were being
  discarded. Check each one on its merits rather than re-baselining.

  The dialects are named at `minor` rather than inheriting a `patch` because the
  change is observable in their output (bug 0185).

  **`eess-ts` is named too, and it is the one dialect this does not actually
  change.** It carries its own copy of the builder stack, already fixed, so its
  behaviour is identical before and after. `check:release` required it anyway and
  is right to: the rule reads the dependency graph, and eess-ts really does depend
  on `@nielspeter/eess`, so an adopter of eess-ts would otherwise inherit this
  release as a silent patch. That the declaration over-states what changes _for
  that one package_ is a consequence of the duplication, not of the rule — the
  gate cannot know a dialect quietly stopped using the kernel module it depends
  on. Recorded rather than waived.

  **Why it was one-sided.** `eess-ts` got this fix when plan 0165 copied the
  upstream engine in; the kernel did not, and nothing recorded the split. The
  duplication that allows it is [plan 0188](https://github.com/nielspeter/eess/blob/main/work/plans/0188-unify-the-duplicated-engine-modules.md).

- 121f46b: `honestyAtClose` is now expressed through the builder DSL (`docs()` / `taskItems()`), not raw corpus iteration — bug 0131.

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):** a corpus that
  previously passed `honestyAtClose` silently on a dead or misconfigured selector
  can now fail on upgrade with no code change of its own — this is the same
  "a rule that examines zero units now throws by default" mechanism plan 0088
  landed on the kernel, now reaching this preset.
  - **The header/placement check (`ledger/state-folder-mismatch`) now inherits the fold's fail-closed evidence gate.** Previously `honestyAtClose` hand-iterated the corpus directly, calling no `RuleBuilder`/`TerminalBuilder` — invisible to every kernel-level guarantee, including the zero-examined guard plan 0088 landed. A dead selector (e.g. a `boardFiles` config that absorbed every real document) could pass silently forever. It is now caught by default: an examined-zero header selection fails loudly instead of reading as "nothing to report."
  - **New option `expectEmptyHeaders`.** A corpus that may legitimately hold zero non-board documents right now — a freshly-bootstrapped lane before its first real item is authored — needs to declare this explicitly (it isn't inferrable). Per ADR-010 the declaration expires: the day a real document appears, it must be removed or the build fails on the stale declaration itself.
  - **The two done-item-scoped checks (`ledger/silent-open-box`, `ledger/deferred-none-lie`) are also now protected against a broken selector** — but narrower than the header check: they're guarded against corruption of the specific predicates that scope them (`belongsToADoneItem`, `hasDeferredDisposedBox`), verified by independent sabotage-testing of both, not against corruption of the shared `isDoneItem`/`collectTaskItems` machinery all three checks ultimately depend on. A corpus with an established history (never legitimately zero done-items) should assert that on top, the way `scripts/check-ledger.mjs` now does for this repo's own corpus — see that file for the pattern.
  - Detection logic and messages are unchanged — same regexes, same `findState`/`isDoneItem` helpers, same violation text. Only the iteration mechanism changed; output over the real corpus is byte-identical to before this fix.

  **Migration:** if your own corpus has a lane that may legitimately be entirely board files right now (e.g. a `kit/`-seeded lane before its first item), pass `{ expectEmptyHeaders: true }` to `honestyAtClose` for that lane and remove it once the lane has real content. If a lane's done-item checks previously relied on a silently-broken `belongsToADoneItem`/`hasDeferredDisposedBox`, that's now reported rather than silent — fix the underlying selector.

### Patch Changes

- Updated dependencies [7031427]
- Updated dependencies [7031427]
- Updated dependencies [26f7352]
- Updated dependencies [7031427]
  - @nielspeter/eess@0.4.0

## 0.4.0

### Minor Changes

- 928ce4a: Fold ts-archunit's fail-closed engine into the kernel (plan 0088), porting
  its ADR-008/ADR-009 doctrine as eess ADR-009 (Agent-First Failure Surfaces)
  and ADR-010 (A Pass Is Constructed From Evidence).

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):**
  - **A rule that examines zero units now throws by default.** Previously,
    many rule shapes silently passed when a predicate matched nothing, a
    glob resolved to no files, or a project loaded no source at all —
    indistinguishable from "correctly found nothing wrong." That's now an
    unsuppressable configuration finding (`bypassFilters: true` on the
    violation) unless declared intentional with the new `.expectEmpty()`
    chain method. `.excluding()` and inline exclusion comments cannot
    silence it; ordinary `.check({ baseline })`/`.check({ diff })` filtering
    doesn't either.
    **Migration:** if a rule you own legitimately expects an empty corpus
    right now (mid-migration, a folder not yet populated), add
    `.expectEmpty()` to the chain. Everything else needs no change — the
    new throw only fires where the rule's own instrument was already silently
    broken.
  - **A held selection is no longer mutated by chain methods.**
    `.that()`/`.excluding()`/`.rule()`/`.because()`/`.expectEmpty()` (and
    `RuleBuilder`'s `.addPredicate()`/`.addCondition()`) now return an
    independent copy instead of mutating `this` — a real bug fix (a second
    rule built from a held selection could previously inherit the first
    rule's narrowing/exclusions/id silently). Code that relied on the old
    in-place mutation (holding a builder variable across multiple mutating
    calls and expecting each call's effect to be visible through the
    original reference) will behave differently — correctly. No known
    consumer code does this; it's named here in case any does.
  - **`eess-ts`'s `layeredArchitecture()` preset's `restrictedPackages`
    option now correctly enforces.** It silently under-enforced before (a
    discarded accumulator only worked by accident under the old mutation
    semantics) — an existing ruleset using this option may see new,
    correct violations it was never actually checking for.

  **Unchanged:** predicate/condition semantics and names, rule syntax,
  `// eess-ts:disable` comment syntax, `arch-baseline.json`'s format,
  `ruleId`/`because`/`Fix:`/`Docs:` violation fields, the existing
  `eess-ts` test suite (1961 tests) — only ~13 of which needed updating,
  each because it asserted the old silent-pass as if it were a feature,
  not because any rule-authoring API changed.

  **New, exported from both `@nielspeter/eess` and `@nielspeter/eess-ts`:**
  `CollectResult`, `.expectEmpty()`/`.expectNonEmpty()` (the latter is the
  sharper opposite — it overrides a `.notExist()`-shaped condition's own
  cardinality exemption, reddening if the corpus you declared "must have
  subjects" doesn't), `marksAssertsCardinality`/`assertsCardinality` (the
  extension point for a custom `defineCondition()` to gain the same
  exemption `.notExist()` has), `Matcher`, `BaselineFilter`/`DiffFilterLike`.
  `reportViolations`/`finishPreset` are now also reachable from
  `@nielspeter/eess-ts/presets` for a standalone consumer building a custom
  preset.

  `@nielspeter/eess-md`, `-mermaid`, `-gherkin`, `-crossvalidate` ship no
  source changes of their own in this release — the minor bump tracks the
  kernel's dependency range (their `RuleBuilder<T, P>`/`correspondence()`
  usage inherits the new evidence gate for free) and, per plan 0088's own
  "family boundary" note, is a live capability the moment a consumer
  upgrades: an existing rule in any of these dialects that silently passed
  on an empty corpus will now throw too, not staged behind a later opt-in.

### Patch Changes

- Updated dependencies [928ce4a]
  - @nielspeter/eess@0.3.0

## 0.3.0

### Minor Changes

- 3a4600b: `resolve()` can now resolve a link naming a real directory, even with no index
  file: `LinkResolveOptions.resolveDirectories` (default `false`).

  A link to `./fixed/` (or `./fixed`, no trailing slash — both forms resolve)
  was always reported broken if `fixed/` had no `tryIndex` file inside it, even
  though the directory genuinely exists and GitHub/GitLab render it fine as a
  listing. There was no resolvable shape for "this is a directory" at all —
  `tryIndex` only covers "this directory's page is its index file," a different,
  narrower claim.

  ```ts
  links(c).that().areInternal().should().resolve({ resolveDirectories: true })
  ```

  Directory existence is derived from the corpus's own file index — every
  indexed file's ancestors are known directories — so this costs no new
  filesystem access.

  **Off by default, deliberately.** Widening what "resolves" means is a false
  green waiting to happen: correct for a repo-hosted corpus (GitHub, GitLab
  render any real directory), wrong for a static-site corpus where a bare
  directory with no index is not a page the site would actually serve. Existing
  callers see no behaviour change unless they opt in.

### Patch Changes

- cd0361b: `linkResolves()`'s broken-link message now names the near-miss when the
  target is a real directory: `broken link: "./guide/" does not resolve to a
file in the repo — "docs/guide" is a real directory; this check runs with
resolveDirectories off`.

  Before this, a link to a real directory with `resolveDirectories` off and a
  link to a target that doesn't exist at all reported the identical generic
  message. A corpus that deliberately runs different resolution profiles for
  different regions (a static-site guide vs. repo-hosted markdown, say) gave an
  author no way to tell, from the message alone, which case they'd hit.

  The hint only appears when it's true — a genuinely nonexistent target keeps
  the plain message unchanged — and is computed lazily, only when a violation
  is actually being reported, so a clean corpus pays nothing extra.

- d54b041: Fix `honestyAtClose`/`ledgerStats` silently misreading a `**State:**` line when
  `states` is an empty array — a legitimate config for a lane where nothing is
  ever ledger-closed (a corpus-content vocabulary this repo now uses for its own
  proposals lane, where the review outcome is a separate field, not a second
  `State` token).

  `stateMatcher([])` built its regex's capture group from zero alternatives —
  `()`, a zero-width match that fires at almost any position — so every genuine
  `State:`-shaped line was read as "readable, value `''`" instead of falling
  through to the unreadable-token fallback. Callers passing a non-empty
  `terminalStates` were never affected. A caller passing `terminalStates: []`
  (the only way to trigger this) still got the right answer from `isDoneItem`,
  but only because `[].includes('')` happens to be `false` — not because
  `findState` reported "no known state" for the right reason. `ledgerStats`'s own
  `withReadableState`/`unreadableState` counts were wrong for such a lane: a
  directory full of `State:`-shaped records would report as `withReadableState`
  instead of `unreadableState`, which matters to any caller distinguishing "has
  state-shaped content" from "has content in my declared vocabulary" — exactly
  the distinction a coverage-style check needs.

  Fixed with a one-line guard: an empty vocabulary now never matches, forcing the
  documented unreadable-token fallback for every path. No change to any existing
  caller with a non-empty `states`/`terminalStates`.

## 0.2.0

### Minor Changes

- b8d8517: `honestyAtClose` now actually runs its state↔folder placement check, and lets a
  corpus declare its own `State:` vocabulary (bugs 0118, 0119).

  **Read this before upgrading — the placement check may have been silent in your
  corpus too.** It located the `State:` token by scanning from the top of the
  document and stopping at the **first** `##` heading. The common template puts it
  one heading further down:

  ```markdown
  # Plan 0060: …

  ## Status

  - **State:** Done
  ```

  For any document in that shape the token was never found, so the check returned
  without a word. In the repo this preset was written for, that was **every single
  record** — 55 of 55 with a `State:` line — and the gate reported `0 findings` for
  its entire existence. The region is now the preamble **and the first section**,
  so both shapes are read. Expect placement findings on first run; they are drift
  that was always there.

  **New: `states` and `terminalStates`.** The vocabulary was hard-coded to
  `Draft | Ready | Open | Done | Won't-do`. A corpus with a different one — a bug
  lane closing on `Fixed`/`Rejected`, say — can now declare it:

  ```ts
  honestyAtClose(corpus, {
    states: ['Draft', 'Ready', 'Fixed', 'Rejected', 'Parked'],
    terminalStates: ['Fixed', 'Rejected'],
  })
  ```

  **The value is matched against your declared vocabulary**, not grabbed as the
  next whitespace-delimited run — so `**State: Done**`, `- **State:** Done.`,
  `**State**: Done`, an emphasised `**Done**`, a lowercase `done` and a
  smart-quoted `Won’t-do` all read as the states they obviously are. A colon is
  required, so a prose line like `Stateless rendering is the default` is not a
  state declaration. Multi-word states (`In progress`) work.

  **New finding: `ledger/unknown-state`.** A `State:` token outside the declared
  vocabulary is now reported rather than skipped. Previously an unrecognised token
  looked identical to "no state at all" and disabled the placement check for that
  document silently — a check that stops running without saying so is the failure
  this preset exists to prevent. If you use tokens outside the default set, declare
  them in `states` or correct them; do not expect silence.

### Patch Changes

- Updated dependencies [0385ecb]
  - @nielspeter/eess@0.2.2

## 0.1.2

### Patch Changes

- Updated dependencies [2f219de]
  - @nielspeter/eess@0.2.0

## 0.1.1

### Patch Changes

- Verify the tokenless release pipeline (OIDC trusted publishing + provenance) end-to-end. No API changes.
- Updated dependencies
  - @nielspeter/eess@0.1.1
