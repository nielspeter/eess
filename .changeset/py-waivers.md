---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads waivers (plan 0686, task 44): `# eess-exclude <id>: <why>` above a finding waives it, and
`# eess-exclude-start <id>: <why>` to `# eess-exclude-end` waives the lines between, as `//` does in the
other dialects. The kernel's one exclusion parser reads them from the comments the project's read already
holds, as Python's tokens give them, so what a string, a docstring, an f-string or a `bytes` literal holds
waives nothing; a waiver with no reason, one that waives nothing and one for a rule with no id are said as
the kernel says them for every dialect, and the remedy of one with no reason is written with `#`. A
file's waivers are its own, and `eess check` counts what comments waived, in the JSON report's
`commentSuppressed` and beside the terminal's summary, as eess-ts's command does. A silent
handler's fix now says it may be waived, with why, and a cause's words say a `# eess-exclude` comment
does not suppress it either. The kernel gains `parse_lexed_comments` beside its
parser (an amendment of ADR-012, proposed); what it reads in a file by its path is unchanged, so nothing eess's Node
packages ask of the library changes, and nothing is published.
