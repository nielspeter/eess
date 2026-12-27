# Bug 0934: an eess-py import rule's cost grows with the imports times the test folders

## Status

- **State:** Fixed — 2026-12-23, on `eess-py-large`, a time-boxed spike that measured first and built the part that is small.
- **Severity:** Medium: a cost, never a verdict. One import rule over dify takes 325 s of CPU and 6 min 13 s, so a file of a few
  such rules does not end within any time a gate is given.
- **Origin:** self-found. The review of eess-py over real projects, where five rules over dify had not ended after 538 s of CPU, at
  2.7 GB.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

`modules(p).that().reside_in(…).should().not_import(modules_named("django"))` over dify (6,564 files, 70.9 MB of Python), a
release build of f1c5f919, linux-x64, 12 cores shared with other work: it ends, after **325.2 s of CPU** (6 min 13 s), at a
peak of 2,561,812 KB, with 24,981 findings. saleor (4,393 files, 28.6 MB) takes 13 s and freqtrade (489 files) 1.5 s.

Left out, dify's two folders with the most tests do not change it: with them out it did not end in a minute either, for the
other test folders stay. The number of roots is what the time follows: dify has 373, saleor 2, freqtrade 5.

## Reproduction

A project of `modules` modules, each of which imports the ten before it, and `folders` test folders without an `__init__.py`. pytest
puts each such folder on the path, so each is a root ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
clause 2). No test imports anything, and no test file shares its name with another.

```python
import pathlib, sys

project, modules, folders = pathlib.Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])

def write(path, text):
    path = project / path
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)

write("app/__init__.py", "")
for i in range(modules):
    before = [f"from app.m{j} import name{j}\n" for j in range(max(0, i - 10), i)]
    write(f"app/m{i}.py", "".join(before) + f"def name{i}(): pass\n")
for i in range(folders):
    write(f"tests/t{i}/test_{i}.py", "def test(): pass\n")
```

`modules(p).that().reside_in("app/**").should().not_import(modules_named("django"))`, CPU:

| modules | 50 folders | 100    | 200    | 400     |
| ------- | ---------- | ------ | ------ | ------- |
| 250     | 0.34 s     |        |        |         |
| 500     | 0.72 s     | 1.22 s | 2.21 s | 4.11 s  |
| 1,000   | 1.52 s     | 2.52 s | 4.53 s | 8.34 s  |
| 2,000   |            |        |        | 16.65 s |

The product of the two: n² where a project grows in both, though no test here is judged and none is reached.

## Root cause

Two questions were answered by going through every root, each time they were asked:

- **Which root a file is of** (`Resolver::root_of`, and beside it `names_at` and `holder`, for the names a file has and whose it is)
  compared the file's path with every root's. It is asked of a file for each of its imports, for each name taken of it and
  under each order of the roots: over dify **1,386,743 times of 6,273 files, 517 million comparisons**, 59 to 70% of a profile.
- **Where a top-level name is** looked in every root's folder (`question`, `by_files`): **12.9 million folders** for 509,539 pairs
  of a name and a folder, 30% of a profile taken with the first cured. Nearly every root is a test folder that holds nothing of
  the name.

## Fix

Both are looked up now, in what is made once for a resolver from its roots and the disk's read:

- the roots and the path's entries are held by their folder, as given and with links followed, and the entry over a file is
  the first of the folders over that file which is one. eess-ts finds a file's `tsconfig.json` and `package.json` the same way;
- the roots that hold a folder of a name, or a file of the name and a loader's suffix, are held by that name, on the first question.
  A search goes through these, in the order asked, and through the roots that are no folder, where Python would look inside an
  archive and the engine declines.

**Why no answer can change.** Neither holds an answer, and both are made of the roots and the read alone, so no rule, and no order
of rules, is in them. They go with the resolver.

- The entries over a file are the same, in another order. What a file is named goes into a set, or is taken where it is the only
  one, so no order shows. Whose a file is was and is the longest entry's, and of two at one folder the first given.
- Which root a file is of was the last of two at one folder and is the first now. A rule cannot show it: a run's roots are each
  once, by their path (`each_once`, `judge.rs`), and the resolver made to ask where a name is with a folder more (`find_with`) may
  have two, which hold the same modules.
- The second leaves out only roots where a search finds nothing: what is held is what `search` reads of a root, its folders
  and its files less each suffix of a loader's, whatever the suffix begins with.

**Two answers do change, of the `resolve` operation**, which the recorders ask and eess-py does not:

- it gave the resolver its roots as the request spells them, and a file under `x/../src` alone was a module of none. The resolver takes
  each root in one spelling now, `..` and a last `/` applied, as a rule's always were;
- where its request gives one folder twice, a file's own relative import is said to be found in the first of the two, by its index,
  where the last was said. Python looks in the first.

## After

The same rules and the same answers, by their hash; CPU:

| project                         | before  | after  |
| ------------------------------- | ------- | ------ |
| dify, 373 roots                 | 325.2 s | 58.6 s |
| 250 modules, 50 test folders    | 0.34 s  | 0.12 s |
| 500 modules, 100 test folders   | 1.26 s  | 0.28 s |
| 1,000 modules, 200 test folders | 4.49 s  | 0.57 s |
| 2,000 modules, 400 test folders | 16.57 s | 1.31 s |
| saleor, 2 roots                 | 13.3 s  | 13.8 s |
| freqtrade, 5 roots              | 1.45 s  | 1.42 s |

So the time follows the imports now: twice the project, twice the time. dify's "before" is the release build's; every other figure is
the quick profile's, which took the same as the release build on the synthetic projects before (16.6 and 16.7 s).

**saleor and freqtrade gain nothing**, for theirs is another cost: saleor's files are asked for their root 527,577 times too, of two
roots. Of its 13 s, 37% reads the project and 15% parses a text again for one name
([bug 0896](../0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)).

## What is left of dify's time and memory

- **Time.** Of the rule's 58.6 s, about 14 read the project. A text parsed again for each name asked of it is 15%
  ([bug 0896](../0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)), and a resolver made anew for each name that
  nothing holds, to say which root would, is 6%. Which root a file is of is under 1.5%.
  On the same handle the rule again, a rule of type hints and one of calls take 29.5 s for the three
  ([bug 0897](../0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md)).
- **Answers kept by the order of the roots**, about a sixth of that time and 200 MB:
  [bug 0942](../0942-eess-py-works-out-again-what-an-import-reaches-for-each-order-of-the-roots.md).
- **Memory is the facts, in proportion to the source and not to the roots**: 2.2 of the 2.6 GB, 31 bytes for each byte of source, 22 on
  saleor and 26 on freqtrade: [bug 0943](../0943-the-facts-eess-py-holds-take-some-thirty-times-the-source.md).

## Verification

- [x] `a_root_that_holds_nothing_of_what_a_rule_asks_for_costs_it_nothing` (`judge.rs`) judges one project with 1 and with
      60 empty test folders as roots, and counts the folders asked: the same number. A count, never a time.
- [x] `a_name_is_looked_for_in_each_root_that_could_answer_and_in_no_other` (`resolve/orders.rs`): a module, a package, a namespace
      package, a suffix that begins with no dot, a root that is a file and a file that no loader reads, under seven orders; and
      that what says so is weighed with what a read keeps.
- [x] `a_root_is_its_folder_however_it_is_spelled` and `a_root_that_is_an_archive_is_declined_however_it_is_spelled`
      (`tests/resolve_limits.rs`), red before.
- [x] `the_root_a_file_is_of_is_the_longest_root_and_no_entry_of_the_path` (`resolve/orders.rs`), written for a row that nothing
      saw: a path entry between a file and its root.
- [x] The rows `many roots:` of `tests/sabotage.py`, ten of ten red: each scan back, the shortest root, a path entry for a root, a
      root that is a file left out, a root as it is spelled, no weight, and a name looked for by a file's whole name, by what
      stands before its first dot, or by no folder. The rows that quoted the code before quote the new, and are red.
- [x] The same answer, by its hash, before and after, on dify, saleor, freqtrade and each synthetic project.
- [x] A review's maker of projects whose roots lie in, on and beside each other, 200 projects, against the engine of 3be9f099: 2,400 rules, 0
      differ, and 0 asked again on a kept handle. Of 800 `resolve` requests, 797 answer as the old engine does when it is given the roots by
      their folders; the other 3 differ by the index of a folder given twice.
- [x] The crate's recorded cases, laws and runs green, none of them changed; and `random_rules.py` over 80 projects and a new
      seed (93420261), 0 differ.

Deferred: [bug 0942](../0942-eess-py-works-out-again-what-an-import-reaches-for-each-order-of-the-roots.md) and
[bug 0943](../0943-the-facts-eess-py-holds-take-some-thirty-times-the-source.md), both measured here.
