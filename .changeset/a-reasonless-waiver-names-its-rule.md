---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-md': patch
---

A waiver comment with no reason is now a finding of the rule it names, and of no other (bug 0815).
Up to eess-ts 1.0.4 (the kernel `@nielspeter/eess` and `@nielspeter/eess-binding` 1.0.3, and every
dialect on them), `// eess-exclude other/rule` with no reason also failed **every other rule** with
a finding in the same file, under that rule's id, and its Fix said
`Add a reason: // eess-exclude <that rule>: <why>`. Followed as written, that remedy rewrote the
waiver of `other/rule` into a waiver of the other rule, which then excused that rule's real finding
on the next line, and the build went green.

**Who is affected:** a file holding a waiver with no reason, checked by more than one rule with an
id. If you followed such a Fix, the waiver now names the wrong rule: look for a
`// eess-exclude <id>: <why>` whose reason you wrote to clear that finding, and check it names the
rule it was meant for. The finding of the rule the waiver names, and its Fix, are unchanged.
