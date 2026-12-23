---
'@nielspeter/eess-binding': none
---

eess-py: a name that other code sets on a module counts where any order of the source roots gives that module, and not only where
each does (bug 0973). An import that takes such a name was read as the module's, and is not known now.
