---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py says that it cannot judge a name that comes from a module of the project that is found and not read (a source
that does not parse, or is not UTF-8), whatever the name is, by an import of it or by a `*` import; it passed over such a
name once the file was left out or the rule selected other files only. A `*` import of a module whose `__all__` lists
`__package__` sets the importing module's package, as a statement that writes it does. Nothing eess's Node packages ask
of the library changes, and nothing is published.
