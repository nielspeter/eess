---
'@nielspeter/eess-binding': none
---

eess-py's engine crate judges `beFreeOfCycles`, `notCall` and `notRead` (plan 0686, tasks 38 and 39): import cycles over
the whole project, with or without the imports made only later, by the one reading of what an import depends on that the
import rules take; and what a call or a read names, followed through imports, assignments and the project's own
re-exports. A name that a rule asks for and that names nothing is a finding. No library links the crate yet, so the
library each platform package ships is unchanged.
