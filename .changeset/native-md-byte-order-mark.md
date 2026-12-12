---
'@nielspeter/eess-md': major
---

In a Markdown document that opens with a byte order mark, every offset counts the mark (bug 0669), so what eess-md reads at an offset is the node it names: an escaped `\[x]` is text, not a task box, and a link's text and the place a fix is written are the link's. Offsets were one character early in such a document. A column on line 1 still does not count the mark.
