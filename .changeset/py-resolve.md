---
'@nielspeter/eess-binding': none
---

eess-py's engine crate resolves imports (plan 0686, tasks 24 and 25): which module each import
names, as importlib's built-in, frozen and path finders find it over the roots and the
interpreter's `sys.path`, running nothing; a standard-library module no folder holds is known by
its name. No library links the crate yet, so the library each platform package ships is unchanged.
