---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding you had can go quiet: a waiver written in the braces of JSX is read now.** `{/* eess-exclude <rule-id>: <why> */}` is the one comment JSX has between two tags. eess read `//` alone, so such a waiver waived nothing, and nothing said so. It now waives the line after its braces close, in a `.tsx` file and in every JavaScript file.

**To find yours:** `git grep -nE '/\* *eess-exclude'` lists those written on one line. Each names a rule by its id, and what it excuses is listed in the run, under "suppressed by inline … eess-exclude comments". One with no reason fails its rule, as a `//` waiver does.

**And a run can turn red that was wrongly green.** Two waived regions of one rule in one file could be read as one, and a violation between them, which nobody had waived, was not said. It happened where a mark of a region was hidden: below a `//` comment that holds `/*`, as a glob does (`// as src/*.ts does`), with a block comment further down; or behind a JSX tag on its line (`</i> // eess-exclude-end`). A mark in either place is read now, so that violation is said. One inside a template's `${ … }` is still hidden (bug 1176): write it above the template. A waiver of one line hidden so did nothing, and does its work now.

- A region goes from `{/* eess-exclude-start <rule-id>: <why> */}` to `{/* eess-exclude-end */}`, and the reason may run over several lines.
- What eess says of such a waiver is written in braces too. `// eess-exclude …` between two tags is text on your page, not a comment.
- Any other `/* … */` is still no waiver: before an attribute, or in plain code, write `//`.
- The pages on waivers showed one above a method, which has not covered a finding inside it since 1.0. They show it above the line at fault.
