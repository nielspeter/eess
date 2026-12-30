# Plan 1248: `expectMissing` names a glob and a layer, in eess-ts and eess-py

## Status

- **State:** Draft — not Ready: the ruling on [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) rule 3, and "To settle before Ready".
- **Priority:** High — it ships in a 1.x, before the guards of [plan 1249](./1249-a-dead-target-is-a-finding.md), so that a project is green on the day it takes 2.0. Without it the guards leave a right rule with no spelling that is green.
- **Effort:** Medium — seven pieces of about an hour, each reviewed in one sitting; two or three pull requests.
- **Created:** 2026-12-30
- **Context:** [spike 1206](../spikes/1206-a-target-that-names-nothing.md) with its amendment, items c, d and e; [ADR-014](../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) for the receipt, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) for the description both are made from.

## Problem

An author who forbids a folder that is not there has no way to say that it is meant. In eess-ts there is no such word at all. In eess-py `.expect_missing()` takes dotted names, and `not_import(files("app/old/**")).expect_missing("app/old/**")` is declined by name.
So a guard against a dead target can not be built: it would turn a right rule red and leave it so.

## What it is

```ts
modules(p).should().notImportFrom('src/legacy/**').expectMissing('src/legacy/**')
modules(p).should().notImportFrom('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' })
slices(p).assignedFrom(layers).should().respectLayerOrder('ui', 'data').expectMissing('data')
```

```python
modules(p).not_import(files("app/v1/**")).expect_missing("app/v1/**", not_="app/v2")
```

- **The signature, settled now, for it cannot change in a 1.x:** one or more texts, or one text and `not`. `not` is one name or a list of them, written as the finding shows them. In Python it is `not_=`, since `not` is a word of the language and the family writes `and_`.
- **It names** the exact text of a glob in `notImportFrom()` or `onlyHaveTypeImportsFrom()` and what is built on them, or a key of `assignedFrom()`. In eess-py, the glob of a `files(…)` target as well as the names it takes today.
- **Its findings, which nothing lowers:** _stale_ (the rule names no such target), _expired_ (a file that the project reads meets it, or the layer has a file), and _a near name_ (something that the project reads is one letter off, and `not` does not name it). The third offers the near name to write first, and then
  the declaration with `not`.
- **An answer is never stale.** `not: 'src/v2'` is taken where `src/v2` is not there, so nobody can be trapped by it.
- **It judges nothing new of a ban that is not declared.** That is [plan 1249](./1249-a-dead-target-is-a-finding.md).

**All three findings are asked of what the project reads and imports, never of the disk.** So a declaration needs no walk, and its answer is the same in every checkout that reads the same files.

## Pieces

1. **The kernel: what is near.** The count of letters between two names (`distance`, eess-py's own today) and the search for the nearest folder of a glob move into the kernel, with the words of the three findings. Rust alone, with its tests. The spike's 991 slips of one letter are the measure: the right folder first in each.
2. **eess-ts's engine:** the step in the plan of a modules rule and of a slices rule, and the three findings. Red first through a plan.
3. **eess-ts's host:** the method with its overloads, `native/api/eess-ts.json` (from which a Python builder of eess-ts would be made; there is none today), recorded cases, and the reference page.
4. **eess-py:** a glob of `files(…)`, and `not_`. Its three findings are the kernel's.
5. **What a run says.** Each command's run lists what is declared, and the receipt carries it beside `declaredEmpty`. On the terminal and in `github` it is one line. In `--format json` eess-ts has no place for it today: `notes`, and `declaredMissing` on the rule's entry in `rules`, as eess-py's document has them;
   and eess-py's entry gains it for a declared target, where it is a sentence in `notes` alone now.
6. **`explain` and `doctor`.** `explain` shows each rule's declarations. `doctor` names each dead target, its near name and the two ways out, and says by which ground a living one is alive (project, import, disk, package), so that "alive by a leftover folder" can be seen. This piece builds the ground that [plan 1249](./1249-a-dead-target-is-a-finding.md)
   asks, and two faults of today's walk do not go into it: it answers "not determined" where a glob's **text** holds the name of a folder that the walk leaves out (`src/routse/**` beside a folder `out`), and it does so for a glob that names such a folder.
7. **The guide**, in both languages, with the limits that the ADR names and what to do about each. The changesets, `minor`.

## Test inventory

- each finding at `violations()`, `check()` and the command, in eess-ts and eess-py, and that `.warn()`, `.excluding()`, a baseline and `--changed` lower none of them;
- the near name: answered, answered with a name that is not there, answered with the wrong name (red), a second near name that comes later (red);
- a declaration never turns the ban off: an import of a declared target is found;
- the run's line in each format, and the receipt;
- a sabotage row for each finding, and for each ground of `doctor`;
- an older eess-ts on this engine, and this eess-ts on an engine that does not know the step: refused by name.

## To settle before Ready

- **The ruling.**
- **`doctor` exits 1 on a dead target from piece 6 on.** `docs/cli.md` says that it is no gate, so it is no break; the changeset says it all the same.
- **`crossLayer()`** is red today where a layer holds no file, and has no word for a layer that is meant to be missing. The ADR's text says "a layer", so the declaration would answer there too. But a pair of layers with one missing compares nothing, which is what `.expectEmpty()` is for. One of the two, before the signature ships.
- **What the walk costs `doctor`** on the largest project at hand: 41 to 47 ms for this repository.

## Out of scope

- **A near name of a dotted name in eess-py is said and is no error in a 1.x.** `.expect_missing("app.v1")` beside `app.v2` is right and green today, and turning it red is a break. It comes with [plan 1249](./1249-a-dead-target-is-a-finding.md).
- The presets' option: no rule of a preset can be red for a dead target before [plan 1249](./1249-a-dead-target-is-a-finding.md).
- What is left out and what is allowed ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) rule 1).
