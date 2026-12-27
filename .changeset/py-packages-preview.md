---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess's native engines become the Python distribution `eess-binding` (plan 0686, tasks 46 and 47): a
maturin mixed project whose loader, `eess_binding`, wraps the extension `eess_binding._native`, one
abi3 wheel per platform the release ships, and a `py3-none-any` wheel holding the loader alone, which
refuses every request by `no-binary-for-this-platform`, naming the platform found and the platforms
the release ships. Both say the binding package's version, and so does the library's `version()`.
eess-py's package starts under `packages/py` (tasks 48 and 49): a private manifest for the release
tools, and the reader of what only the interpreter knows, which a rule's request carries (ADR-026
clause 1).
Nothing is published: the Node library each platform package ships is unchanged, and
neither distribution goes to PyPI before the plan is done.
