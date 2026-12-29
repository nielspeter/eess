---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

A slice or a layer whose glob is written with a folder's real name no longer passes over that folder when the glob
language reads the name as syntax. `slices(p).assignedFrom({ shop: '…', staff: 'src/app/(staff)/**' })` gave `staff` no
file, and beside a live slice nothing said so: `notDependOn('staff')`, `beFreeOfCycles()` and `respectLayerOrder(…)`
were green while `shop` imported it. `layeredArchitecture` did the same with a layer.

**A check that was green can turn red, though you changed nothing.** Who: a rule with `assignedFrom`, or
`layeredArchitecture`, where one glob is written like a folder that exists and does not match it. The finding names the
slice, the folder and what to write, and cannot be suppressed:

```
The glob of slice "staff" misses the path it is written like: "(staff)" is read as pattern syntax and not as the characters of a name, so "src/app/(staff)/**" does not name "src/app/(staff)", which exists (2 paths of that name are missed). To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string). …
```

A layer of a `crossLayer` rule gets the same finding. Where it matched no file the rule was red already, and now says
this in place of "matched 0 files"; where its glob matches some files and misses the folder it is written like, the
rule was judged without that folder, and is red now. A slice of a folder that is not there is left alone.
