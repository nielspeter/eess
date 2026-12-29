# Bug 1139: ten refusals of eess-ts write their remedy inside the sentence, and the command adds "Fix the call to …" beside it

## Status

- **State:** Draft. One of the ten reproduced through the command on this tree; the other nine read at the sources.
- **Severity:** Medium. The run fails, as it must, and the true remedy is in the finding; the line a reader looks for, `Fix:`, says something else, and an agent that follows it edits a call that has no fault. [ADR-009](../../adr/009-agent-first-failure-surfaces.md) makes the remedy part of the product.
- **Origin:** self-found · the fix of [bug 1133](./fixed/1133-a-refusal-for-a-file-eess-cannot-read-tells-the-author-to-fix-the-rule.md), 2026-12-28
- **Reported:** 2026-12-29

## Symptom

A rule whose function freezes the node it is handed and then asks for its class:

```
views/frozen is misconfigured in this rule file, so its rules enforced nothing in this run: … the view was frozen (`Object.freeze()`, `Object.seal()` or `Object.preventExtensions()`), and JavaScript then lets it name no class of ts-morph. Fix: do not freeze it, or ask before.
No JavaScript engine answers in its place.
  Fix: Fix the call to views/frozen in this rule file. This is a fault in how the rule was configured, not a finding about the code under test — editing the code cannot clear it.
```

Two remedies, and the one on the finding's own line is the general one. `--format json` carries that one alone as
`suggestion`.

| where                        | what is refused                                                                                                                    | its own remedy                                      |
| ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| `native-guard.ts`, two       | the class of a view where two copies of ts-morph are loaded, or of one that was frozen                                             | install one copy; do not freeze it, or ask before   |
| `native-numberings.ts`, two  | a number two ts-morphs number otherwise, or a project another TypeScript made                                                      | install one version; make the project with that one |
| `native-typescript.ts`, five | a ts-morph whose TypeScript does not load or is not there, a `typescript` with no numbers, a flag or an option with no counterpart | reinstall ts-morph; add it; compare by name         |
| `core/project.ts`, one       | a ts-morph that exports no `Project`                                                                                               | reinstall ts-morph                                  |

All of them are under `packages/ts/src/`.

## Reproduction

In a project with `ts-morph` and `@nielspeter/eess-ts`, `npx eess-ts check frozen.rules.mjs` over:

```js
import { definePredicate, modules, project } from '@nielspeter/eess-ts'
import { SourceFile } from 'ts-morph'
const p = project('tsconfig.json')
const file = definePredicate('be a source file', (f) => Object.freeze(f) instanceof SourceFile)
export default [
  modules(p)
    .that()
    .satisfy(file)
    .should()
    .notImportFrom('**/nowhere/**')
    .rule({ id: 'views/frozen', because: 'x' }),
]
```

## Root cause

The command takes a refusal's own remedy from a line that starts `Fix: ` (`own_remedy`,
`native/crates/eess-kernel-native/src/rule_file.rs`), the way
[bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) made. These ten write
`… . Fix: …` inside the sentence, where it does not look.

## Fix

Not built; the direction only. Each writes its remedy on a line of its own, as
[bug 1133](./fixed/1133-a-refusal-for-a-file-eess-cannot-read-tells-the-author-to-fix-the-rule.md)'s fix did for the eleventh.
Reading `Fix:` anywhere in a message instead would be wrong: a rule file's own error may hold the words.

To look at when it is built: the command then opens the finding with "could not be judged" in place of "is misconfigured in
this rule file", which is right where the installation is at fault and less so for a view the rule froze.

## Verification

- [ ] Red test written first, through the command: a rule refused for a frozen view has its own remedy, and only that one, as `suggestion`.
- [ ] The same for one message of each file of the table.
- [ ] No message of `packages/ts/src` writes `Fix: ` after a sentence on the same line, held by a test over the sources or the built messages.

Deferred: none
