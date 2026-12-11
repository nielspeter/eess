---
'@nielspeter/eess-md': major
---

**Breaking:** `corpus()` and `corpusFromText()` refuse a root that matches files but no Markdown document, beside a root that loads, as they refuse a root that matches no file (bug 0478). Such a root contributed nothing and nothing said so: `corpus({ roots: ['docs/**', 'adr/*.txt'] })` loaded `docs/` alone. The `ArchConfigError` names it: `corpus root 'adr/*.txt' matches files but no Markdown document`.

To migrate, correct the glob, or, where the root holds no Markdown on purpose (a code glob such as `src/**` listed beside the documents), name it in `expectEmptyRoots`: `corpus({ roots: ['docs/**', 'src/**'], expectEmptyRoots: ['src/**'] })`. The declaration expires as before: once the root loads a document, it is refused until the name is removed. A corpus whose every root loads nothing is not refused.
