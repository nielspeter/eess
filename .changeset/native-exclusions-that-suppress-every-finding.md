---
'@nielspeter/eess': major
'@nielspeter/eess-ts': major
'@nielspeter/eess-md': major
'@nielspeter/eess-mermaid': major
'@nielspeter/eess-gherkin': major
'@nielspeter/eess-crossvalidate': major
---

**Breaking:** a rule whose `.excluding()` suppresses every violation it found now fails, with an
unsuppressable configuration finding, unless the rule declares it with the new
`.expectAllExcluded()` (bug 0233). Before, such a rule passed and said nothing, and a catch-all
exclusion (`.excluding(/.+/)`) passed whatever the code did. Every builder of the family has the
declaration (`TerminalBuilder` in `@nielspeter/eess`, and eess-ts's builders), so the change reaches
eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate rules too.

```text
this rule found 2 violation(s) and its .excluding() suppressed every one of them, so its pass
reports nothing it found; an exclusion that matches everything would keep it passing whatever the
code does. If each excluded finding is an exception you accept, declare it with
.expectAllExcluded(); otherwise narrow the exclusions to the findings you mean to accept.
```

What to do: on an allow-list rule (`modules(p)….should().notContain(…).excluding('the one file
allowed to')`) whose every current finding is an accepted exception, add `.expectAllExcluded()`
after `.excluding(…)`; a finding no exclusion matches still fails the rule. A rule that finds
nothing, or whose exclusions leave a finding, is not affected. `silent()` does not stand in for
the declaration.
