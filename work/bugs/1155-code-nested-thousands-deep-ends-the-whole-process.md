# Bug 1155: code nested thousands of levels deep ends the whole process, and names nothing

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.0.7 and on this tree; no red test is written.
- **Severity:** Medium. The run fails, so nothing passes by it. But it says neither which file nor why, and it takes the Node process with it: every other rule of the run, and a test runner that holds eess. No code written by hand comes near the depth; generated code could.
- **Origin:** self-found · the fix of [bug 1140](./fixed/1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

A file that holds `export const a = [[[…1…]]]`, and any rule that reads it, on Linux with Node's own stack of 8 MB:

| nested brackets  | 0.16.0                                      | 1.0.7                             | this tree                            |
| ---------------- | ------------------------------------------- | --------------------------------- | ------------------------------------ |
| 5,000            | refused: `Maximum call stack size exceeded` | judged                            | judged                               |
| from about 9,700 | the same                                    | from about 10,600: **`exit 139`** | **`exit 139`**, a segmentation fault |

A type in a JSDoc comment does the same (`@param {[[[…A…]]]} a`) where a function of the rule's own is handed the file: from about 6,400 levels
on 1.0.7, about 7,800 on this tree. By form it is between
about 7,800 and 8,700 levels, and some are refused by name past 10,000 ("nests deeper there than this engine's mirror").

The place moves by some hundred levels from run to run and with the build; it is the stack that ends, and no count.

## Reproduction

In a folder with `@nielspeter/eess-ts` installed:

```bash
mkdir -p src && printf '{ "include": ["src"] }\n' > tsconfig.json
node -e "const n = 20000; require('fs').writeFileSync('src/a.ts', 'export const a = ' + '['.repeat(n) + '1' + ']'.repeat(n) + '\n')"
cat > deep.mjs <<'RULES'
import { call, modules, project } from '@nielspeter/eess-ts'
console.log(modules(project('tsconfig.json')).should().notContain(call('eval')).rule({ id: 'x' }).violations().length)
RULES
node deep.mjs; echo "exit $?"
```

## Root cause

Every parser and walk here recurses once for each level, on the stack of the thread that called it. For code it ends in oxc's parser
(`parse_assignment_expression_or_higher_impl`, by `gdb`), for a JSDoc type in the crate's mirror of TypeScript's parser. The mirror has a bound,
10,000 levels (`MAX_DEPTH`, `native/crates/eess-ts-native/src/reader/tsx_mask.rs`), sized for the thread of 1 GiB that reads a file's literals on it. The reading of JSDoc
types runs the same mirror on the caller's own stack, which ends first.

## Fix

Not built. The direction, by [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md): a bound that refuses the file by name, with its depth and the remedy the other
refusals have, before any parser recurses. It has to hold for the smallest stack a rule is judged on and for the parser that is not
ours, so it is counted before the parse, from the text; what it costs to count is to be measured. [Spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md) settled the same for eess-py.

The refusal there is today for a JSDoc type past the mirror's bound speaks of `eess-exclude` directives, which that reading has nothing to do with; it should
say the depth.

## Verification

- [ ] Red test written first, through the public door, in a process of its own: the file above is refused by name and the next rule of the run is judged.
- [ ] The same for a type in a JSDoc comment, by each form that nests.
- [ ] The bound is far from every installed file: the deepest of them, measured.

Deferred: none
