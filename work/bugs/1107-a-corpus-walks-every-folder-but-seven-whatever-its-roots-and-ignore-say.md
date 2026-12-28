# Bug 1107: a corpus walks every folder but seven, whatever its roots and `ignore` say

## Status

- **State:** Draft. Measured on eess-md 1.0.6 as released, in Python (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12) and in Node (`@nielspeter/eess-md` 1.0.6 from npm, Node 24), on generated trees of about 260,000 files (the table's held 262,343; the reproduction below makes 260,043). This record is the walk and its measured cost, one second. The adopter's 54 s is not reproduced by it and is a record of its own, [bug 1108](./rejected/1108-a-run-of-eess-md-took-54-seconds-in-an-adopters-tree-and-nothing-here-reproduces-it.md).
- **Severity:** Medium: a cost, never a verdict. A rule over 41 documents takes 0.5 s beside 200,000 files in `node_modules` and 1.5 s beside the same files in a folder of any other name, with twice the memory, and nothing an author writes avoids it. The seven names are a Node project's; a Python project's `.venv` and a Next.js `.next` are not among them.
- **Origin:** inbound · a second Python adopter's run of eess-md 1.0.6 over 91 Markdown documents, 2026-12-28: 54 s with six narrow roots, 75 s with `roots=["**/*.md"]` and an `ignore` for three folders (its figures); measured here on a generated tree
- **Reported:** 2026-12-28

## Symptom

A generated tree: 41 Markdown documents under `docs/`, each with links and a `path:line` pointer; one Python file;
200,000 small files in 20,000 folders under `web/node_modules`; 30,000 under `.venv`; 30,000 under `web/.next`. One rule
file, one corpus with `roots=["docs/**"]`. Each line is one run of `/usr/bin/time eess check`, on a warm disk:

| where the 200,000 files lie                | the rules               | Python: wall, peak | Node: wall, peak |
| ------------------------------------------ | ----------------------- | ------------------ | ---------------- |
| `web/node_modules`                         | links                   | 0.5 s, 58 MB       | 0.45 s, 98 MB    |
| `web/node_modules`                         | links, pointers, titles | 0.5 s, 58 MB       | 0.46 s, 101 MB   |
| `web/archive` (the same folder, moved)     | links                   | 1.5 s, 107 MB      | 1.5 s, 175 MB    |
| `web/archive`                              | pointers                | 1.2 s, 107 MB      | 1.2 s, 158 MB    |
| `web/archive`                              | links, pointers, titles | 1.6 s, 107 MB      | 1.2 s, 186 MB    |
| `web/archive`, `ignore=["web/archive/**"]` | links                   | 1.4 s, 107 MB      | not run          |

(Node's rows are of links, of pointers and of both; it has no third rule.)

What the table says:

- **The roots do not bound the walk.** The corpus names `docs/**` and every folder of the tree is listed.
- **`ignore` does not bound it either.** The guide says so: it "is applied after the filesystem walk and only decides
  which `.md` files become documents" (`docs/markdown.md:81`).
- **A folder is left out by its name alone, and there are seven names.** About one second and 50 MB for 200,000 files,
  once for a rule file, whichever rules it holds.
- Not the cause, each measured: a pointer written as a bare file name, a link that is broken, a link to a folder, a
  git repository around the tree, and 2 GB of large files in a walked folder (0.5 s: no file's content is read by the
  walk).

**What this does not explain** is the adopter's figure: at this rate 54 s would take some ten million files outside
`node_modules`. That observation, what is ruled out for it and what the adopter has been asked to measure are
[bug 1108](./rejected/1108-a-run-of-eess-md-took-54-seconds-in-an-adopters-tree-and-nothing-here-reproduces-it.md), not this record.

**Since explained (2026-12-28).** The adopter counted its tree: 4.1 million files outside the seven names, all but
some 20,000 of them in one folder of data that its `.gitignore` leaves out ([bug 1108](./rejected/1108-a-run-of-eess-md-took-54-seconds-in-an-adopters-tree-and-nothing-here-reproduces-it.md), closed as evidence for this
record). A tree of that shape made here costs 10.4 s and 963 MB in Python and 12 s and 1.7 GB in Node on a disk that
has read the names before, and 0.1 s when the folder is not entered; the adopter's 54 s is the same walk on a disk
that had not. [Spike 1109](../spikes/1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md) has the measurements.

## Reproduction

In a new, empty folder (it writes 262,000 files, about 1 GB of disk blocks, in under a minute):

```bash
uv venv -q --python 3.12 ../venv-1107 && uv pip install -q --python ../venv-1107/bin/python eess-md==1.0.6
python3 - <<'PY'
import pathlib
def many(base, folders, each, ext):
    for d in range(folders):
        p = pathlib.Path(base) / f"pkg{d % 500}" / f"lib{d}"
        p.mkdir(parents=True, exist_ok=True)
        for i in range(each):
            (p / f"f{i}{ext}").write_text("x\n")
many("web/node_modules", 20000, 10, ".js")
many(".venv/lib/python3.12/site-packages", 3000, 10, ".py")
many("web/.next", 3000, 10, ".js")
pathlib.Path("docs").mkdir()
pathlib.Path("service/app").mkdir(parents=True)
pathlib.Path("service/app/main.py").write_text('print("hello")\n')
for i in range(41):
    pathlib.Path(f"docs/page{i}.md").write_text(
        f"# Page {i}\n\nSee [next](./page{(i + 1) % 41}.md) and [the app](../service/app/main.py).\n\n"
        "The entry is `service/app/main.py:1`.\n")
PY
cat > rules.py <<'EOF'
from eess_md import corpus, links

c = corpus(roots=["docs/**"])
RULES = [links(c).that().are_internal().should().resolve().rule(id="links", because="a link leads somewhere")]
EOF
t() { /usr/bin/time -f "%e s, %M KB" ../venv-1107/bin/eess check rules.py --format terminal 2>&1 | tail -1; }
t; t                                  # about 0.5 s
mv web/node_modules web/archive
t; t                                  # about 1.1 s, and twice the memory
```

Run as written on 2026-12-28: 0.56 s and 0.45 s with 58 MB, then 1.14 s and 1.04 s with 109 MB. The table's runs were of
documents with four links each, and a little slower.

## Root cause

`corpus()` lists every file under the project's folder before it reads its roots
(`native/crates/eess-md-native/src/corpus_load.rs:108`), by a walk that leaves out a folder only where its name is one
of `BUILTIN_IGNORE` (`native/crates/eess-md-native/src/mention.rs:31`): `node_modules`, `.git`, `dist`, `coverage`,
`.output`, `.nuxt`, `.vercel` (`native/crates/eess-md-native/src/corpus_load.rs:14`). The list is of every file, not
of Markdown: it is the index that links and pointers are resolved against, which is why a link may lead to any file
of the repository and why `ignore` is kept away from it. That is the design, and the guide describes it.

What the design did not meet before is a project that is not Node's. The seven names are what a Node project builds
and installs into. A Python project's `.venv`, `__pycache__`, `.mypy_cache`, `.pytest_cache`, `.ruff_cache` and
`.tox`, and a Next.js `.next`, are walked and indexed, and eess-md is installed from PyPI into exactly such projects
since its 1.0. And the author has no word for "do not enter this folder": `ignore` is after the walk, and the roots are
read after it too.

## Fix

Not designed. Three directions, which are not alternatives:

- the list of folders never entered gains the names other ecosystems build into, each a decision (a link into `.venv`
  would then be `missing`, as one into `node_modules` is today);
- an author's word for a folder the walk does not enter, which `ignore` is documented not to be;
- a walk bounded by what the rules can reach (the roots, and the targets their links and pointers name), which is a
  change to what the file index is.

The second is what the reporter of [bug 0673](./0673-corpus-ignore-says-its-folders-are-never-walked-and-they-are.md) wanted of `ignore`. That record holds what the option's own words
say it does (they said "never walked"), and ends: "If an option that removes paths from the index is wanted, that is a
proposal, not this bug." This one holds what the walk costs.

**Designed in [spike 1109](../spikes/1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md) (2026-12-28), not yet decided.** It measured the three directions and one more, and recommends,
in order: an option of `corpus()` by which the author names folders the walk does not enter (a proposal first, for it
is public; about three tasks); the walk's own cost for each path, which is nine tenths of the time once the disk has
read the names (a profile, then a fix that moves no answer); and git's listing as the index, which is the better
default and a break, as a proposal with a decision record. More built-in names is the one it advises against: the
adopter's folder had an ordinary name. It also found that a link into `node_modules` is reported as any broken link
is, with no word that the folder is never entered, so the third line below asks for words that do not exist yet.

**The walk's own work for each path, cut 2026-12-28** (this record stays open for the walk's bound). Timers in the
load and a count in the kernel's walk, on a tree of the adopter's shape with 1,000,000 files in the folder git
ignores, named where the time went, in processor time for a million paths:

| part of a load                                       | before  | what it was                                                                                                                   |
| ---------------------------------------------------- | ------- | ----------------------------------------------------------------------------------------------------------------------------- |
| listing the folders (the disk, and the sort)         | 0.6 s   | the walk's real work, unchanged                                                                                               |
| making each file's path relative to the root         | 2.9 s   | the working folder, the root and the file resolved again for every file (`native/crates/eess-kernel-native/src/file_walk.rs`) |
| each root tried against every path                   | 0.8 s   | to tell a dead root from a live one (`native/crates/eess-md-native/src/corpus_load.rs`, `select`)                             |
| the corpus's key                                     | 0.3 s   | a copy of the whole list, then its text, then the hash of that                                                                |
| the answer to the host, and the host's own set of it | about 2 | the list as JSON, read by the host, and in Node made a `Set` for `fileIndex`                                                  |
| the rules (links, pointers)                          | about 1 | a second set of every path for the resolver, an index by last name for pointers                                               |

The first three are mended, with no answer moved: a folder's place from the root is resolved once for the folder and
each file's path is that and its name (a folder that is not under the root is still asked as before, so every path is
the one it was); a root is first asked whether it loads a document, of the paths that end in `.md`, and tried against
every path only when it loads none; the key is hashed as it is written, the same bytes. Measured on that tree, in
processor time, since the machine was busy and the clock said more: Node 6.8 to 7.0 s before and 2.3 to 2.8 s after (both the
pull-request build); Python 6.0 to 6.8 s with the released 1.0.6 and 2.9 s after. The kernel's walk is eess-py's and
eess-crossvalidate's too. The memory did not move (445 MB in Node and 276 MB in Python for the million):
[bug 1110](./1110-a-corpus-holds-the-list-of-its-files-four-times-over.md) says what holds it. A cold disk is as slow as it was: only not entering the folder spares that.

**For an adopter today**, with the released package: a text corpus of what git sees, in the rule file. Run as written
on the tree above with eess-md 1.0.6: 0 findings in 1.1 s on a busy machine and 35 MB, where `corpus()` took 10 s and
more.

```python
import pathlib
import subprocess

from eess_md import corpus_from_text, links, pointers

here = pathlib.Path(__file__).parent
seen = subprocess.run(
    ["git", "-C", str(here), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
    capture_output=True, check=True,
).stdout.decode().split("\0")
texts = {
    p: (here / p).read_text(errors="replace")
    for p in seen
    if p and (here / p).is_file() and not (here / p).is_symlink()
}
c = corpus_from_text(texts, roots=["docs/**", "*.md"])
RULES = [
    links(c).that().are_internal().should().resolve().rule(id="links", because="a link leads somewhere"),
    pointers(c).should().resolve().rule(id="pointers", because="a pointer names a line"),
]
```

A link to a file git ignores is then broken, and a finding's location is printed under the text corpus's own root
([spike 1109](../spikes/1109-what-bounds-eess-mds-walk-without-making-a-green-a-lie.md)).

## Verification

- [ ] The direction is chosen and written here.
- [x] The walk's own work for each path is measured and cut with no answer moved: `a_walk_resolves_its_root_for_each_folder_and_not_for_each_file` (red first: 320 paths resolved for 160 files), `a_root_that_loads_a_document_is_not_tried_against_every_path` (red first: 506 tries of a glob for 2 documents among 504 paths), `a_corpus_key_is_the_hash_of_the_same_text_as_before`.
- [ ] Red test written first: the table's third row costs what its first does, within the noise of two runs.
- [ ] A link into a folder that is left out says that the corpus does not enter that folder, by its name. (Rewritten 2026-12-28: the box said "as a link into `node_modules` does", and measured, such a link is reported in the words of any broken link, so those words are to be written, for the seven names too.)

Deferred: none
