---
'@nielspeter/eess-md': major
---

`CorpusOptions.ignore`'s documentation says what it does (bug 0673): an ignored path is not loaded as a document and stays in `fileIndex`, so a link into it resolves and a fragment on it is reported as not judged. The only folders never walked are the built-in ones (`node_modules`, `.git`, `dist`, `coverage`, `.output`, `.nuxt`, `.vercel`). It said the folders were never walked. The README's example no longer lists built-in folders under `ignore`.
