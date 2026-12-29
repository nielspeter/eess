# ADR-012: The kernel borrows a lexer it cannot own

## Status

**Accepted** — 2026-08-31.

**Extended by:** [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md)

**Amendment proposed (2026-12-19), not yet accepted:** a comment the kernel cannot lex, lent by its
dialect (the section of that name below, and its four rows), from
[plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 44. The owner
accepts or rejects it at the merge of eess-py into `main`, when
[plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) is done, as
[ADR-026](./026-eess-py-reads-its-environment-from-the-interpreter.md)'s amendments are; that merge
rewrites this line, the section's heading and its rows.

Prerequisite for [plan 0188](../work/plans/0188-unify-the-duplicated-engine-modules.md),
which names it as one of two decisions it "cannot settle by writing code".

## Context

`parseExclusionComments` decides whether an `eess-exclude` directive is a real
directive or just text that looks like one. Getting that wrong is not cosmetic in
either direction:

- Honour a directive inside a string literal and any file containing that text
  can suppress a real violation — [bug 0154](../work/bugs/fixed/0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md).
- Miss a real directive and an author's waiver silently does nothing.

Knowing which spans of a file are comments requires knowing the language. **The
kernel does not know any language.** It declares zero dependencies (gated by
`check:integrity`) and has no AST, because four of the five dialects it serves —
`eess-md`, `eess-mermaid`, `eess-gherkin`, `eess-crossvalidate` — have no
TypeScript to parse.

So the family shipped two implementations:

|                                              | how it finds comments                                                                  |
| -------------------------------------------- | -------------------------------------------------------------------------------------- |
| `packages/core/src/exclusion-comments.ts`    | regex masking, routed on file extension (`CODE_LIKE` / `MARKDOWN_LIKE`)                |
| `packages/ts/src/core/exclusion-comments.ts` | a real `ts-morph` project, masking `StringLiteral` and `NoSubstitutionTemplateLiteral` |

They then diverged, which is the whole reason this decision is being made rather
than left implicit. [Bug 0227](../work/bugs/fixed/0227-eess-ts-is-silent-on-a-malformed-exclusion-start.md):
PR #88 fixed [bug 0158](../work/bugs/fixed/0158-an-undocumented-exclusion-directive-suppresses-and-only-warns.md)
in the kernel copy — a reason-free `eess-exclude-start` is reported against the
`-start` — and the eess-ts copy never received it. Measured, on the same input:

| input                     | kernel                         | eess-ts               |
| ------------------------- | ------------------------------ | --------------------- |
| bare `-start`, no rule id | names the fault, with a `Fix:` | **silent**            |
| bare `-start` + `-end`    | blames the `-start`            | **blames the `-end`** |

eess-ts is the dialect adopters install.

## Decision

**One parser, in the kernel. It takes the lexer as an optional capability, and
its default is the conservative one.**

```ts
parseExclusionComments(text, filePath, options?: { mask?: MaskNonComment })
```

A **masker** — `(sourceText, filePath) => string`, blanking non-comment spans,
length- and line-preserving — rather than the span-finder this ADR first
described. Both existing implementations already are one; the name was written
before the seam was read, and the seam is a single `mask(sourceText)` call.

Three properties, and each is the decision rather than an implementation detail:

1. **Optional.** A dialect that passes nothing gets the kernel's regex masker.
2. **The default is conservative** — when it cannot prove a span is a comment, it
   does not treat it as one. A directive is dropped rather than a violation
   silently suppressed.
3. **The dialect supplies accuracy, never correctness**, and this is enforced by
   composition rather than trusted: the kernel applies its own default masker to
   whatever the injected one returns. An injected masker can therefore only blank
   MORE, never less. It cannot expose a directive the default would have hidden,
   which is the only direction that can silently suppress a real finding.

`eess-ts` passes a `ts-morph`-backed finder, keeping exactly the accuracy it has
today.

## Alternatives rejected

**The kernel takes already-masked text.** This follows `PathUniverse`'s
established seam — the kernel takes materialized data, the dialect does the I/O —
and it was the first shape considered. Rejected because the obligation moves
outward: a dialect that forgets to mask passes raw text, and the parser then
honours directives inside string literals with nothing to notice. That is
[bug 0154](../work/bugs/fixed/0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md) reopened, per dialect, silently. **A default that is safe when a caller
does nothing is worth more here than consistency with a seam that has no such
hazard.**

**The kernel depends on `ts-morph`.** Refused by kernel purity — it would put a
TypeScript parser inside `eess-md`'s dependency tree, and it is gated.

**Leave both copies and gate that they agree.** A gate comparing two
implementations still has two implementations to fix, and [bug 0227](../work/bugs/fixed/0227-eess-ts-is-silent-on-a-malformed-exclusion-start.md) shows the fix
lands on one of them. The copies are the defect, not the drift.

## Amended during implementation — what a reason-free waiver does

Unifying the parsers exposed a second disagreement this ADR had not anticipated,
and it could not be left to each dialect without re-creating the divergence.

|           | reason-free `// eess-exclude foo`                                                                                                                           |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `eess-ts` | **applies** the waiver; `execute-rule` replaces the suppressed finding with an unsuppressable one saying the waiver states no reason (ts-archunit bug 0039) |
| kernel    | **dropped** it; the author saw the violation they were waiving, plus a line on stderr                                                                       |

Both were fail-closed. `eess-ts`'s is the better design — it tells the author what
to fix rather than showing them the thing they waived — so **the kernel adopts
it**, and the other four dialects gain it. That required the kernel's own
`execute-rule` to gain the promotion; applying without promoting would be the
fail-open, and is the one shape refused here.

A configurable option was written first and rejected: it would have made the
divergence a supported setting, so two adopters could get two behaviours from one
tool. A general tool needs one answer.

## Consequences

- One implementation. [Bug 0227](../work/bugs/fixed/0227-eess-ts-is-silent-on-a-malformed-exclusion-start.md)'s class cannot recur for this module.
- `MaskNonComment` and `ParseExclusionOptions` are on the kernel **root**, not
  `/internal`. This ADR first said the opposite — "family plumbing, a consumer
  never supplies one" — and that was wrong, caught by
  `packages/core/tests/root-surface.test.ts` the moment it was implemented:
  `parseExclusionComments` is itself a root export, so [ADR-011](./011-the-kernels-public-api-is-explicit.md) requires its whole
  signature to be nameable from the root. A root function whose options type is
  reachable only through `/internal` is exactly the misclassification that ADR
  exists to prevent. Who _supplies_ the value and where the type must _live_ are
  different questions.
- `eess-ts`'s parser is deleted. Its behaviour is preserved by the injected
  finder, not by keeping the file.
- A dialect can inject a bad masker, but not an unsafe one: composition means
  the worst outcome is over-masking, which hides a directive loudly rather than
  inventing one silently.

## Enforcement

| Clause                                                                                                                                                                                                                                                | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Status       |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ |
| Exactly one `parseExclusionComments` exists in the family                                                                                                                                                                                             | 1    | `check:guardrails` (`scripts/check-guardrails.mjs`) runs the shipped `agentGuardrails` preset over `packages/*/src/**`. It reported this pair at 100% before the unification and does not now. **`warn`, not `gated`, and the distinction is real**: `no-copy-paste` ships `.warn()`, so a second copy reappearing is reported and does not fail the build                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `warn`       |
| A dialect that injects nothing gets the conservative default, for code-like files                                                                                                                                                                     | 2    | `packages/core/tests/exclusion-reason-and-nesting.test.ts` and `packages/core/tests/exclusion-directive-position.test.ts` call `parseExclusionComments` with no options throughout, so every case in them asserts default behaviour; the option is additive                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `gated`      |
| A markdown file with no injected masker gets the conservative default                                                                                                                                                                                 | 2    | `packages/core/tests/mask-markdown.test.ts` pins top-level fences only. No test covers a fence in a list item or blockquote, a closer that carries an info string, `<pre>`, or a region delimiter indented four spaces, and the property is measured false for each ([bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `pending`    |
| A file the kernel cannot lex (neither code-like nor markdown) yields no directive, with any injected masker                                                                                                                                           | 2    | `packages/core/tests/exclusion-unlexable-file-types.test.ts` — reads none in `.feature`, `.yml`, `.yaml`, `.py`, `.mmd`, `.graphql` and `.txt`, for `//` and `<!-- -->` forms, with no masker and with an injected identity masker or a masker that blanks only `//`; it still reads one in `.ts` and `.md`. End to end: `packages/gherkin/tests/waiver-in-doc-string.test.ts` ([bug 0419](../work/bugs/fixed/0419-a-waiver-in-a-gherkin-doc-string-suppresses-a-real-finding.md))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | gated        |
| In a file that may hold JSX, a block comment that is all its braces hold and begins with a directive is read as one, and no other block comment is                                                                                                    | 2    | `packages/ts/tests/cli/a-waiver-in-jsx-braces.test.ts` · `it('one with no reason is told to write it in braces, and is green when that is done')`, and the rest of that file by file: what is read and what is not, in `.tsx`, `.jsx` and `.js`, through `eess-ts check`. The kernel's own tests in `native/crates/eess-kernel-native/src/exclusion_comments.rs` hold the other extensions                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated        |
| (proposed) A dialect's lexed comments are read after their introducer, in the three directive forms, and in no HTML form; a lent text is read only where it begins with the introducer; a path alone never asks for it                                | 2    | The kernel's own tests in `native/crates/eess-kernel-native/src/exclusion_comments.rs` (cited by file: `check:crossval` resolves only `packages/ts`'s titles): among them, a whole line lent with a `#` in a string on it yields nothing, and a `.py` file read by its path yields nothing; the TypeScript row above still holds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | gated        |
| (proposed) What the parser says of a lexed directive, its warnings and the remedy of a waiver with no reason ("Add a reason: …"), is written with its own introducer                                                                                  | 2    | The same file's tests, and `native/crates/eess-py-native/src/judge.rs` (its terminals' test, by file): the remedy reads `# eess-exclude <id>: <why>`. Not the kernel's `UNSUPPRESSABLE` sentence appended to that remedy, nor the notice of a file that could not be read: both still say `//`, words a host's own (eess-py's turns the first into Python's), task 43 of [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | gated        |
| (proposed) A dialect that lends comments lends only its lexer's comments, each beginning with its introducer, each with its own line, in the file's order                                                                                             | 2    | The kernel's half: the test above that a lent text not beginning with the introducer is no comment. Each lender's half, by its own row: eess-py's below, the first                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | gated        |
| (proposed) eess-py lends only what Python's tokens say are comments: a string, a docstring, an f-string's text or a `bytes` literal waives nothing, and a file's comments are named by that file, so one file's waiver never waives another's finding | 2    | `native/crates/eess-py-native/src/waivers.rs` and `native/crates/eess-py-native/src/judge.rs` (by file), end to end through `rule.check()` and `eess check` in `packages/py/tests/test_waivers.py`; proven falsifiable by the rows of `native/crates/eess-py-native/tests/sabotage.py` that break each branch (a local run, not a CI job)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | gated        |
| The identity masker leaves the default's refusals unchanged, for code-like files                                                                                                                                                                      | 2    | `packages/core/tests/exclusion-mask-injection.test.ts` — injects the identity function as a masker and asserts a directive inside a string literal is still refused. Verified by sabotage: replacing the composition with the injected masker alone reds exactly that test and no other. **Cited by file, not by `it()` title, and not by choice**: `check:crossval` resolves ADR test citations against `project('packages/ts/tsconfig.json')`, so no clause in any ADR can name a kernel test by title. The gap is the mechanism's, not this row's                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | `gated`      |
| An injected masker cannot make the parser accept what the default refuses                                                                                                                                                                             | 2    | Measured false for every file type on `main`'s kernel, and no blank-only composition can hold it: a masker that hides a region delimiter merges two waiver regions, and blanking more cannot restore a hidden delimiter. See the property 3 correction below. What replaces the clause is undecided ([bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `deprecated` |
| `eess-ts` keeps its `ts-morph` accuracy after the parser moves                                                                                                                                                                                        | 2    | `packages/ts/tests/helpers/exclusion-comments.test.ts` runs against the unified parser plus the injected masker, unchanged except where the reason-free decision below changed the answer                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `gated`      |
| A reason-free waiver applies, and becomes an unsuppressable finding                                                                                                                                                                                   | 2    | Four mechanisms, because one clause spans two engines and names whose finding it is. `packages/ts/tests/core/exclusion-comments-reach-every-condition.test.ts` · `it('an undocumented exclusion fails the build')` pins the **`eess-ts` fork**, which has its own copy of the filter. `packages/core/tests/exclusion-reason-and-nesting.test.ts` pins the **kernel's** promotion by driving `applyFilters` with a reason-free directive and asserting the finding's severity and unsuppressability (cited by file — see the row above for why a kernel test cannot be cited by title). And `scripts/nonvacuity/bad-undocumented-waiver.mjs`, claimed by `check:corpus`, proves it end to end through `eess-md`, one of the four dialects that do **not** fork the filter. Whose finding it is: the rule the waiver names, and no other ([bug 0815](../work/bugs/fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)), with a Fix in that id that clears it when followed: `packages/ts/tests/integration/a-waiver-is-judged-by-the-rule-it-names.test.ts` · `it('the rule the waiver names reports it, with a Fix in its own id that clears it when followed')`. | `gated`      |
| `MaskNonComment` is nameable from wherever `parseExclusionComments` is                                                                                                                                                                                | 1    | `packages/core/tests/public-surface-is-nameable.test.ts` — it failed on the first implementation of this ADR, which had put the type behind `/internal`; that is this row's own red-first evidence. By file, for the same reason as above                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `gated`      |
| The kernel gains no dependency in the process                                                                                                                                                                                                         | 1    | `check:integrity`'s phantom-dependency check: `@nielspeter/eess` declares no dependencies, so any bare import in its `src/` fails                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `gated`      |

### A correction, 2026-09-03

The row above previously cited the kernel test file as pinning "the kernel half
that all five dialects now share". It did not. That file tested the **parser** —
that a reason-free waiver applies and produces a warning — which is the
fail-**open** half. The promotion in `applyFilters` that makes the decision
fail-closed was asserted only by the `eess-ts` test, against `eess-ts`'s own
forked copy of the filter. So the clause was `gated` on the one dialect that does
not depend on the kernel's implementation, and unproven for the four that do.

Measured when it was found: deleting the promotion left the entire kernel suite
green, 206 tests passing. [Bug 0238](../work/bugs/fixed/0238-the-kernels-reason-free-waiver-promotion-is-untested.md)
records it and its fix; the row now names a mechanism per engine. This is
[bug 0189](../work/bugs/fixed/0189-adr-008s-preset-default-row-is-gated-over-a-changed-engine.md)'s
shape a second time — a row green over a different path than the clause it
states — which is why the correction is recorded here rather than edited away.

### A correction, 2026-09-13 — property 2 for markdown

**Property 2 does not hold for markdown.** It was measured through
`parseExclusionComments` with no masker, on `main` at `2a2a503`. A directive
waives a real finding on the next line when it sits inside:

- a fenced block in a list item;
- a fenced block in a blockquote;
- a fenced block at top level whose "closer" carries an info string;
- a `<pre>` block.

**A waiver can also widen with no injection at all.** A region's `-end`, and the
next region's `-start`, written inside list items and indented four spaces, are
prose to CommonMark. The default blanks every line indented four spaces, so the
two regions merge:

```text
<!-- eess-exclude-start corpus/pointers-resolve: first -->
- item one

    <!-- eess-exclude-end -->

see `missing.ts:1`

- item two

    <!-- eess-exclude-start corpus/pointers-resolve: second -->

text

<!-- eess-exclude-end -->
```

| Delimiters            | Exclusions          | The pointer on line 6 |
| --------------------- | ------------------- | --------------------- |
| indented four spaces  | **one, lines 1–14** | **silent**            |
| at column 0 (control) | lines 1–4, 10–14    | reported              |

So "a directive is dropped rather than a violation silently suppressed" does not
hold for markdown in either direction.

**Why.** The default markdown masker decides what is code with a line loop. It cannot see containers, it closes a fence on a closer that carries an info string, and it blanks every line indented four spaces, region delimiters included. [Bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md) records the shapes by value.

**The row is split.** "A dialect that injects nothing gets the conservative
default" was `gated` on kernel tests that contain no markdown container case.
Code-like files stay `gated` on those tests; markdown is `pending`.

### A correction, 2026-09-13 — property 3, for every file type

**Property 3 does not hold.** It says an injected masker "can only blank MORE",
and so cannot expose a directive the default would have hidden. That assumes the
default never shows more when its input is blanked more. Both defaults track
lexer state, so the assumption fails:

- **Markdown.** Blank a fence's delimiter lines, and the markdown default no longer
  sees a fence.
- **Code-like files.** Blank a string's quotes, or a block comment's `/*` and `*/`,
  and the code-like default no longer sees a literal or a comment.

Measured on `main`'s kernel (`2a2a503`) with `parseExclusionComments`:

| File       | Input                                                                                               | No masker               | Identity masker         | Masker blanking only the delimiters |
| ---------- | --------------------------------------------------------------------------------------------------- | ----------------------- | ----------------------- | ----------------------------------- |
| `probe.ts` | a string literal holding `// eess-exclude foo/bar: smuggled`                                        | 0 exclusions            | 0                       | **1 exclusion**                     |
| `probe.ts` | `/*`, then `// eess-exclude foo/bar: smuggled`, then `*/`                                           | 0 exclusions            | 0                       | **1 exclusion**                     |
| `doc.md`   | a fence holding `<!-- eess-exclude-start md/pointers: x -->`, its closer, a pointer, the region end | 0 exclusions, 1 warning | 0 exclusions, 1 warning | **1 exclusion, lines 2–5**          |

**Consequences for this ADR:**

- **A dialect can inject an unsafe masker, for any file type.**
- **The gated row never tested this.** "An injected masker cannot make the parser
  accept what the default refuses" was `gated` on
  `packages/core/tests/exclusion-mask-injection.test.ts`, which injects only the
  identity masker. Its clause is re-scoped to what that test shows: the identity
  masker leaves the default's refusals unchanged.
- **Why composition cannot bound it.** Blanking a region delimiter merges two
  regions. In `probe.ts`, `-start`/`-end`, then `export const bad = 1`, then
  `-start`/`const ok = 1`/`-end` gives exclusions on lines 1–2 and 4–6; a masker
  that blanks only the first `-end` and the second `-start` gives **one exclusion,
  lines 1–6**, waiving line 3. Every composition that only blanks keeps that merge,
  because blanking more cannot restore a hidden delimiter.
- **The clause is deprecated, not pending.** No mechanism can hold it as written.
  What replaces it is undecided ([bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md)).

Recorded here rather than edited away, like the correction above.

The Consequences sentence is false in both halves. A dialect can inject an unsafe
masker, and "the worst outcome is over-masking, which hides a directive loudly" is
also false: over-masking a region's delimiter widens a waiver silently, as the
property 2 correction shows with no masker at all. Two code comments repeat the
claim, at `packages/core/src/exclusion-comments.ts:137` and
`packages/core/src/mask-non-comment.ts` line 201 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-kernel-native/src/mask.rs`); [bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md) owns correcting them.

Files that are neither code-like nor markdown (for example `.mmd`, `.feature`,
`.yml`) route to the code-like masker too, and sit in no row. They were not
examined here. _(No longer true from 2026-10-15: see "Property 2, applied to files the kernel
cannot lex" below.)_

### Property 2, applied to files the kernel cannot lex, 2026-10-15

A file that is neither code-like nor markdown used to fall back to the code-like masker, as the
section above records. That reading is not conservative for such a file: a Gherkin doc string or a
YAML block scalar is not a JavaScript string, so `//` text inside one reached the scan and was read
as a directive. [Bug 0419](../work/bugs/fixed/0419-a-waiver-in-a-gherkin-doc-string-suppresses-a-real-finding.md)
measured it in eess-gherkin: a waiver written inside two doc strings suppressed a real
duplicate-title finding.

This is property 2 applied, not a new decision. The kernel cannot prove any span of such a file is a
comment, so it treats none as one: its default masker blanks every character but line breaks
(`maskEverything`, `packages/core/src/mask-non-comment.ts`). Under property 3 that default runs over
any injected masker, so no dialect can read a directive in such a file either. Two consequences:

- **There is no waiver for findings in these files today.** eess-mermaid's `.mmd`, eess-gherkin's
  `.feature` and any other non-code file. The finding stays red. Re-enabling a language's own
  comment form (Gherkin's or Python's `#`) is the amendment [bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md) and [proposal 016](../work/proposals/promoted/016-eess-py-a-python-dialect.md)'s change 2
  already owe: a dialect would have to supply what the kernel cannot prove.
- **An ignored directive is not reported yet.** The parser returns nothing for such a file, so the
  inert-directive warning of [bug 0255](../work/bugs/fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md) never fires there.
  [Bug 0421](../work/bugs/0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md)
  owns saying so.

### Property 2, applied to the comment of JSX, 2026-12-29

Between two JSX tags the one comment is `{/* … */}`; `//` is text on the page there. The kernel's
default blanks every block comment, since one that explains a directive declares none ([bug 0154](../work/bugs/fixed/0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md)),
so a waiver between two tags was read as nothing, in silence ([bug 1171](../work/bugs/fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md)).

The kernel now reads the three directives in a block comment that is all its braces hold and begins with
one, in a file that may hold JSX (`.tsx`, and every JavaScript extension). This is property 2 applied,
not a new decision: `/*` and `*/` outside a literal are a comment, and one that begins with the
directive does not explain it, which is what [bug 0154](../work/bugs/fixed/0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md)'s
second mechanism holds for `//`. Every other block comment stays blanked: `//` can be written wherever one can.
A dialect that blanks block comments itself leaves these to the kernel, as eess-ts does. The owner has not been asked whether
that reading of property 2 holds; if it does not, this section and its row go, and so does the form.

### A comment the kernel cannot lex, lent by its dialect, 2026-12-19 (proposed, not yet accepted)

eess-py ([plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 44)
needs Python's `# eess-exclude`. The kernel read none: a `.py` file is one it cannot lex, so its
default blanks the whole file, and runs over any masker a dialect injects (the section above). This
is the amendment that section and [proposal 016](../work/proposals/promoted/016-eess-py-a-python-dialect.md)'s
change 2 said a language's own comment form would need.

**Decided.** For a language the kernel cannot lex, the dialect hands the kernel the comments its own
lexer found, each with its line and its text from the language's introducer to the line's end, and
the kernel's one parser reads the same three directives after that introducer
(`parse_lexed_comments`, `native/crates/eess-kernel-native/src/exclusion_comments.rs`). The HTML
forms are not read there, and none of the kernel's masks runs. What is said of such a directive is
written with its introducer: the parser's warnings, and the remedy of a waiver with no reason, which
is told to write `# eess-exclude <id>: <why>`.
The applying, the reason-free promotion and the stale notice are the kernel's filters, unchanged.

**What it reverses, for this class only.** It takes up the alternative rejected above, "the kernel
takes already-masked text", narrowed to comments. That was rejected because a dialect that forgets
to mask reopens [bug 0154](../work/bugs/fixed/0154-a-directive-inside-a-string-literal-suppresses-a-real-violation.md)
with nothing to notice. Here the door is opt-in: a dialect that lends nothing gets nothing read, so
the default is still safe when a caller does nothing. And the kernel checks what it is lent: a lent
text is read only where it begins with the introducer, so a whole line lent by mistake, with a `#`
in a string on it, is no comment. It also reverses property 3 for this class: the dialect's lexer
supplies correctness, not only accuracy. That is the decision the 2026-09-13 correction left
undecided, taken here for lent comments alone; [bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md)
stays open for markdown and code-like files, which keep the masker.

**What a lender owes**, whichever dialect lends: only its lexer's comments, each beginning with its
introducer, each with its own line, in the file's order (the region stack reads them in order). The
kernel enforces the first half it can see; each lender's row says how it keeps the rest.

**Why not a masker, the family's way.** A masker is composed with the default the file's path
chooses. For a `.py` file that default blanks everything, so no masker can show a directive; and the
code-like default cannot stand in for it: it takes an apostrophe in a `#` comment for a string and
blanks the rest of the line, and blanks only the first line of a docstring, whose later lines it
would then read as comments. Composition never bounded a dialect anyway (property 3's correction
above): the dialect's lexer supplies the correctness here, in place of a default the kernel cannot
have. What it lends is narrower than a masker's output: its comments and their lines, never the
file's other text.

**What does not change.** Property 2 by path: a file the kernel cannot lex, read by its path alone,
yields no directive (the row above, and a kernel test that a `.py` file still yields none). The
class is asked for by a dialect, never by an extension, so eess-gherkin's `#`
([bug 0291](../work/bugs/0291-the-markdown-masker-honours-a-directive-inside-code.md)) and the
silent ignored directive of [bug 0421](../work/bugs/0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md)
stay as they were: a dialect that lends no comments gets none read.
