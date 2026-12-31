# Bug 1124: a stale exclusion never fails a rule, even one that declares all excluded

## Status

- **State:** Fixed, 2026-12-29, on `a-stale-exclusion-is-an-error`: an entry of `.excluding()` that matches no finding of its rule is
  an error of that rule, in every dialect and both hosts, by [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 6. The owner, asked whether leftover waiver comments and
  leftover `.excluding()` entries should both be errors in a version 2.0, answered "why dont we just fix it?", which the
  coordinator took as yes to both; on 2026-12-31 the owner said yes to the text of pull request 534, which names both. Before that a Draft that waited for the answer. Reproduced on `@nielspeter/eess-ts` 1.0.7 (from npm, Node 24) and on eess-py 1.0.0 (`eess` 1.0.6, from PyPI, Python 3.13), on invented projects; the cause read at the release's sources.
- **Severity:** Medium. An honesty gap, and the road to a false green: an exclusion that excuses nothing is told on stderr and the run exits 0, so a list of excused files "that only shrinks" is held by nobody. The entry then excuses the next finding of that name in silence. The owner's words of 2026-12-28, of the same weakness in a waiver comment: "a 'warning' can and will be ignored by a ai agent".
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project, and the Python trial of the same day, which measured the same in eess-py
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-29
- **Scope:** the kernel's filter, so every dialect and both hosts.

## Symptom

A rule with an exclusion that matches no finding. In eess-ts, with and without `.expectAllExcluded()`:

```
[eess] Unused exclusion 'Gone.tsx' in rule 'stale/plain'. It matched zero violations — it may be stale after a rename.
[eess] Unused exclusion 'Gone.tsx' in rule 'stale/all-excluded'. It matched zero violations — it may be stale after a rename.

✓ eess-ts — 2 rules across 1 file · 0 failing
```

Exit 0. In eess-py, a rule that excludes one module that does break it and one that is not there, with
`.expect_all_excluded()`:

```
[eess] Unused exclusion 'depot.gone' in rule 'shop/no-database'. It matched zero violations — it may be stale after a rename. Remove it, or correct it.
✓ eess — 1 rule across 1 file · 0 failing
```

Exit 0. Under `rule.violations()` in Python the same is an `ArchWarning`.

`.expectAllExcluded()` reads as the declaration that the list is exact. It is not: it says only that the exclusions may
take every finding. Nothing an author can write makes a spent entry fail.

## Reproduction

In a new, empty folder, both hosts:

```bash
mkdir -p 'src/app/(staff)/rota' 'src/app/(shop)/home' src/core/http/generated src/components
printf '{ "name": "web", "private": true, "version": "0.1.0" }\n' > package.json
cat > tsconfig.json <<'EOF'
{
  "compilerOptions": {
    "target": "ES2017", "lib": ["dom", "dom.iterable", "esnext"], "allowJs": true, "skipLibCheck": true, "strict": true,
    "noEmit": true, "esModuleInterop": true, "module": "esnext", "moduleResolution": "bundler", "resolveJsonModule": true,
    "isolatedModules": true, "jsx": "preserve", "incremental": true, "paths": { "@/*": ["./src/*"] }
  },
  "include": ["**/*.ts", "**/*.tsx"],
  "exclude": ["node_modules"]
}
EOF
printf 'export default function StaffLayout({ children }: { children: unknown }) { return children }\n' > 'src/app/(staff)/layout.tsx'
printf 'export default function Rota() { return null }\n' > 'src/app/(staff)/rota/page.tsx'
printf 'export default function ShopLayout({ children }: { children: unknown }) { return children }\n' > 'src/app/(shop)/layout.tsx'
printf 'import StaffLayout from "@/app/(staff)/layout"\nexport default function Home() { return StaffLayout({ children: null }) }\n' > 'src/app/(shop)/home/page.tsx'
printf 'export const address = process.env.API_URL\n' > src/core/http/backend.ts
printf 'export type Order = { id: string }\nexport const orderSchema = { parse: (x: unknown) => x as Order }\n' > src/core/http/generated/client.ts
printf '"use client"\nimport { orderSchema, type Order } from "@/core/http/generated/client"\nexport function OrderForm(): Order { return orderSchema.parse({}) }\n' > src/components/OrderForm.tsx
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 typescript@5
cat > stale.rules.mts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
export default [
  modules(p).that().resideInFolder('src/components/**').should().notImportFrom('src/core/http/backend.ts').excluding('Gone.tsx').rule({ id: 'stale/plain', because: 'x' }),
  modules(p).that().resideInFolder('src/components/**').should().onlyHaveTypeImportsFrom('src/core/http/generated/**').excluding('OrderForm.tsx', 'Gone.tsx').expectAllExcluded().rule({ id: 'stale/all-excluded', because: 'x' }),
]
EOF
npx eess-ts check stale.rules.mts; echo "exit $?"
uv venv -q --python 3.13 && uv pip install -q --link-mode=copy --no-cache eess-py==1.0.0
mkdir -p depot/shop && : > depot/__init__.py && : > depot/shop/__init__.py && printf 'import sqlite3\n' > depot/shop/home.py
cat > stale_rules.py <<'EOF'
from eess_py import modules, modules_named, project

p = project(".")
RULES = [
    modules(p).that().reside_in("depot/shop/**").should().not_import(modules_named("sqlite3"))
    .excluding("depot.shop.home", "depot.gone").expect_all_excluded().rule(id="shop/no-database", because="x"),
]
EOF
.venv/bin/eess check stale_rules.py --format terminal; echo "exit $?"
```

## Root cause

The kernel's filter writes the unused exclusion to stderr and goes on
(`native/crates/eess-kernel-native/src/filters.rs:627`); `expect_all_excluded` is read in one place, to let a rule pass
whose every finding was excluded (`native/crates/eess-kernel-native/src/filters.rs:598`).

**It is [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s first rule, not
built.** Its clause 1: "An exclusion is resolved against the rule's own violations. One that matches none is a
configuration finding (it is stale; the ratchet has closed and the exclusion must go)." That ADR is Proposed since
2026-10-05, "not ready to rule", and "nothing below binds"; it "is rewritten after the maintainer decides how
exclusions should work". So this is not a defect against a binding decision. It is the decision that ADR is waiting
for, met by an adopter.

**The comment half of that rule was decided on 2026-12-28.** [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) (then Proposed) takes up a waiver comment that
waives nothing, and says of itself that it decides "the comment half of rule 1" of that same ADR, "which never bound". The owner's direction for it is that such a thing is an error, in the words quoted above.
**Whether a stale `.excluding()` is an error too was the owner's question, asked with that record,** and is answered: yes (2026-12-31).

**It has been weighed once, and not ruled.** The review of that ADR's research
([spike 0386](../../spikes/0386-strings-that-name-code.md), "Review") objected to exactly this half: an exclusion that
matches nothing was "remedy-optional and never a fault" by a recorded decision, `silent()` exists for exclusion lists
shared across workspaces, and "an unsuppressable stale finding with `silent()` exempting nothing removes that public
API and gives the shared-list recipe no achievable remedy"; this repository has the shape too, two lists shared by two
rules each. [Spike 1092](../../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md),
which prepared the waiver comment's decision, measured the same note and exit 0 for `.excluding()` in eess-py, eess-ts
and eess-md, said that the objection "is about patterns in a rule file" and not about a comment, and left
`.excluding()` to that review's ruling. So an answer has to say what a list shared by several rules does, and what
`silent()` is for afterwards. The two are one weakness: a sanction that is spent, said where an agent does not read.

## Fix

The kernel's filters make a finding of each entry that matches none, in the place of the note (`unused_exclusion_violation`,
`native/crates/eess-kernel-native/src/filters.rs`). [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 6 holds the decision, what it leaves open, and every run that
was rightly green and turns red. In short:

- it is an error that nothing suppresses, at every door; a rule that did not judge says nothing of its list;
- an entry is in use where it matches a finding, whichever entry of the list took that finding first;
- where the whole run is seen, an entry that any rule of the same id used is in use: what a rule used travels to the run beside
  what its comments waived. Rules of different ids are each told of what they do not use;
- `silent(pattern, reason)` declares that an entry may match nothing. The reason is new and required, and without one it
  declares nothing. eess-md, which refused `silent()`, reads it (that half of
  [bug 0918](../0918-a-rule-of-eess-mds-is-refused-for-silent-and-for-imperative.md));
- `.expectAllExcluded()` is unchanged, and a rule that declares it and passes has an exact list.
- the engine's own command line, which the recorded cases run, counts a rule whose finding the run folded as not failing, also where
  two rules said the same thing of one entry, or of one waiver comment. It counted both, and one failing rule of four read
  `4 of 4 rules failing · 1 violation`. A sabotage row that stayed green showed it. `eess-ts check` and `eess check` never said that:
  there every rule has run before any is counted. Measured with `eess-ts check` on 2026-12-29, with the mend taken out; `eess check`
  makes the same request, which was read and not run;
- each run of `eess-mermaid check --watch` is a run of its own. It took what an earlier run of the watch had used for in use, so an
  entry spent by the edit that the watch saw was passed in silence. The review of 2026-12-29 found it;
- every package whose rules take `.excluding()` exports `silent` on Node, where eess-md, eess-gherkin and eess-crossvalidate did
  not. The same review found it: this change's own test in eess-md imported it from the kernel;
- an entry of a rule that says by `.expectEmpty()` that it looks at nothing is told as that. No finding of such a rule is gone, and
  no other spelling of the entry would match, so the words for the other rules would send its author looking for both.

**Where it met [bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md),** released in eess-ts 1.2.0 while this was in review, and merged on 2026-12-29. A project that holds a
file eess-ts cannot read refuses every rule over it, and a run beside such a refusal says nothing of any entry or comment: that held
already, and has tests now. And `baseline`, which leaves its file as it was where nothing was judged, took a rule that threw for an
entry alone for one that was not judged. It was judged, so the baseline is written, and where the file is left as it was the entries
and comments are listed under their own headings.

**What it found here.** Two lists in `packages/ts/tests/archunit/arch-rules.test.ts` held 19 entries, 16 of which excused nothing; they are
deleted. The rule files of the gates held none. The rule `md/rules-ledger-engine-edge-is-current` is deleted: it pinned an
excluded edge only because a spent exclusion did not fail, and the exclusion fails its own rule now.

### What the same error would be, as it was put to the owner with [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)

Written 2026-12-29, half a page and no code. [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)'s first question to the owner is a `major` for the comment; this
is the other half of one weakness, so that there is one such upgrade and not two.

**The finding.** An entry of `.excluding()` that matches no finding of its rule is a finding of that rule, an error that
nothing removes but taking the entry out. It has no line in the code: it names the rule and the entry as written, and
under a command the rule file too. A rule checked on its own (`.check()`, a test) does not know its file, so there the
rule's id and the entry are what an author searches for. Two things carry over from [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) as they are:

- **A rule that did not judge says nothing of its entries** (its clause 1). A misspelt glob must not tell an author to
  delete a list that is in use.
- **The fold** (its clause 7). Where the run is seen, an entry that any rule of the same id spent is in use, told by the
  rule's id and the entry's text; a rule checked alone says it, with the way out.

**A list shared by several rules** ([spike 0386](../../spikes/0386-strings-that-name-code.md)'s first case). Answered in part.

- _Several rules of one id:_ the fold settles it, with nothing for the author to do.
- _Several rules of different ids:_ the fold by id does not reach it. Each rule has entries that only the others need, and
  the remedy is to give each rule the entries it needs, which an author can do. Folding by the entry's text alone would
  spare them that, and hide the case this record is about: an entry spent in rule A and in use in rule B still excuses
  A's next finding. So the fold should stay by id, and this is a red to be told of in the release. This repository
  has one such list, shared by two rules (`arch.internal.rules.ts`), and each of its entries is in use in both; none of
  the six `.excluding()` in its two rule files has a spent entry today.
- _One rule file run over several workspaces_ (`docs/recipes.md`, "Shared exclusions across workspaces"): each run is a run
  of its own, so no fold can see that another workspace used the entry. That is what `silent()` is for.

**`silent()`** (the second case). Answered, with one hole left.

- **This reverses a sentence of [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md),** whose rule 1 ends "Both are unsuppressable, and `silent()` exempts neither".
  For a spent entry `silent()` would exempt it. That ADR is Proposed and binds nothing; whoever decides this amends it.
- It stays, and means what its name says: the author declares that this entry may match nothing here, so no finding is made of it.
  That is the declaration an unsuppressable error needs to have a way out, as `.expectEmpty()` is for a selection.
- **Not answered:** an entry in `silent()` that matches nothing in any workspace. No run can know it, and it excuses the
  next finding in each. It can be said, not judged: the run's summary could name the silent entries that matched
  nothing, as it names what comments waived. Whether that is enough is part of the decision.

**What turns red,** besides an entry left over: a list shared by rules of different ids; a list copied whole from a page
(`docs/recipes.md` shows `.excluding('index.ts', 'main.ts', 'config.ts', /\.d\.ts$/)`, and a project without a
`config.ts` has a spent entry on the first day, so that recipe is rewritten with the change); one rule under two
interpreters or two tsconfigs. **What stays green:** an entry left over that a new finding already uses, as with a
comment; the page's advice to read the list of what was excused is for both, and `.excluding()` has no such list today.
Not measured: how many entries adopters have, and of which kind.

**If it is not decided with [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md),** a rule can still ask for it: a declaration beside `.expectAllExcluded()` that the
list is exact.

**How the open parts of that half page were answered:** a list shared by rules of different ids is told to each, and not folded,
for folding by the entry's text would hide this very bug; `silent()` is a declaration only with a reason; and an entry in it that
matches nothing anywhere is known to no run, which the decision record says rather than a line in the run.

**After version 2.0 was tried on copies of three projects (2026-12-29).** 78 entries were called left over in 57 rule runs, 31 as they are
written, and a count by a script, which set each entry against its rule's raw findings, named the same 78. Nothing about which entries are
judged was changed for it. The words were:

- **The finding names a cause it left out:** the rule may no longer look at what the entry is for. Six right entries were red because their
  rule's `.that()` had come to match 4 methods of 49, and the advice was to take them out. That cause now comes first, with how many
  subjects the rule examined, and with the word to keep the entry.
- **The upgrade text begins with the order of work:** run 2.0, delete what is red everywhere, then write reasons. Of 40 entries in
  `silent()` 18 matched nothing in any package, and a reason written first would have kept them. That such an entry is quiet for ever is
  [bug 1200](../1200-a-silent-entry-is-quiet-for-ever-whatever-its-reason-says.md).
- The trial's other finding is about a waiver comment, and is in [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 7: a rule checked alone speaks of the comments in the
  files it examined.

**The review of that change (2026-12-29) found two things in this half:**

- **In Python a call of `silent()` without a reason stopped the whole rule file,** in use or not: a `TypeError`, and no rule judged. The
  upgrade text could not be followed there, and the error told an agent to write the reasons first. The type asks for the reason now,
  as in TypeScript, and the call runs. The test through `eess check` was red first: an entry in use, a dead one, and a second rule
  of the file that must still be judged.
- **The finding's first advice was wrong where the thing itself is gone.** A rule that ends in `.notExist()` examines nothing once the
  function is renamed, and "see that the rule still selects it" sent its author to mend a rule that was right. Slices, `crossLayer`, `crossProject` and
  the smells have no `.that()` to look at. The words ask first whether the thing is still in the code, and name what each kind of rule
  selects by. A test follows both ways to green.

## Verification

- [x] Red test written first, through `eess-ts check` and the API: `packages/ts/tests/cli/an-exclusion-that-excludes-nothing.test.ts` and
      `packages/ts/tests/integration/an-exclusion-that-excludes-nothing.test.ts`, 26 of 34 red before the fix. eess-py's
      (`packages/py/tests/test_exclusions.py`, with `eess check`) and eess-md's
      (`packages/md/tests/an-exclusion-that-excludes-nothing.test.ts`) were written with the fix, and not run before it.
- [x] The reproduction above, on this tree's packages in the place of the released ones: both halves exit 1 and name each entry.
- [x] A list of exclusions shared by two rules, and one marked `silent()`, each do what the answer says.
- [x] The 67 recorded answers that moved are decided under this record. A script took the new findings out of each, with the counts
      and the numbering that follow from them, and what was left equalled the answer pinned or recorded before; in 37 of them only the note is gone, 36 for a rule that did not judge and one for a terminal that the caller's own object ends.
- [x] After the trial 124 decided answers moved again, none of stock's own: 94 hold the new remedy of a comment, 27 the new words on an
      entry, 3 both. A script put the new words in place of the old and nothing else, and the whole comparison ran once: red in five.
      Two of the 94 hold clause 7's change as well (`integration__exclusion-comments-e2e#bc8b6610ab49` and `#c1c9d6fe7719`: `.check()`
      hands back the rule's own finding alone). The other three were one case in three formats, pinned with 11 subjects for a rule whose
      folder holds 4 files. The number in "it examined N" is counted in the case and not taken from the engine; 6 answers call the filter
      with no rule and have none.
- [x] The 30 answers on entries moved once more with the reworded first advice, by a script that put the words in place and nothing else;
      the whole comparison and the five replays through the Node host then differed in nothing.

Deferred: none
