---
'@nielspeter/eess-binding': none
'eess-py': none
---

The findings a command makes of a rule file (one that could not be evaluated, a builder refused by name,
a file that stopped at what it found while it loaded, findings that escaped the run's filters, a file of
no rules) are made in one place in the kernel for every host, and said in the words of the host that
wrote the rule file. What eess-ts says is unchanged, byte for byte; what `eess check` says of a Python
rule file is unchanged. Nothing eess's Node packages ask of the library changes, and nothing is published.
