---
'@nielspeter/eess-binding': none
---

eess-py's engine crate judges `exceptHandlers()` with `catchBroadly` and `notBeSilent`, the type hints of
`variables()`, and `comments()` with `areTypeIgnores` and `haveAReason` (plan 0686, tasks 40 and 41). A handler is broad
by what its names name, followed as a call's is and through the tuples that are given a name, and silent where nothing it runs raises, calls or uses the exception it
caught; a variable is hinted where its scope annotates it; a type ignore says why in words of its own, and `comments()` says which comments it means, or is refused. No library links
the crate yet, so the library each platform package ships is unchanged.
