# Bug 0860: eess-py names a syntax error in its parser's words and line, not Python's

## Status

- **State:** Draft
- **Severity:** Low — the file is refused, as Python refuses it, and the finding names it; the line is another one in 6 of 100
  sources of the corpus and in 1 of 100 of CPython's own tests, and the words are seldom Python's.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 10, the parser corpus replayed against four interpreters
- **Reported:** 2026-12-22

## Symptom

```python
print((1 + 2)
x = 3
```

CPython says `'(' was never closed` on line 1, on every version. eess-py says ``Expected `,`, found identifier`` on line 2.

Of the 565 sources of the corpus (`native/conformance/cases/py-parse/ruff`) both refuse 316 on 3.12, 3.13 and 3.14, and 315 on 3.15. The line
differs in 21, 20, 20 and 19 of them, most often a bracket that is never closed, which CPython names where it opens and the parser
where the source ends. Where the line is the same, the words differ in 286 of 295, 283 of 296, 281 of 296 and 282 of 296. Of 5,363 sources
taken from CPython 3.15's tests ([spike 0861](../spikes/0861-what-eess-py-needs-to-refuse-what-each-cpython-refuses.md)), the line differs in 31 or 32 of the 2,591 or so that both refuse at the parse.

## Root cause

The error is Ruff's parser's, which recovers from an error and goes on, with a sentence for each; CPython's tokenizer counts brackets and its
grammar has rules of its own for what it words. What eess-py refuses itself (the tokenizer's limits, the forms of task 5, the escapes of task 6, what a
source's bytes are in) is in CPython's words and place, and compared so.

## Fix

Not decided. The two parts differ in worth:

- **the line** of a bracket never closed, which a reader needs, is a count of brackets over the tokens, as CPython's
  tokenizer keeps it: it covers most of the list;
- **the words** of the rest would be a copy of the invalid rules of CPython's grammar, version by version. Ruff's sentence often says
  more than `invalid syntax` does.

## Verification

- [ ] The entries of `py-parse/ruff/known-differences.json` that cite this record are gone, but those a decision keeps.
- [ ] A rule over a file with a bracket never closed names the bracket's line, on each version.

Deferred: none.
