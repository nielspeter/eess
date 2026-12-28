# Bug 1133: a refusal for a file eess could not read tells the author to fix the rule, which is right

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-jsdoc-name-ending-in-a-dot`, with [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md): such a refusal brings a remedy of its own, and the command reports that one.
- **Severity:** Medium. The run fails, as it must; what is false is the remedy, and an agent that follows it edits a rule that has no fault. [ADR-009](../../../adr/009-agent-first-failure-surfaces.md) makes the remedy part of the product, and [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5 asks of each refusal that it say what to do instead, which this one did not.
- **Origin:** inbound · the second Python adopter, which also has a Next.js site held with eess-ts, 2026-12-28, in the same report as [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-29

## Symptom

The refusal of [bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md) is of
a file eess could not read, by a rule that is written right. The command says:

```
walk/see is misconfigured in this rule file, so its rules enforced nothing in this run: eess-native declined rule "walk/see" (rule-kind-not-ported): the native view of …/labels.ts is not built: …
  Fix: Fix the call to walk/see in this rule file. This is a fault in how the rule was configured, not a finding about the code under test — editing the code cannot clear it.
```

Each sentence of the remedy is false here: the call has no fault, and an edit of the code (the comment) would clear it.

## Reproduction

A form eess still refuses, reached by a rule's own function: `packages/ts/tests/cli/a-rule-refused-for-a-file-eess-cannot-read.test.ts`.
On 1.0.7 also
[bug 1132](./1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md)'s.

## Root cause

`Command::misconfigured` (`native/crates/eess-kernel-native/src/rule_file.rs`) has one remedy for every refusal that
does not bring its own on a line that starts `Fix: `, the way
[bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) made for a project with a source file that
cannot be read. The refusal for a file whose view is not built brought none, at any of the six places it is made. Its
reason's name cannot tell the two kinds apart: `rule-kind-not-ported` is also what a rule written wrong is refused by
([bug 0784](../0784-a-rule-written-wrong-is-refused-as-not-ported.md)).

## Fix

The way [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) made, used where it was missing.
`not_viewed` (`native/crates/eess-ts-native/src/host_view.rs`) is the one place that words this refusal, for each of the
six, and it carries the remedy:

```
walk/right could not be judged, so it enforced nothing in this run: eess-native declined rule "walk/right" (rule-kind-not-ported): the native view of …/outer.ts is not built: a directive in a module block
  Fix: this is a limit of eess, not a fault of the rule, which may be right as it is: eess could not read the file named above, and the rule's own function reads it. Meanwhile, keep the function from that file: one that walks imports can resolve only the project's own specifiers (`./`, `../` and the tsconfig's path aliases), so that it follows only the project and no installed package. Where the file is yours, the form named above can be written another way. Please report it with this message.
```

The refusal where the same file is a rule's own subject and no ts-morph resolves to hand it by (`tsMorphProject`,
`packages/ts/src/core/project.ts`) had its remedy in the sentence, where the command does not look for one, and was
reported with "Fix the call to project" beside it. The remedy is on a line of its own now.

**Nothing is weakened.** The run fails as before, the finding is unsuppressable as before, and the reason's name is the same.
A refusal that is the rule's fault (`value-not-data`: a function where a text belongs) keeps the words that say so.

**What is recorded.** The old remedy stands 103 times in eight recorded case files: 61 decided answers and 42 of stock's.
Not one is of a refusal of the engine; each is a configuration error the rule file makes itself (a condition of
another builder, a tsconfig that is not there, an unknown report mode), for which the sentence is true. None moved.

**Left as it is.** Ten more messages of eess-ts write their remedy inside the sentence (`native-guard.ts`,
`native-numberings.ts`, `native-typescript.ts` and one more in `project.ts`: two copies of ts-morph, a ts-morph to
reinstall), and are reported with the general remedy beside their own. They are about the ts-morph that is installed or a view the rule froze, not
about a file eess cannot read. A refusal for a method the view does not answer keeps the general remedy too, which is
true of it: another call in the rule's own function clears it.

## Verification

- [x] Red test written first, through the command: a rule refused for a file eess cannot read has a remedy that is true (`packages/ts/tests/cli/a-rule-refused-for-a-file-eess-cannot-read.test.ts`; red on the unchanged tree by "misconfigured").
- [x] A rule refused for its own fault keeps the words that say so (the same file, green before and after).
- [x] A body search, which asks for the file's walk itself, is refused by the same words (`native/crates/eess-ts-native/src/host_view/tests.rs`).

Deferred: none
