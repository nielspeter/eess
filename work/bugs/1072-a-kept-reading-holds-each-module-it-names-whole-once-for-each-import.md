# Bug 1072: a kept reading holds each module it names whole, once for each import that names it

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low: memory, never a verdict. 78 MB of a peak of 1,094 MB on Django, 235 MB of 5,846 MB on the largest
  project of the corpus, for as long as the project's read is held.
- **Origin:** self-found, measuring the fix of
  [bug 0897](./fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md), which is what keeps them.
- **Reported:** 2026-12-28

## Symptom

Since [bug 0897](./fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md) a run keeps what each
import names for every rule judged of it. The process's peak over the eight rules of
[spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md)'s first order, before that fix and with
it, measured 2026-12-28 on CPython 3.12.15:

| project                   | readings kept | peak before | with them | for each reading |
| ------------------------- | ------------- | ----------- | --------- | ---------------- |
| Django                    | 29,899        | 1,016 MB    | 1,094 MB  | 2.6 KB           |
| pydantic                  | 8,172         | 278 MB      | 296 MB    | 2.2 KB           |
| the largest of the corpus | 124,178       | 5,611 MB    | 5,846 MB  | 1.9 KB           |

Django's 29,899 imports name far fewer modules than that: its 2,921 files, and what they import of the standard library
and of what is installed.

## Root cause

A reading (`Named`, `modules.rs`) holds each thing it names by value: `Thing::Module(Module)`, with the module's name, every
name its files have (`names`, a set of texts), its places and its rivals; and the packages Python runs on the way (`runs`),
each a `Module` again. `Modules::imported` makes a new `Module` for each import that names it, so a module that a thousand
imports name is held a thousand times. The places are shared already (`Arc<Place>`); the module around them is not.

How much of the 1.9 to 2.6 KB is the modules, and how much the reading's own texts (why a thing is not known), was not
measured.

## Fix

Not built. The design: a run makes each module once, by its name, what it was found as and the order of the roots, keeps
it in its `Memo`, and a reading holds it by reference (`Arc<Module>`).

What it changes for every reader of a reading: `Thing::Module` holds a shared module, so whoever takes one apart by value
or builds one by hand does so through the reference: the import conditions and their words (`imports.rs`), the graph of
cycles and what a package's own imports take (`cycles.rs`, `cycles/reads.rs`), the names walk where it reads a module an
import names, and `Named::same` and `Thing::key`, which tell two readings apart by their modules' names and files. A
module made once must not carry anything of the import that asked for it first: `Modules::imported` is given the import
(`Written`), and what it reads of it has to be shown to be the order alone, or to go into the key.

## Verification

- [ ] The peaks above measured again: what the readings kept weigh, for each reading.
- [ ] The recorded sets, the sabotage matrix's `--check` and the random step answer as before.
- [ ] `Memo::weight` counts a module once.
