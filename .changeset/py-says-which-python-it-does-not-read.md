---
'eess-py': minor
'@nielspeter/eess-binding': minor
---

**eess-py names the Python it does not read** (bug 0931). It reads `.py` files alone, and nothing said so. A rule passed over a notebook, a Cython source (`.pyx`), a `.pyw` file and a script with no suffix whose first line names Python, such as `bin/run` with `#!/usr/bin/env python3`. The first note of a run names them now, and `left_out` lists each:

```
read 412 Python files under `.`; not read, for eess-py reads only `.py` files: 2 notebooks (`docs/a.ipynb`, `docs/b.ipynb`), 1 script whose first line names Python (`bin/run`)
```

They are still not judged. To have one judged, give it a name that ends in `.py`, or keep its code in a module that it imports. Of 314 real projects 79 have such a file. In the others the note is as it was.

**A glob of `ignore` may match only such files.** It was refused as one that leaves nothing out. The files it matches are named as left out by the project's `ignore`, with their count, as `.py` files are.

**A check that was green can turn red.** Who is affected: a rule whose glob matches such files and no `.py` file, and which says that something is not there, as `calls(p).that().reside_in("bin/*").and_().call("os.system").should().not_exist()` over a folder of such scripts. It passed, having read none of them. It fails now and names a file that its glob matches. If you meant `.py` files alone, end the glob in `.py`.
