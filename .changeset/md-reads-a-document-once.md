---
'@nielspeter/eess-binding': patch
---

eess-md reads a document it holds once (bug 0707). A corpus reads each document's anchors as it loads,
so the first `#fragment` link into a large document no longer parses the whole document again (a
first pass of `resolveLink` over 9,640 links: about 325 ms where it took about 425). `collectMentions`
keeps each loaded document's running text and each compiled pattern: a document asked again costs
about 70 µs a call where every call took about 1.65 ms (eess-md 0.19.0: about 60 µs). Answers do not
change.
