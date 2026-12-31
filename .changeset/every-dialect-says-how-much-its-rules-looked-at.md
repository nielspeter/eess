---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
'@nielspeter/eess-md': minor
'@nielspeter/eess-gherkin': minor
'@nielspeter/eess-mermaid': minor
'@nielspeter/eess-crossvalidate': minor
'eess-py': minor
---

**The rules of eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate say how much they looked at too**, in the lines that a run ends with and in `rules` of `--format json`. A rule over documents whose folder had been renamed, so that it found one document of 164, passed in the same words as before:

```
✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
  what each rule looked at:
    1 of 164 documents: `plans/have-a-state`
    3 of 214 rows: `plans/board-is-linked`
    ADR index row (28) and ADR file (28): `spec/adr-index`
```

- **A rule that compares two sides says how many each holds**, by the label that you gave it: `correspondence()`, `crossProject()`, `adrCitationsResolve()` and `diagramMatchesCode()`. Look at it where a rule asks one direction: that the other side has fallen to one is no finding, and here it shows. In the JSON the entry has `sides`, `[{ "label", "count" }, …]`, beside `examined`.
- **`rows()` says of how many rows there are in all tables**, for a table that has lost its heading is not in what the rule names.
- `adrEnforcement()` and `honestyAtClose()` have an entry for each of their rules, by the id that its findings have.
- **`eess-mermaid check` ends with the lines as well.** Its `--format json` writes a document for each rule that fails, and that has the rule's own entry.
- `(1 other rule does not say)` is now a rule of a builder class that you wrote.

No finding and no exit code changes. Update the eess packages together for it.
