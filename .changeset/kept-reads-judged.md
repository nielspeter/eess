---
'@nielspeter/eess-ts': patch
'@nielspeter/eess-binding': patch
'@nielspeter/eess-crossvalidate': none
---

A rule judged on a handle that judged the same project before now sees the project as it is (bug
0720): after a file was added, deleted or edited, the next rule's selection was the first rule's read on
1.0.1, though its `getSourceFiles()` was fresh. Every read a handle keeps between requests (a rule's
project, a preset's discovery of its rules, a check run's projects, eess-crossvalidate's projects) is
handed out again only while every path it touched is as it was, checked once a request. The engine
names each answer's read by its content, and a hand-written function's `getProject().getSourceFiles()`
hands each file as the read the rule was judged on holds it: no longer one file's new text beside
another's old, and a type it reads is of that read too. A project that changes while a rule runs
is refused by name ("the project changed while the rule ran: run the rule again"), and an element a
caller kept from before a change and a later rule refuses its project and its exports ("… ask for the rule's elements
again"); 1.0.1's refusal "a file of the project changed since the engine read it" is gone. A reused
handle's later rule pays the check, about 1.7 ms on a project of 775 files.
