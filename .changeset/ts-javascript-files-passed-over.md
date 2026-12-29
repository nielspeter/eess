---
'@nielspeter/eess-binding': minor
'@nielspeter/eess-ts': minor
---

**A JavaScript file that holds JSX was passed over by every rule, and is judged now** (bug 1164). From 1.0.0 to 1.1.0 a `.js`, `.mjs` or `.cjs` file with one JSX tag in it was read as an empty file: no call, no import, no function, no cycle through it was seen, and the run said `✓ … 0 failing`. So a React project that writes its pages in `.js` files, as many made with Create React App and Next do, was green whatever was in them. Files named `.jsx` and `.tsx` were judged. The same held for a `.js` file with types in it, Flow's or TypeScript's (`function Page(props: Props)`, `import type`).

**A check that was green can turn red, and it is right.** Who is affected: a project whose files include JavaScript (`allowJs`, or a tsconfig over `.js` files) with JSX or types in them. Every rule looks into those files for the first time since 1.0.0: `notContain`, `notImportFrom`, `functions()`, `classes()`, slices, layers and cycles, the guardrails. Expect many findings at once if you have many such files. Look at them, mend what you can, and accept the rest in a baseline. One written by 0.16.0 matches: that version judged these files. A rule with a function of your own was refused at such a file, and is judged. `jsxElements()` is of `.jsx` and `.tsx` files, as its page says, and holds nothing of a `.js` file, as before.

**A run that was right can be refused: that is why this is a minor release.** A file that eess-ts cannot parse, most often one with a syntax error, was read as an empty file too, and nothing said so (bug 1163). Now the project that holds it is not judged: each of its rules is red, the first says which files, where, and what the parser met there, and no baseline, waiver or `--changed` takes it away. It had better be known than passed over, since what a rule forbids may stand in that file.

```
no-eval could not be judged, so it enforced nothing in this run: … (source-file-not-read): …/tsconfig.json: this project holds a source file that eess-ts could not parse. No rule was judged, since what a rule forbids may stand in it:
  …/src/draft.ts:2: Unexpected token
```

What to do: mend the file. If it is broken on purpose, a parser's test data or a template, leave it out of the project with `exclude` in the tsconfig the rules use, and import it from no file that stays in. Where TypeScript's compiler finds nothing wrong at that place, it is a limit of eess: please report it with the message.

**`collectFunctions()` holds the exported functions and methods of a `.d.cts` and a `.d.mts` file**, as `functions()` does from this release on (bug 1160). Who is affected: a rule of your own that calls it over a project with such files, which was handed only what is written with `declare`.
