---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A finding you had can go quiet: a waiver written in the braces of JSX is read now.** `{/* eess-exclude <rule-id>: <why> */}` is the one comment JSX has between two tags. eess read `//` alone, so such a waiver waived nothing, and nothing said so. It now waives the line after its braces close, in a `.tsx` file and in every JavaScript file.

**To find yours:** `git grep -nE '/\* *eess-exclude'` lists those written on one line. Each names a rule by its id, and what it excuses is listed in the run, under "suppressed by inline … eess-exclude comments". One with no reason fails its rule, as a `//` waiver does.

- A region goes from `{/* eess-exclude-start <rule-id>: <why> */}` to `{/* eess-exclude-end */}`, and the reason may run over several lines.
- What eess says of such a waiver is written in braces too. `// eess-exclude …` between two tags is text on your page, not a comment.
- Any other `/* … */` is still no waiver: before an attribute, or in plain code, write `//`.
- The pages on waivers showed one above a method, which has not covered a finding inside it since 1.0. They show it above the line at fault.
