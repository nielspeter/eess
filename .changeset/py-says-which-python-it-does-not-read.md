---
'eess-py': minor
'@nielspeter/eess-binding': minor
---

**A finding that goes quiet: a glob of `ignore` may match only Python that eess-py does not read** (bug 0931): notebooks, Cython sources (`.pyx`), `.pyw` files, and scripts with no suffix whose first line names Python. `ignore=["nb/**"]` over a folder of notebooks failed every rule with "matches no file, so it leaves nothing out"; now it is taken, and the run says how many files it left out. No waiver held that finding back, so if your rules pass today you have no such glob. If one of them fails with those words, read the first line under the summary after the upgrade: it names each `ignore` glob with its count.

**eess-py names the Python it does not read.** It reads `.py` files alone, and nothing said so. A rule passed over a notebook, a Cython source (`.pyx`), a `.pyw` file and a script with no suffix whose first line names Python, such as `bin/run` with `#!/usr/bin/env python3`. The first note of a run names them now, and `left_out` lists each:

```
read 412 Python files under `.`; not read, for eess-py reads only `.py` files: 2 notebooks (`docs/a.ipynb`, `docs/b.ipynb`), 1 script whose first line names Python (`bin/run`)
```

They are still not judged. To have one judged, give it a name that ends in `.py`, or keep its code in a module that it imports. Of 314 real projects 79 have such a file. In the others the note is as it was. A file with no suffix that cannot be read is named with them, for it may be such a script.

**A check that was green can turn red.** Who is affected: a rule whose glob matches such files and no `.py` file, and which says that something is not there, as `calls(p).that().reside_in("bin/*").and_().call("os.system").should().not_exist()` over a folder of such scripts. It passed, having read none of them. It fails now and names a file that its glob matches. If you meant `.py` files alone, end the glob in `.py`: that clears a rule of `.should().not_exist()`. In `reside_in` of another rule, in `do_not_reside_in` and in `files(…)` such a glob failed before and still fails: correct it or take it out.
