---
'@nielspeter/eess-ts': major
---

`smells.duplicateBodies()` no longer reports call sites of one shared helper as copies when all they share is the helper's interface (bug 0229). Where two bodies are each a single call of the same function (`{ return f(…) }`), what that function fixes for every caller is not shared vocabulary: its name, the property names of the object literals passed to it, the parameter names of the functions passed to it, the callers' own parameters they pass on, and the language's globals (`String`, `undefined`, …). Two such bodies that share nothing else are not reported. Call sites whose arguments also share other names (the same calls, the same guard) are still reported, and `minDistinctVocabulary()` is unchanged.
