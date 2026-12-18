---
'@nielspeter/eess-binding': none
---

eess-py's engine crate settles what a name is from the names that a rule asks for (plan 0686, task 93): `notCall`,
`notRead`, `haveDecorator`, `catchBroadly` and what imports a module by name follow a name as far as the source does, with no
bound. A package that takes a name from its own module is found, a module that nobody finds is a cause through a
re-export too, and a name that is one of two that a rule asks for is a finding. No library links the crate yet, so the
library each platform package ships is unchanged.
