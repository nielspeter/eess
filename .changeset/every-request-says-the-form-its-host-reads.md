---
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-md': patch
'@nielspeter/eess-mermaid': patch
'@nielspeter/eess-gherkin': patch
'@nielspeter/eess-crossvalidate': patch
'eess-py': patch
---

Every request to the native engine now says which form of its answers this package reads. Nothing you see changes. It is what lets a later engine tell an older package from a newer one, and answer it in a form it reads, or refuse by name, where until now it could be misread (plan 1203).
