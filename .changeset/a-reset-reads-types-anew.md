---
'@nielspeter/eess-ts': patch
---

**`check --watch` could say `✓` over an edit that broke a rule about types** (bug 1172). A rule that reads a type, such as `haveReturnTypeMatching()`, or a function of your own that calls `getType()`, went on judging the types from before the edit until the watch was started again. A rule whose own function followed an import to the edited file was refused instead, with "differs from its view".

The same happened after `resetProjectCache()`, so in a test suite that calls it in `afterEach` and writes its files again at the same path. In eess-ts since 1.0.0. **A check that was green can turn red**: a watch, or such a suite. A run of `check` without `--watch` was always right.

After a reset two more things are read anew: the compiler options of a tsconfig whose `extends` base changed, and the file list of a project you hold over the reset (`pathUniverse()`, and the `ruleFiles` of `agentGuardrails`).

A reset costs what it did: where no file changed, TypeScript's program is used again.
