# Spike 0345: what it costs eess-ts to load a monorepo

Measured 2026-09-28 against an adopter's monorepo — twelve packages, one
`tests/architecture/projects.ts` that constructs **twelve `project()` instances as
module-level `export const`**, all alive at once in a single vitest fork
(`singleFork`, for module-cache reuse). Their CI gives that step
`--max-old-space-size=8192` with the comment "the 16GB runner has room"; four
runners now share one 16 GB box, so the ceilings can exceed the machine. No job
has actually OOM'd — this is a latent capacity question, not a live failure.

**The question this spike answers:** is eess-ts wise about what it loads, or is
the memory the adopter is budgeting for something we could avoid?

## Method

`ts-morph` 27, Node 24, **one process per configuration** so nothing accumulates
across measurements, peak `process.memoryUsage().rss` after constructing every
project and calling `getSourceFiles()`.

**Units: every figure here is MiB** — `rss` returns bytes and the probe divides by
`1048576`. The adopter's own number comes from `/usr/bin/time`, which reports KiB,
so it is MiB too. Stated because an earlier version labelled the local tables "MB"
and the adopter's "MiB", then derived a percentage across the two. The percentage
was right, because both were MiB — but the record could not have told you that.

A first attempt ran all configurations in **one** process and is discarded: the
heap figures accumulated, and `skipLoadingLibFiles` read _higher_ than the
defaults, which is impossible. Recorded because the number looked plausible and
would have shipped as a finding.

The corpus is deliberately **not** this repository. eess's own tree is 199 files
with almost no runtime dependencies; it cannot exhibit the shape under test.

## Headline numbers

**Population: the twelve package tsconfigs** — a **subset** of what `projects.ts`
actually loads. See the fifteen-project table below; the two are different
measurements and this record says which is which wherever it compares them.

| configuration                       | source-file instances | peak RSS           |
| ----------------------------------- | --------------------- | ------------------ |
| one project                         | 1,076                 | 728 MiB            |
| **all twelve, as the adopter runs** | **2,682**             | **2,320 MiB**      |
| `skipLoadingLibFiles`               | 2,682                 | 2,175 MiB (−6%)    |
| `skipFileDependencyResolution`      | 1,838                 | **661 MiB (−72%)** |
| both                                | 1,838                 | 659 MiB            |

**Dependency resolution is nearly the whole cost.** Lib files are noise beside it.

## What we do today

`project()` is `new Project({ tsConfigFilePath: resolved })` and nothing else
(`packages/ts/src/core/project.ts`). Every ts-morph default applies, including
`skipFileDependencyResolution: false`, which walks the import graph and adds
every file it reaches. We pass no options and share nothing between calls.

## The duplication is real and smaller than it looks

The first reading of the table was that twelve Programs must be holding the same
files over and over. Measured, they are not:

|                                           |                      |
| ----------------------------------------- | -------------------- |
| file instances across the twelve projects | 2,682                |
| **distinct files**                        | **2,043**            |
| ratio                                     | **1.31×**            |
| files reached by more than one project    | 198 (one of them 9×) |
| redundant instances                       | 639                  |

So a shared document registry across `project()` calls would remove at most ~24%
of the instances, not most of them. Worth knowing before anyone builds one: the
intuitive fix is the smaller lever.

**None of the extra files are `node_modules`.** Every configuration reports
`own == total`. The 844 files that dependency resolution adds are the adopter's
own sources, reached across package boundaries.

## They already use `workspace()` — and hold both representations at once

**This section replaces one that asked "should they use `workspace()`?" and
answered "no". That answer rested on a false premise: the adopter's
`projects.ts` declares `workspace([...fifteen configs])` fifty lines below the
`project()` exports, with the comment "Makes cross-workspace imports visible to
noUnusedExports() and beImported()". The reading stopped at the first block.**
Recorded rather than deleted, because the wrong answer was confidently argued
from two real facts and still did not survive reading the rest of one file.

What is true is sharper than the question. They hold **both** shapes
simultaneously — fifteen per-package Programs _and_ one merged Program — because
each answers a need the other cannot:

| need                                                                  | shape that serves it              |
| --------------------------------------------------------------------- | --------------------------------- |
| per-package rules that cannot drift (`modules(cell)`, `modules(sdk)`) | fifteen named `project()` handles |
| cross-workspace `noUnusedExports()` / `beImported()`                  | one `workspace()` Program         |

Measured, peak RSS, isolated processes, using the real calls. **Population: all
fifteen `project()` calls plus the workspace** — the file's real contents, where the
table above covers twelve packages only. It was measured before this record had read
past `projects.ts`'s first block.

| what `projects.ts` loads                | peak RSS      |
| --------------------------------------- | ------------- |
| the fifteen `project()` instances alone | 2,943 MiB     |
| `fullWorkspace` alone                   | 1,040 MiB     |
| **both, as the file does today**        | **3,729 MiB** |

**3.7 GB before a single rule executes** — which revises this spike's own earlier
framing. Loading is roughly two-thirds of their ~6 GB step, not one-third.

**One Program for fifteen configs costs ~65% less than fifteen Programs**
(1,040 vs 2,943 MiB). That is far more than the ~24% predicted from the 1.31×
instance duplication, and the prediction used the wrong proxy: per-Program
_fixed_ overhead dominates — fifteen lib sets, fifteen compiler hosts, fifteen
sets of type structures. Duplicate file instances were never the main cost.

### Why they cannot simply collapse onto the workspace

Two reasons, both measured in their tree:

1. **Their rules address projects by name**, so scoping is structural. Under one
   merged Program each rule needs a path glob instead, and a glob that drifts is
   a rule that silently widens. Named handles cannot drift.
2. **Compiler options genuinely differ.** `packages/ui` declares
   `lib: ["ES2024","DOM","DOM.Iterable"]`; `apps/api` declares `jsx` and no
   explicit lib. `workspace()` builds its Program from the **alphabetically
   first** tsconfig and `apps/` sorts before `packages/`, so UI code would be
   checked without DOM. eess patched its own `getCompilerOptions()` to answer per
   package (ts-archunit bug 0058), but the Program still uses one config's options — so any
   rule needing type resolution in `packages/ui` is not safe to move.

### The product gap, stated precisely

eess offers per-package Programs **or** one merged Program. An adopter needing
both holds both, and the same file is parsed into two Programs that share
nothing. Neither `project()` nor `workspace()` is wrong; what is missing is that
they cannot share a file cache.

The bound on that fix is worth stating before anyone builds it: file text and AST
could be shared between Programs; **per-Program type structures cannot**, and on
these numbers the type structures look like the larger half. A shared cache is
therefore a partial win of unknown size, not a halving.

## An adopter is waiting on this decision

Recorded because it changes the decision's weight, not its content. The adopter
read this spike and replied that `skipFileDependencyResolution`, "if it lands, is
the real memory fix for us" — so a candidate here is on someone's critical path.

**They were told not to plan around it**, and the reason is the gap this spike
already declares: 72% is a _parse-time_ saving.

> **A previous version of this paragraph continued "and roughly two-thirds of their
> footprint is rules executing plus vitest, which no flag here touches." That was a
> guess and it was wrong in the wrong direction** — the adopter's measurement, below,
> puts loading at 60.6% of peak. It is marked here rather than deleted because the
> guess is what the section is about: the spike's value was in refusing to claim the
> number, and this sentence claimed it anyway.

The advice it supported is unaffected, and rests on the other half: their diagnosis
points at a kernel OOM under four concurrent runners on one 16 GB box — a scheduling
ceiling no eess-side change can lift. 60% of 6 GiB is still 6 GiB when four run at
once.

The measurement that would close this spike's largest gap is theirs to take and
was asked for: peak RSS of the arch step **as it actually runs**
(`/usr/bin/time -v`), not of project construction. Near 2.3 GB means loading is
the problem; near 6 GB means execution is, and the candidates below are headroom
rather than a fix.

## The largest gap is closed: loading is the majority

This spike's headline caveat was that 2.3 GB (later 3.7 GB, once the fifteen
projects and the workspace were both counted) is _parse time_, and that it could
not see how much sat above it. The adopter took that measurement.

|                                                          |                                 |
| -------------------------------------------------------- | ------------------------------- |
| peak RSS of the arch step as it really runs              | **6,157 MiB** (6.01 GiB), 422 s |
| what loading accounts for, measured here                 | **3,729 MiB**                   |
| **loading's share of peak**                              | **60.6%**                       |
| above loading — rules executing, vitest, everything else | 2,428 MiB                       |

**It is the loading half**, and this spike guessed the other way: it recorded
"roughly two-thirds of the footprint is the rules executing plus vitest". That
guess was wrong and is kept rather than edited out — the spike's value was in
refusing to _claim_ the number, and the refusal is what got it measured.

It does not change the advice that went with it. The reported symptom is a worker
dying with no V8 heap message under four runners sharing a 16 GB box, which is a
scheduling ceiling: 60% of 6 GiB is still 6 GiB when four run at once.

## The second gap is closed too: the rules are not the cost

The spike asked whether the ~2.4 GiB sitting above loading could be attributed —
`noUnusedExports()` over a merged workspace Program being the obvious suspect. The
adopter took that measurement as well. Same tree, same planted violations, guarded,
macOS, `/usr/bin/time -l`, eess-ts 0.8.0:

| configuration                                                            | peak RSS     | wall  |
| ------------------------------------------------------------------------ | ------------ | ----- |
| baseline, run 1                                                          | 4.98 GiB     | 445 s |
| baseline, run 2                                                          | 6.29 GiB     | 506 s |
| Unused-exports block deleted, **`fullWorkspace` still built**            | 5.22 GiB     | 360 s |
| Unused-exports block deleted **and** `fullWorkspace` never built         | 4.66 GiB     | 397 s |
| **lazy `projects.ts` stand-ins + `resetProjectCache()`, all rules kept** | **3.49 GiB** | 483 s |

**The answer is a negative result: at this noise floor the `noUnusedExports` rules
have no resolvable cost.** The one-variable run lands at 5.22, inside a baseline
band of 4.98–6.29 whose own spread is **1.31 GiB on n=2**. Nothing smaller than that
can be resolved here, and the effect is not bigger than that.

**The first attempt confounded two variables** — it deleted the rules _and_ stopped
building `fullWorkspace` — and produced a "0.3 to 1.6 GiB saving" by differencing
one run against two baselines that disagree by more than the effect. That range is
withdrawn. It is recorded because it is the same shape of error this spike has now
made twice in its own voice: a number that looks like a measurement and is an
artefact of the variance.

**Corroboration, not measurement, for the workspace Program.** The two removal runs
differ by 0.56 GiB in the direction of `fullWorkspace` costing something (4.66
without it, 5.22 with it). Two single runs inside a 1.31 GiB band establish nothing
— but the direction agrees with this spike's own independently measured 1,040 MiB
for that Program at load time. Stated as corroboration so a later reader does not
promote it.

**What did clear the noise floor is the adopter's own fix**, and it is not one of
the three candidates below: lazy stand-ins in `projects.ts` plus `resetProjectCache()`
where the rule loops switch project, at **3.49 GiB** — 1.49 GiB below the lower
baseline, with the finding set identical, compared per violation. Their diagnosis of
why is the durable part: "the module-scope `project()` calls in `projects.ts` ran on
ANY import and filled eess's process-wide cache in the first file." Filed as
[0356](../bugs/fixed/0356-project-memoizes-for-process-lifetime-so-a-module-scope-export-builds-every-project.md).

**The caveat that travels with all of it:** these are macOS RSS figures, which
exclude compressed pages, and the OOM that started this is on a Linux CI runner.
They rank the levers; they do not predict the number there.

### What this changes about the three candidates

- **Expose `skipFileDependencyResolution`** — unchanged. Still the biggest number
  and still mostly unavailable to an adopter whose rules are imports and
  dependencies.
- **`project()` as a view onto `workspace()`** — **strengthened.** If roughly a GiB
  of the peak is a second Program holding the same files, that is the thing to
  remove.
- **A rule-scoping option for `noUnusedExports`** — **weakened to the point of being
  dropped.** There is now a measurement, and it says the rules are not where the
  memory is.

## The third gap: which rules need resolution — measured, and the answer is not a list of rules

The spike says its ruling needs "the missing measurement: which rules actually need
resolution". Taken 2026-09-28. The answer is that **the question is the wrong shape**,
and finding that out is the result.

### Statically: 51 of 139 exports reach a resolution primitive

Transitive import reachability over `packages/ts/src`, from every exported
condition and predicate to any call of `getModuleSpecifierSourceFile`,
`findReferencesAsNodes`, `getTypeAtLocation` or `getSymbol`:

|                              | modules | exports |
| ---------------------------- | ------- | ------- |
| reach a resolution primitive | 10      | **51**  |
| do not                       | 17      | **88**  |

The ten: `conditions/dependency` (11), `predicates/class` (8), `conditions/slice` (7),
`predicates/module` (7), `conditions/class` (6), `predicates/type` (5),
`conditions/reverse-dependency` (3), `conditions/catch-analysis` (2),
`conditions/pattern` (1), `conditions/type-level` (1) — reached via
`core/import-candidates`, `core/module-edges`, `helpers/heritage`, or a direct
checker call.

**37% of the surface breaks outright.** That alone answers "expose the flag": no.

### The other 63% do not break, and that is the more dangerous half

`skipFileDependencyResolution` does not only disable a lookup. **It changes which
files are in the Program**, so a purely syntactic rule keeps working and silently
reads a smaller corpus. Measured on this repository's own `packages/ts`:

| configuration                        | source files |
| ------------------------------------ | ------------ |
| default                              | **781**      |
| `skipFileDependencyResolution: true` | **725**      |

56 files, 7.2%. Three rules — one from each class — run over both, selector
`'**/src/**'`:

| rule                               | resolution on           | off                     |
| ---------------------------------- | ----------------------- | ----------------------- |
| `moduleNotContain(call('eval'))`   | 356 examined, 5 found   | 356 examined, 5 found   |
| `notImportFrom(node_modules glob)` | 356 examined, 0 found   | 356 examined, 0 found   |
| `haveNoUnusedExports()`            | 356 examined, 350 found | 356 examined, 350 found |

**Every cell identical — and that result is an artefact of this corpus, not a
finding about the flag.** The 56 files are 55 `packages/core/dist/*.d.ts` plus one
`scripts/lib/*.d.mts`: this repo's cross-package imports resolve to a sibling's
**built declarations**, which no rule selector names. The adopter's 844 added files
were, in this spike's own words, "the adopter's own sources, reached across package
boundaries" — because their monorepo resolves cross-package imports to **source**.

So the second row above is vacuous too: no `node_modules` file is in the Program at
all (`own == total`, as the earlier table already reported), so that rule had nothing
to lose either way. Recorded rather than dropped, because a green cell that measures
nothing is the thing this project exists to catch, and this table produced three of
them.

### What that settles

**The answer is not a property of the rules. It is a property of the adopter's
module resolution.**

| cross-package imports resolve to | what resolution adds | effect of the flag on the 63%   |
| -------------------------------- | -------------------- | ------------------------------- |
| built declarations (this repo)   | 56 `.d.ts`, 7%       | no rule subject lost            |
| source (the adopter)             | 844 `.ts`, 31%       | those files stop being subjects |

Which means:

- **Exposing the flag is unsafe**, and not only because of the 37%. For the other
  63% it changes the answer silently, by an amount no rule author can see.
- **Deriving it from the declared rules is also unsafe.** The rules do not carry the
  information; the resolution topology does.
- **It is decidable, just not from the rules.** Build the project both ways once,
  diff the file sets, and ask whether any declared selector matches a file that only
  resolution adds. This spike did exactly that in twenty lines. That makes it a
  **diagnostic** — explicitly invoked, per [ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 1's migration corollary, not
  a warning nobody reads — that can give each adopter their own answer instead of
  eess guessing on their behalf.

**This repository cannot answer the question for anyone else**, which is the same
caveat the spike opened with ("the corpus is deliberately not this repository") and
which this measurement has now demonstrated rather than asserted.

## What this spike still does not answer

- ~~**Whether `skipFileDependencyResolution` is safe.**~~ **Measured** — see "the
  third gap" above. 51 of 139 exports break outright, and the other 88 change
  answer silently by an amount that depends on the adopter's module resolution
  rather than on the rule. Not exposable, not derivable from the rules, decidable
  as a diagnostic.
- **Whether peak or steady state matters** for a runner hosting four jobs. The flag
  is a ceiling, not a reservation.
- **What any of this is worth on Linux.** Every adopter figure here is macOS RSS.

## The decision this brings back

Three candidates, none costed beyond the table above:

- ~~**Expose the ts-morph options.**~~ **Ruled out by measurement.** 51 of 139
  exported conditions and predicates reach a resolution primitive and break
  outright; the remaining 88 keep working over a smaller corpus, silently, by an
  amount set by the adopter's resolution topology. The draft called it "a footgun
  with a 72% prize on it" and was right about the footgun.
- ~~**Derive it** by asking the declared rules.~~ **Ruled out by measurement**, and
  for a reason the draft did not anticipate: the rules do not carry the
  information. Whether the files resolution adds are rule subjects is a property of
  how the adopter's cross-package imports resolve — to built declarations or to
  source — and no inspection of a rule can see that. **What replaces it is a
  diagnostic:** build both ways once, diff the file sets, report whether any
  declared selector matches a file only resolution adds. Explicitly invoked, per
  [ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 1's migration corollary.
- **Share a file cache between `project()` and `workspace()`.** Invisible to rule
  authors. The case for it is the section above: an adopter who needs both shapes
  holds both, and they share nothing. Bounded — AST and file text can be shared,
  per-Program type structures cannot — so size it before building it.

**Two of the three are now ruled out by measurement**, and the measurement the
ruling was waiting on has been taken. What remains is a choice between **sharing a
file cache** (bounded, unsized) and **`project()` as a view onto `workspace()`**
(measured at ~65% of per-Program cost, blocked on named-handle scoping and
per-package compiler options), plus the **diagnostic** that replaces the derive
candidate. That is a decision, not a measurement gap.

## Related

- [0174](../bugs/fixed/0174-eess-ts-reports-a-clean-gate-with-no-denominator.md) — the
  other record about what a run can say for itself.
- The adopter's `projects.ts` also carries a hard guard refusing to run from a
  worktree inside a dot-directory. That is
  [0339](../bugs/fixed/0339-globs-match-nothing-when-the-project-sits-under-a-dot-directory.md),
  fixed in eess-ts 0.8.0 — the guard can go once they upgrade.
