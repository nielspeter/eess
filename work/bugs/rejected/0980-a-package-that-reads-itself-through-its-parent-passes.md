# Bug 0980: a package that reads itself through its parent passes

## Status

- **State:** Rejected — 2026-12-25, out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25): the package cannot be imported at all, whichever module is first, and code that Python cannot import is not eess-py's to judge. `be_free_of_cycles()` reads the imports that are written; it does not say whether Python gets through loading the project.
- **Severity:** High by the board's scale, for it is a false pass. Not met: of the 10,143 packages inside another package in the 314 projects of the corpus, none reads its own dotted name
  while it loads. Nobody can ship it either: the package fails the first time it is imported, whichever module is first.
- **Origin:** self-found · building [bug 0979](../fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md)
- **Reported:** 2026-12-23

## Symptom

```python
# me/__init__.py: empty
# me/sub/__init__.py
import me.sub.x

kept = me.sub.x
# me/sub/x.py: empty
```

`modules(project()).should().be_free_of_cycles()` examines the three modules and is green, before the change of [bug 0979](../fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md) and with it. Python 3.12 to 3.15 refuse `import me.sub` and
`import me.sub.x`: `AttributeError: cannot access submodule 'sub' of module 'me' (most likely due to a circular import)`. `import me` alone loads, for it runs neither.

## Root cause

The read is one of a name through an import, which [bug 0979](../fixed/0979-a-circular-import-by-a-read-of-a-package-passes.md) counts as an import of what it reads: here `me.sub`, the module
that reads. A module that imports itself is on no cycle by the rule's own decision (`leads_back`, `native/crates/eess-py-native/src/cycles.rs`), which is right of the statement: `import me.sub` in
`me/sub/__init__.py` loads. It is wrong of the read, for `me` has no `sub` before the `__init__` that reads it has run to its end.

In a function it is no defect: the package is loaded by the time the function is called. The corpus has 38 such reads, in 4 files.

## Verification

- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Red first, through `.check()`: the three files above, on Python 3.12 to 3.15.
- [x] dropped-on-purpose — code that Python cannot import is not judged (out of scope by the owner's ruling ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), amended 2026-12-25)): Green still: `import me.sub.x` in `me/sub/__init__.py` with no read, and the read in a function.
