# [Spike 1109](./1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md): what bounds eess-md's walk, without making a green a lie

Run 2026-12-28, about two and a half hours of a three-hour box, read at `eess-md-adoption-records` d5ecd243, for
[bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md). Nothing was built in product code: the released packages (eess-md 1.0.6, `eess` 1.0.6, `eess-binding` 1.1.0,
from PyPI on Python 3.12 and from npm on Node 24) were measured as they are, and two designs were measured by changing
the installed host's one request in a scratch install. The question: a corpus lists every file under the project's
folder so that a link or a `path:line` pointer to any file resolves; an adopter's tree has four million files in one
folder git ignores; what may bound the walk, and what does each bound do to an answer.

**Answer: only not entering the folder spares the cost, and the two honest ways to decide which folders are not entered
are the author's own word and git's. The author's word is small, changes no answer for anyone who does not write it, and
is recommended first. Git's listing is the better default and is a break, so it is a proposal with a decision record,
not a fix. A third thing was found on the way: on a disk that has already read the names, nine tenths of the walk's
time is the engine's own work for each path, not the disk's.** The spike ends in this recommendation and writes no
plan: the first step adds a public option, which this repository takes through a proposal (the last line of [bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md)
says so of this very option).

## What the records already say

1. **The index is every file, on purpose.** `corpus()` asks the engine to walk the root
   (`packages/md/src/corpus.ts:90`, `packages/md/python/src/eess_md/_runtime.py:324`), the engine walks it leaving out
   folders by name only (`native/crates/eess-md-native/src/cmd/loaded.rs:544`, the kernel's
   `native/crates/eess-kernel-native/src/file_walk.rs:20`), and the roots and `ignore` are read after it
   (`native/crates/eess-md-native/src/corpus_load.rs:172`). The guide says so (`docs/markdown.md:81`).
2. **The request already has two doors.** The load request takes `walk` with the names of the folders not entered, or
   a `fileIndex` the host made itself (`native/crates/eess-md-native/src/cmd/loaded.rs:505`, `:548`). Node sends the
   seven names; Python sends `true` and leaves the list to the engine, "for a copy here would be another verdict where
   the two part".
3. **The family has already said what a file CI cannot see is worth.** A text corpus refuses a key under one of the
   seven names: "a directory corpus() never walks — a test over it would pass on a file CI cannot see"
   (`native/crates/eess-md-native/src/corpus_load.rs:379`). And [bug 0446](../bugs/0446-a-link-to-an-untracked-file-resolves.md), open since October, is the same thought for a
   file git does not track: green on the author's machine, red in a clean checkout.
4. **`ignore` was documented into what it does.** [bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md)'s reporter wanted `ignore` to keep the walk out; the record
   kept the behaviour (a link into an ignored folder resolves, by design) and corrected the words.
5. **A gate of this repository already asks git.** `check:mermaid-parses` reads "the Markdown git sees" with
   `git ls-files --cached --others --exclude-standard` (`scripts/check-mermaid-parses.mjs:54`), and refuses by name
   where git cannot answer.
6. **The pattern for data an engine cannot read itself is fixed.** The host reads and sends, the engine reads no
   configuration and starts nothing ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clauses 1 and 3; [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) clause 1, proposed, where the host starts the
   project's own tool and passes what it said unread, and clause 5, where no answer is a refusal by name and never an
   empty project).

## Who reads the index

Every reader, in `native/crates/eess-md-native/src`, by what it needs of it:

| reader                                                          | where                                                                            | needs                                 |
| --------------------------------------------------------------- | -------------------------------------------------------------------------------- | ------------------------------------- |
| a link's target, and a folder's page                            | `resolve.rs:1365` (from `:1572`, `:1652`)                                        | one path: is it a file                |
| a link to a folder (`resolveDirectories`)                       | `resolve.rs:1154`, `:1373`                                                       | one path: is it a folder of some file |
| a path an ADR's table or a document cites                       | `adr.rs:599`, `docs_rule.rs:361`                                                 | one path                              |
| a pointer by its exact path                                     | `pointers.rs:146`                                                                | one path                              |
| a pointer by a bare name or the end of a path                   | `pointers.rs:134` (built at `:307`, `:500`, `pointers/cli.rs:199`)               | every file, by its last name          |
| `citedPaths` and a mention's target                             | `pointers.rs:176` (from `queries.rs:491`, `mentions_rule.rs:892`)                | every file, by its last name          |
| a broken link's nearest file by name                            | `resolve.rs:2027` (from `resolve.rs:1954`, `link_rule.rs:1884`, `rules2.rs:225`) | every file, by its base name          |
| `vocabulary({ fromFolders })`                                   | `terms_rule.rs:278`                                                              | every folder                          |
| a dead folder glob of `agreeWithFolder`, and a selector's fault | `agree_rule.rs:394`, `rules.rs:1214`, `corpus_rule.rs:1235`, `rules.rs:525`      | every file, against a glob            |
| the roots: which documents load, and a dead root                | `corpus_load.rs:195`, `:213`                                                     | every file, against a glob            |
| the caller: `Corpus.fileIndex`, a public set                    | `packages/md/src/corpus.ts:77`; `docs/markdown.md:47`                            | every file                            |
| eess-crossvalidate's binding of a corpus                        | `native/crates/eess-crossvalidate-native/src/md.rs:244`                          | every file                            |

Four readers ask about one path, which the disk could answer by itself. Eight need the whole list, and one of them is
public API. So a walk "that descends only where a target could lie" (design b below) is not a change to the walk: it
is a change to what seven readers and one public member are.

## Method

A tree shaped like the adopter's, made by a script under `~/.cache/spike-eess-md-walk` in 59 s: 91 Markdown documents
(60 pages and 30 decisions under `docs/`, one at the top), each page with three links (one leaves `docs/` for a source
file), a pointer by path and a pointer by a bare file name; **4,116,000 empty files** in 4,116 folders of 1,000 under
one folder `data/`; 9,800 files under a `.venv`, 1,200 under a `.next`; a `.gitignore` naming the three; `git init`
and `git add`. The files are empty because the walk reads no content (measured in [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)). Two rules, the adopter's:
internal links resolve, pointers resolve; 211 links and 120 pointers examined in every row below, 0 findings unless
said.

Each row is two runs of `/usr/bin/time` (both shown where they differ), on a disk that had already read the names.
The designs were measured so:

- **today**: the released packages, unchanged;
- **the folder not entered** (designs c and d): `data/` renamed to `dist`, one of the seven names, and back;
- **git's listing** (design a): the host's load request changed to send `fileIndex`, made from
  `git -C <root> ls-files -z --cached --others --exclude-standard`, less what is not a regular file on disk, in the
  walk's order; the engine untouched (the door of point 2 above). The change is to one request, in Python in
  `eess_md/_runtime.py` (`packages/md/python/src/eess_md/_runtime.py:324` in the source) and in Node in
  `native-documents.js` (`packages/md/src/native-documents.ts`, the `load` request), shown under "How design a was
  measured" below with how to repeat it;
- **asking the disk for each target** (design b): not built. Its floor is the row of the folder not entered: 331 calls
  of `stat` and a listing of the roots' folders are below what a run's start costs.

Where the time goes was read with `strace -c` (this machine does not allow `perf`).

## Measured

On the 4,116,000-file tree:

| design                                               | Python: wall, peak     | Node: wall, peak         | index     |
| ---------------------------------------------------- | ---------------------- | ------------------------ | --------- |
| today                                                | 10.4 to 10.7 s, 963 MB | 11.9 to 12.3 s, 1,698 MB | 4,127,094 |
| the folder not entered (c, d)                        | 0.11 s, 38 MB          | 0.10 s, 77 MB            | 11,094    |
| git's listing (a)                                    | 0.09 s, 34 MB          | 0.07 s, 73 MB            | 94        |
| the same tree with 1,000,000 files in `data/`, today | 3.9 to 4.3 s, 274 MB   | 3.4 s, 444 MB            | 1,011,094 |

- **Where today's ten seconds go.** Of the Python run: 9,510 calls of `getdents64` took 0.42 s, 5,075 `openat` and as
  many `close` took under 0.03 s, and no file is asked for by `stat`. User time is 9.0 s of the 10.4. So on a warm
  disk the listing is about 4% and the rest is the engine's work for each path and the memory it takes (51,927 calls of
  `mprotect`; 230 bytes of peak memory a path). `find` lists the same folder in 0.58 s. One cost for each path is in
  plain sight: every file's path is made relative by resolving the working folder and the root again
  (`native/crates/eess-kernel-native/src/file_walk.rs:59`, `native/crates/eess-kernel-native/src/paths.rs:24`); the
  rest was not profiled.
- **The rate is not a constant.** About 5 microseconds a file at 200,000 ([bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)), 4 at one million, 2.5 at four
  million.
- **The adopter's minute is the cold disk.** Its own count of the folder took 76 s where the same count here takes
  0.58 s. Nothing but not entering the folder spares that, and nothing here could make this disk cold again.
- **git answers in 2 ms** on this tree (94 paths: it does not enter a folder that is ignored whole) and in 0.07 s on
  this repository (10,409 paths).

### This repository's own gate

`node scripts/check-corpus.mjs`, the first half of `npm run check:corpus`, in the spike's worktree:

| index             | summary                                         | time           |
| ----------------- | ----------------------------------------------- | -------------- |
| the walk (today)  | 45159 checks across 592 documents, 0 violations | 9.11 s, 9.16 s |
| git's listing (a) | 45159 checks across 592 documents, 0 violations | 7.33 s         |

Every count line is the same in both (documents, links 11212 internal and 70 fragments, pointers 553, mentions 9832
and the rest). The two indexes differ by one file here: the walk has 10,367 paths, git's listing 10,366 that are
regular files (the walk's one more is the prebuilt engine library copied into the worktree, which git ignores). Git
lists 43 paths more that the listing dropped: symbolic links in eess-py's fixtures, which the walk does not list
either. No tracked file lies under one of the seven names, and no tracked file matches an ignore rule
(`git ls-files -ci --exclude-standard`: 0). Why the gate is 1.8 s faster on git's listing was not looked into (one
run).

**No link or pointer of `work/`, `adr/` or `docs/` rests on an ignored file.** Asked without the disk: of 4,396 paths
written in the three folders (link targets, `path:line` pointers, and every path in a code span, so more than the
rules read), `git check-ignore` names 27, all prose in code spans: 24 under `dist`, `node_modules` or `coverage`,
which the walk does not enter today either, and one each of a compiled Python file, a worktree folder and the stock
checkout under `native/`. So design a would move no answer of this gate, in a clean
checkout or in a developer's.

## The designs

| design                                                                 | time on the tree               | what it changes in an answer                                                                                                                                               | costs                                                                                                                                       |
| ---------------------------------------------------------------------- | ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| **a. what git sees** is the index                                      | 0.07 to 0.09 s                 | a link, a pointer, a root or a folder term that reaches a file git ignores no longer finds it; a file under one of the seven names that git sees is found where it was not | a process in every host; a refusal where git cannot answer; an ADR; a break if it is the default                                            |
| **b. ask the disk** for each target, list only the roots               | about 0.1 s (floor, not built) | none for the four readers of one path; the eight that need the list answer from a smaller one, or walk everything when first asked                                         | `Corpus.fileIndex` stops being every file (a break); seven readers redesigned beside it; a bare-name pointer costs today's whole walk again |
| **c. the author names folders the walk does not enter**                | 0.10 to 0.11 s                 | none unless the option is written; then a link into the folder is broken, as one into `node_modules` is                                                                    | one public option; one more list beside `.gitignore`, of one line for a project like this                                                   |
| **c′. `ignore` itself is applied to the walk**                         | the same                       | a link into an `ignore`d folder turns from resolved to broken for every corpus that has one: a right green turned red                                                      | a break of a documented behaviour ([bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md))                |
| **d. more built-in names** (`.venv`, `__pycache__`, `.next`, `target`) | 10.4 s: no help                | a link into a folder of such a name turns broken for everyone                                                                                                              | a list that is never complete; a break for each name                                                                                        |

**a, what git sees.** It is the one design with no list to keep: the project has already said, once, what is not its
own. It is also what a clean checkout holds, so it removes the green that holds only on the author's machine. But a
link to an ignored file is not always that. An ignored file that CI builds before the gate (generated pages, a build's
output that the documents link to) is there for CI and for the reader of the built site: that link is rightly green
today and would be red. So as a default it changes what a rule says where nothing was wrong.

What it needs settled: (1) _Who asks git._ The engine starts nothing and reads no configuration, so the host starts
`git ls-files` and sends what it wrote, unread, and the engine reads it and keeps what is a regular file on disk (a
tracked link, a file deleted and not staged and a submodule's folder are all in git's answer). That is the same few
lines in every host ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)), which is [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md)'s first clause for another tool. A `.gitignore` reader in the engine is
the other way: a new crate (`ignore`, MIT or Unlicense, with `globset` and its tree, none of them in
`native/Cargo.lock` today), which reads nested `.gitignore` files and `.git/info/exclude` but not git's index, so a
file that is tracked under an ignored pattern is read as ignored where git lists it, and the user's global excludes
file needs git's configuration read too. The host's process is exact by construction and the reader is not; the
decision records bind the first. (2) _Where git cannot answer_ (no repository: an export, a container's build
context, a folder above several repositories; no `git` on the path): a refusal by name that fails the run, never the
walk instead, for a fallback is two verdicts for one rule file. Here `git` exits 128 with "not a git repository". A
shallow clone answers as a full one: the listing reads the index, not history. (3) _The seven names_ stop meaning
anything in this mode: an untracked `node_modules` that `.gitignore` does not name is listed (seen in a three-file
repository: the link into it resolved). (4) _A text corpus_ ([ADR-024](../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)) is untouched: its index is its keys. (5) _An
untracked file that is not ignored_ is still listed, so [bug 0446](../bugs/0446-a-link-to-an-untracked-file-resolves.md) stays as it is.

**b, ask the disk.** It answers the adopter's case and keeps every link's answer, and it is the largest: the table of
readers above is its work list, and a caller's `c.fileIndex.size` (the guide's own example) has no cheap meaning left.
A bare-name pointer, which the adopter's documents have, would pay for the whole walk the first time one is met,
which is today's cost with a condition in front. Not recommended.

**c, the author's word.** Cheap, and the engine's half exists: the load request already takes the names of folders
not entered. As a new option it changes nothing for anyone who does not write it. Its weakness is the brief's: a
second place that says what `.gitignore` says. For the adopter that place is one line, for the one folder that
matters; the small ignored folders cost nothing worth a line (11,000 files: 0.1 s). A link into a named folder is
reported broken, which is right: the author said the corpus does not look there, and a rule that cannot look says so
by failing, never by passing. What the proposal must still say: the folder is named by its path from the root, not by
a bare name at any depth (`data` would otherwise also leave out `docs/data/`); a name that matches no folder is
refused, as a dead root is ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)); a root inside a named folder is refused; and the finding for a link into one
says that the corpus does not enter it. Today's finding for a link into `node_modules` does not: it reads "does not
resolve to a file in the repo" and no more (measured; [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md)'s third verification line assumed otherwise).

**c′ and d** are the two that look cheapest and are not. Applying `ignore` to the walk turns a documented, designed
green red. More names is a list of one ecosystem's habits after another, each new name a break for someone with a
link into a folder so named, and it would not have helped: the adopter's folder is called what its data is.

## Recommended

1. **The author's word (c), now.** One option of `corpus()` naming folders the walk does not enter, in every host.
   About three tasks: the engine's load (paths, the two refusals, the finding's words, recorded cases); the option in
   `native/api/eess-md.json` and both hosts; the pages (the guide's paragraph on `ignore`, the Python page) and the
   close of [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md). No ADR, no crate. By `RELEASING.md` it is a `minor`: nothing changes for a corpus that does not
   write it.
2. **The walk's own cost for each path, as a fix under [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md).** Nine of ten seconds on a warm disk are not the
   disk. A profile first, on a machine that allows one; then the fix, which moves no answer and no order. One task
   after the profile, a `patch`. It does not help a cold disk and does not replace step 1.
3. **Git's listing (a), as a proposal with its decision record, not built on this evidence.** One adopter met it, and
   step 1 spares that adopter the minute. It is the design that makes a local green mean what CI's does, which is
   worth more than the speed, and it is the one that needs the owner: it would be the first time a verdict of eess-md
   rests on a tool eess starts. About five tasks after the ADR (the engine's reading and refusals, two hosts, the
   tests, which must make their repository when they run because a fixture cannot hold a `.git`, the pages).

## What needs deciding

- **A proposal for step 1's option** (its name, paths or names, the finding's words). Two inbound records ask for it:
  [bug 0673](../bugs/0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md) and [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md).
- **For step 3, an ADR**: that an eess-md host may start `git ls-files` when the author asked, what it passes, and
  that no answer is a refusal. [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) says "eess starts nothing but Cargo" of eess-rs and is itself proposed; the new
  record would say the same sentence for eess-md and git.
- **For step 3, whether it is ever the default.** As an option it is a `minor`. As the default it is a `major`: by
  `RELEASING.md` "a fix that makes a wrongly green run red is not a break", and by the Python pages "a fix can turn a
  run that was wrongly green red in any release … anything else that changes what a rule says is a major version". A
  link to an ignored file that no clean checkout has was wrongly green; a link to an ignored file that CI builds was
  rightly green. The default would turn both red, so it is the second sentence, not the first.
- **No new crate** in any recommended step.

## What the adopter can do today, with the released package

| workaround                                                               | time           | what it does to the answers                                                                                                             |
| ------------------------------------------------------------------------ | -------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `cwd` set to the documents' folder                                       | 0.11 s         | wrong: 180 findings on a correct tree, every link that leaves the folder (60) and every pointer (120), for the index ends at the folder |
| a text corpus of what git sees (below)                                   | 0.09 to 0.10 s | the same verdict: 0 findings, and a planted broken link and a planted stale pointer are both found                                      |
| the data folder moved out of the tree and linked back by a symbolic link | 0.12 s         | none: the walk follows no link. It means moving the data, which this adopter will not                                                   |

The second is the one to give. It is design a, done by the rule file with what is public today:

```python
import pathlib, subprocess
from eess_md import corpus_from_text, links, pointers

here = pathlib.Path(__file__).parent
seen = subprocess.run(["git", "-C", str(here), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
                      capture_output=True, check=True).stdout.decode().split("\0")
texts = {p: (here / p).read_text(errors="replace")
         for p in seen if p and (here / p).is_file() and not (here / p).is_symlink()}
c = corpus_from_text(texts, roots=["docs/**", "*.md"])
```

Its costs, the first seen and the rest by the option's own words: a finding's location is printed under `/__eess_text_corpus__/<name>/`, not at the file (the
message names the document by its own path); every text file git sees is read by the rule file (and a file that is
not text is read with replacement characters, which no rule here reads); a pointer rule with `external_roots` is
refused over a text corpus; and a link to an ignored file is broken, which for this adopter is the point.

## Risk

- Step 1's list drifts from `.gitignore`. The drift fails safe in one direction (a folder named and later linked
  into: red) and costs time in the other (a new large folder not named: slow, never wrong).
- Step 2 without a profile is a guess; the one cost named above may not be the large one.
- Step 3 read as "faster" and made the default without the major: a right green goes red in a patch release.

## Not measured

A cold disk here (the 54 s is the adopter's; no reading of four million names for the first time was timed on this
machine). The adopter's layout of the data folder (flat, or how deep). Files with content: [bug 1107](../bugs/1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md) measured that
the walk reads none. Windows and macOS. The text-corpus workaround on Node. Design b, which was not built. The
walks of eess-crossvalidate and eess-gherkin, which leave folders out by the same kind of list
(`native/crates/eess-crossvalidate-native/src/files.rs:7`, `native/crates/eess-gherkin-native/src/load.rs:123`) and
were not timed.

## How design a was measured, and how to repeat it

The Python host's request, where `_loaded` asks the engine to walk:

```python
load = _request("load", root=folder, walk=True, options=options, host=WRITTEN)
```

was made, for the measurement, to send git's listing in its place:

```python
out = subprocess.run(
    ["git", "-C", folder, "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
    capture_output=True, check=True,
).stdout
paths = sorted(
    {p for p in out.decode("utf-8", "surrogateescape").split("\0")
     if p and os.path.isfile(os.path.join(folder, p)) and not os.path.islink(os.path.join(folder, p))},
    key=lambda p: [segment.encode() for segment in p.split("/")],
)
load = _request("load", root=folder, fileIndex=paths, options=options, host=WRITTEN)
```

The Node host's `load` request was changed the same way (`fileIndex` in place of `walk`), and since the engine answers
no `fileIndex` to a host that sent its own, the host kept the list it sent as the corpus's `fileIndex`.

**To repeat it**, make the change in the source of a worktree (`packages/md/python/src/eess_md/_runtime.py`,
`packages/md/src/native-documents.ts`), build a wheel and the package from it, and install them into an environment
made of copies: `uv pip install --link-mode=copy --no-cache …`. Never edit an installed file.

**What was done the first time, recorded 2026-12-28.** The first measurement was made by editing the installed
`eess_md/_runtime.py` in a scratch environment. uv installs by hard link from its cache, so that one file was also the
cache's copy of the published wheel and the copy in another environment on the machine that had installed the same
wheel. The edit did nothing unless an environment variable of the spike's was set, so no run of anyone's gave another
answer. It was found the same day by a check of the installed files' hashes against the wheel's record, and the file
was restored from the published wheel. The rule for agents on this machine, never to edit a file under an installed
environment and to make every scratch environment of copies, was written because of it. The figures of design a in
this record are from that first measurement and were not made again.

## Artefacts (outside the repository)

The tree, the two installs and the script that made them were under `~/.cache/spike-eess-md-walk` and are deleted.
The change to the hosts' request was never in the repository.
