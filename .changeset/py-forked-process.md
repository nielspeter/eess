---
'@nielspeter/eess-binding': none
'eess-py': none
---

A process forked from one where eess was judging or clearing, or had started its threads, is refused by name in
Python (`forked-process`), where a rule judged there waited for ever. Any other forked process judges as it did. A
function of a rule's that forks may not be left in the child, which is ended there: its own error first, with its
traceback, then a sentence, and exit code 70. What a rule raises in a worker process reaches its parent as it was
raised, where `multiprocessing.Pool` waited for ever and `ProcessPoolExecutor` said that the pool broke. Of the
libraries only where their threads are started moved; no rule is judged otherwise. Nothing is published from this
branch.
