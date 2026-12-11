---
'@nielspeter/eess-md': major
---

**Breaking:** a section answers to the name a reader sees as well as to its name as written (bug 0681). `` ## `Context` ``, `## <a id="ctx"></a>Context` and `## Context <!-- note -->` are each the section `Context` for `haveSection`, `areNamed`, `areInSection`, `haveSubsection`, a field or a table read in a named section (`haveTable`, `matchTableRows`, `inSections`), and the ADR preset's Enforcement table: the heading's text with inline code read by its value, and raw HTML, images, breaks and footnote references left out, the reading link fragments already take. Only the name as written matched: `haveSection('Context')` reported `missing section "Context"` for a section the reader sees, and `sections(c).that().areNamed('Context').should().notExist()` examined nothing and passed.

What changes: a rule that names a section now finds the ones written with markup, so a `notExist()` rule can report a section it passed over, and a missing-section finding for such a heading goes away. A section's `name`, its `sectionPath` and every name a finding or a view carries are unchanged, still the text as written; a name written with the markup (``areNamed('`Context`')``) still matches.
