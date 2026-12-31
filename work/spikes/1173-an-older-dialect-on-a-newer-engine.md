# [Spike 1173](./1173-an-older-dialect-on-a-newer-engine.md): what keeps an older dialect right on a newer engine

Run 2026-12-29, beside the mend of [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md), on
`an-older-host-on-a-newer-engine`, cut from `main` at b4675aab5. No code: it brings a design back for a decision.

**What followed.** The second choice, with its check, was decided for on 2026-12-30 under the owner's delegation. The number is sent
since [plan 1203](../plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md), which amended
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md); the check is
[plan 1204](../plans/1204-published-releases-of-each-dialect-run-on-the-trees-engine.md), a Draft.

**The question.** Every dialect takes a range of the kernel (`^1.1.0`) and the kernel pins its engine exactly. So a dialect runs on engines newer than the
one it was built and tested with, and neither says anything about it. In [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) that made a rule pass falsely. What is to keep the next one out?

**Answer: the host says in each request which form of an answer it reads, and the engine writes that form or refuses by name. A check in CI runs published
releases of each dialect on the engine of the tree, one for each way of reading still in range, for without it nobody notices that a form changed.** Pinning the kernel exactly would stop the
mix too, and costs an adopter more than it saves. A minor of every dialect at each change does not stop it at all.

## What the records decide

- [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3: every plan names its format version, and an engine refuses one it does not know. That is what the host
  **sends**. What the engine sends **back**, the file's nodes above all, has no version: the schema describes it, and an older host does not read the schema.
- Clause 5 there: a rule is judged, or refused by a named reason that says what to do.
- [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md): a pass is constructed from evidence. A pass over names the host misread is not.
- `RELEASING.md`: two copies of the kernel in one project split its state in silence, so the peer floors are kept at the shipped versions.

## Measured

- **How often a form changed.** Between the tags v1.0.0 and v1.1.1, 5 commits changed both a `native-*.ts` of eess-ts and the engine's crates (two of them are whole pull requests,
  squashed). One made an older eess-ts misread what it is sent (42afa80b7, three answers). In eess-md, eess-mermaid and eess-crossvalidate none was found, over their recorded
  cases alone. [Bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) says what was compared.
- **What finds it.** 521 small files, one for each place a comment's line can break in 39 JSDoc tags, show all three. Reading every answer of every node of them
  costs 43 s of processor time for one host on one engine.
- **The mix is what npm gives.** eess-ts 1.0.0 installed today runs on engine 1.3.0. With a lockfile, an update of eess-md alone brings it under eess-ts 1.1.0.

## The choices, and what each costs an adopter

### 1. A dialect pins the kernel exactly

A dialect then always runs on the engine it was tested with, and the mix cannot be.

- **Two dialects of different releases bring two kernels and two engines.** Installed so (eess-ts 1.1.0 with its kernel nested, eess-md 1.1.1): 55 MB where one
  pair is 30 MB. `ArchConfigError` of the one is not that of the other. What was tried across the two was right: a rule with one side from each dialect gave its three findings,
  and a receipt of the one was read by the other. What is counted per kernel (waivers, coverage of edges, colliding ids) is split, as `RELEASING.md` says.
- **In Python it cannot be installed.** One environment holds one version of `eess`, so two dialects that pin two versions of it exclude each other: every dialect
  would have to be updated in one step, always.
- **A mend of the engine reaches nobody who does not update the dialect.** [Bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md)'s own mend would not reach eess-ts 1.1.0. Every patch of the engine would be a release of all
  five dialects on npm and all five on PyPI.
- It does nothing for eess-ts 1.0.0 to 1.2.0, which are published with a range.

### 2. The host says which form it reads

A number in each request, one per dialect, raised when the engine starts to send something an older host would misread. The engine knows what each number holds.
Where it has nothing the host's form cannot say, it writes that form. Where it has, it does not hand it over: the file or the rule is refused, by a reason that says "this eess-ts does not
read … upgrade it to …".

- **What an adopter meets:** nothing, until a rule meets such a form. Then a red run that names the remedy, where today it is a wrong answer. It is the refusal engine
  1.2.0 gave for the same file, with a remedy that works.
- **What it asks of us:** a number, a table in the engine of what each number holds, and the discipline to raise it. The last is the weak point, so it needs the check below.
- A host that sends no number is one of 1.0.0 to 1.2.0, and gets what [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) leaves: form 1.
- It does not close the two answers of [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) that stay wrong, since 1.1.0 and 1.2.0 cannot be told apart. It would have.

### 3. Each engine release that changes a form is a minor of every dialect

- **It does not stop the mix.** The release 1.1.1 did just this for the one dialect concerned: eess-ts 1.2.0, a minor, with the reading that fits, came out with engine
  1.3.0. An older eess-ts takes that engine all the same.
- An adopter gets releases of four dialects in which nothing changed, and nobody is told that two versions do not fit.
- What is right in it is done already: the dialect concerned ships with the engine, and its floor is raised to that kernel.

### A fourth, tried in the review: the kernel names the dialects it goes with

The kernel would list each dialect as an optional peer with a floor (`peerDependenciesMeta`), so that npm brings an old dialect along, or stops. Tried with npm 11.19 and stand-in packages
on a throwaway registry: an update of eess-md alone then moves eess-ts to 1.2.0, but `npm i eess-ts@1.1.0` still gets the mix, nested, with exit 0 and no warning. It replaces nothing.

Not tried: the kernel ships with the engine and is called by the dialect, so it could add the version of the calling dialect to each request, for hosts that send no number too. Where two copies are
installed it must know which of them calls.

## Recommended: the second, with its check

1. **The next eess-ts sends the number of the form it reads**, and so do the other dialects at their next release, in both host languages. No engine asks for it yet; it costs a field.
2. **CI runs published releases of each dialect on the tree's engine** when `native/` changes, over written forms, and compares each answer with the one on
   that release's own engine and with the tree's host. **One release for each way of reading that the range still admits**, and not the last alone: on engine 1.3.0, by the review's run, eess-ts 1.1.0 has 25 wrong
   names of 36 and 1.2.0 has none, so today 1.1.0 runs beside 1.2.0. An answer like neither fails the build, **unless it is written down as wanted**, with its record, as in every `decided.json`: the
   `*` that eess-ts 1.2.0 sees as a comment since [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) is like neither, and is meant. Whoever meets it writes the old form as it was, as [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) did, or raises the number.
3. **The engine refuses by name** what a host's form cannot say, from the first change that needs it, and not before.
4. **[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) is amended in two clauses.** Clause 3, to hold for what the engine sends back as it does for a plan. Clause 5, whose list of reasons is closed and has none for this:
   a form of an answer that the host does not read.

The first is small and only gains by coming early: each release without it is one more that cannot be told apart. The second is the one that finds a fault. A plan is written if this is accepted.

## What this does not answer

A newer engine also **reads more**: a project that was green can turn red, or be refused, by an update of a package that says nothing about it (eess-md 1.1.1 brings engine 1.3.0,
which refuses a project with a file eess-ts cannot parse). The answers are right, so no form is involved. What is owed there is a sentence where the adopter looks. The changeset of an engine
that can change a verdict names the kernel too, whose changelog is then in the diff of every such update; [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md)'s does.
