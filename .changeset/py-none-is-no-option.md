---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'eess-py': none
---

In Python an option given `None` is refused where it is written, by its name, with what to write (plan 0686, task 116): in every
builder, `pattern()`, `rule()`, `check()`, `warn()` and `project()`. It was read as an option left out, so a rule whose option was
computed and lost judged something else than was written, and could pass. A function that passes an option on leaves it out of the
keywords it builds. TypeScript's packages are the same. Nothing is published from this branch.
