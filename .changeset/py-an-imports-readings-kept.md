---
'@nielspeter/eess-binding': patch
---

eess-py works out what each import names once for a run (bug 0897). Every rule about imports or cycles worked it out
again, though the project, its environment and its runs were the same; the answer is now kept with the run and handed to
each later rule. No answer changes. A later import rule on a large project takes a quarter of the time it took, and the
run holds about 2 KB more for each import of the project.
