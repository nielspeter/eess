---
'@nielspeter/eess': patch
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

`resolveLink(link, corpus)` with the default options, on a corpus `corpus()` loaded, answers from what
the engine answered for every link of the link's document and kept with the corpus (bug 0698): after the
first call into a document a call costs about 2 µs (eess-md 1.0.0: about 95 µs; 0.19.0: about 2), flat in
the corpus's size. The engine answers a batch of documents in one request; a pass over every link asks a
few batches, however few documents hold links. Answers do not change, and each call hands out its own: an
answer read from a file outside the corpus is asked again every time, as before; other options, and a
corpus assembled by hand, are asked as before, and options the engine refuses are still refused. The
kernel's `@nielspeter/eess/internal` gains the one mechanism dialects keep such answers with
(`NativeKeptAnswers`, one method, `answer`).
