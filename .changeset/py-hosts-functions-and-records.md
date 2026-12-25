---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'@nielspeter/eess-gherkin': none
'@nielspeter/eess-mermaid': none
'@nielspeter/eess-crossvalidate': none
'eess-py': none
---

Python's builders of eess-md, eess-gherkin and eess-mermaid judge a predicate, a condition and a plain function that the rule's
author wrote (plan 0686, tasks 83 and 85 to 88, 115 and 118): each is handed a frozen record of the element, generated from the
dialect's description, whose `elements` the extractor reads from the TypeScript interfaces; what a function answers that is no
answer refuses the rule by name. A Markdown document is handed whole: its text, sections, tables and code blocks. `from eess_md import *` is typed, and four refusals say what to write. Nothing changes for
TypeScript, and nothing is published from this branch.
