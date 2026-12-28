---
'@nielspeter/eess-ts': patch
'@nielspeter/eess-crossvalidate': patch
---

The guide shows how to hold a site to its backend's API contract: a rule file to copy, which says that every call the site makes through its client object is an operation the backend's `openapi.json` lists. A path or a method that is not there is a finding with its file and line, and so are a path the rule cannot read and a use of the client it cannot follow (`const { get } = api`, `api[method](path)`). The backend is never read, so it can be in any language. Both READMEs link it. It is written with what the packages already have (`calls().select()`, `correspondence()` and `defineCondition()`); their code is unchanged.
