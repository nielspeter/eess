---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: a name that the project's code sets on a package from outside it (`pkg.util = 1`, `setattr`, its `__dict__`), or a package sets on itself by a function's `__globals__`, is what `from pkg import util` may take, in place of the package's module `util`. It was read as the module, so a rule that allowed only that passed. The finding names the file and the line that set it (bug 0850).
