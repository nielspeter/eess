---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-md': none
---

eess-md's functions called outside a rule (`resolveLink` among them) no longer pay for everything the
engine holds (bugs 0699 and 0700). After every eess-md request the engine walked every document it
keeps, in every corpus; it now walks only when a document arrived, with the same memory bound. And a
held corpus keeps its documents' index and their anchor sets for every call, as eess-md 0.19 did,
instead of building them again: a link with a `#fragment` cost up to 1.6 ms a call. Measured on 9,640
links, later passes over every link: `resolveLink` costs 29 to 30 µs a call where 1.0.0 took 91 to 96
(0.19 took 1.5 to 2.3; what remains is bug 0698's, a design question). With an unrelated 3,000-document
corpus held as well, the first pass costs 47 µs a call where it cost 331. Answers do not change.
