---
'eess-py': none
'@nielspeter/eess-binding': none
---

`have_decorator`, `call`, `not_call` and `not_read` say a cause at each use of a name that is taken from a module of the project's
own that eess-py does not find, whatever the name is, with what to do (bug 0969). They passed over it. What a library that is not
installed gives is passed over still, as an installed one's is. Nothing is published: eess-py has no release yet.
