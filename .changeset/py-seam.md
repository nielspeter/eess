---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': none
---

The native library carries eess-py, the Python dialect's engine (plan 0686, tasks 22 and 23): two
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
