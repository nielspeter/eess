---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py refuses what Python refuses when it compiles a file it has parsed (plan 0686, task 7, part (b)): a `return` outside a function, an argument named
twice, `import *` in a function, `await` where nothing awaits, a name used before its `global`, a feature `__future__` does not have, and some sixty more, each a file with no facts, in
Python's words and on its line but for a few. Such a file passed before, though no Python runs it. Nothing is published from this branch.
