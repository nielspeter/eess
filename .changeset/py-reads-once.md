---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads each file of a project once and lists each folder once, however many rules and runs of
pytest judge it, and a held project is handed out again only while its files are as they were
(plan 0795; bug 0796). eess-ts's door to the disk moves into the native kernel, where eess-py reads
through it too; eess-ts's behaviour is unchanged. Nothing is published from this branch.
