---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding you had can go quiet: a waiver in a hole of a template is read now** (bug 1176). eess-ts took a template for one literal, with all that stands in its `${ … }`. So `// eess-exclude <rule-id>: <why>` at the end of a line in there, as in a `className` over several lines, waived nothing, and nothing said so. It waives the line below it now, as everywhere in code. And a template type such as `` `/api/${string}/*` `` hides the waivers below it no more. In a Markdown file that a rule of eess-ts reports on, neither does a glob such as `src/*.ts` with a `*/` further down, nor an apostrophe on the waiver's own line.

**To find yours:** `git grep -n eess-exclude` lists your waivers. The ones meant stand between a `${` and its `}`, below such a type, or in such a Markdown file. What a waiver excuses is listed in the run, under "suppressed by inline … eess-exclude comments".

**And a run can turn red that was wrongly green.**

- Two waived regions of one rule in one file could be read as one, where the end of the first and the start of the second each stood in such a hole. A violation between them, which nobody had waived, is said now.
- In such a Markdown file a glob could join two regions the same way, and an example of a waiver in a code block could be taken for a waiver. eess-ts reads the file as eess-md does now. **If you meant a waiver inside a code block in earnest,** write `<!-- eess-exclude-start <rule-id>: <why> -->` above the block and `<!-- eess-exclude-end -->` below it. One line above the block is not enough: it covers the line of the fence.
- A waiver written behind `#!/usr/bin/env node` on the first line is none.

**`.vue` and `.svelte` files moved too:** the kernel reads their waivers now, without TypeScript's parse, which cannot read a page. Of 11,878 waivers in the scripts of 242 `.vue` files none changed. On the page itself a glob or a lone backtick can still hide the waivers below it.

The engine does this, so an eess-ts of version 1 that you do not update has it too, once its kernel is this one.
