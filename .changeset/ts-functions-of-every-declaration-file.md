---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**`functions()` holds the functions and methods of a `.d.cts` and a `.d.mts` file** (bug 1160), and of a declaration of another kind of file (`style.d.css.ts`), as it does those of a `.d.ts` file. From 1.0.0 to 1.1.0 it held only what is written with `declare`, so it passed over `export function f(): number` and every method of a class there, whatever the rule forbids.

**A check that was green can turn red.** Who is affected: a rule built of `functions()`, `noStubComments()` and `agentGuardrails()` among them, over a project whose files include a `.d.cts` or a `.d.mts`. What it reports was there before.

**A member with a computed name is named by its text, brackets and all** (bug 1161): `K.[/* why */ X]` and `K.[ X ]`, where 1.0.0 to 1.1.0 said `K.[X]` for both. Who is affected, and only where such a name holds a comment or spaces inside its brackets:

- a rule that selects by that name (`haveNameMatching`, `haveMethodNamed`): write the name as it stands in the code;
- a baseline written by 1.0.0 to 1.1.0 with an accepted finding in such a member, which is reported once more. One from 0.16.0 matches. Look at what is reported, then write the baseline again (`eess-ts baseline`).
