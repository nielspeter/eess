# Bug 1015: Python's record of a Markdown document has no text, sections, tables or code blocks

## Status

- **State:** Draft
- **Severity:** Low. No verdict is wrong: a function that reads `document.text` is refused by name (`author-function-raised`, an `AttributeError`), and a type checker refuses it as it is written.
- **Origin:** self-found · building task 83 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-25

## Symptom

```python
def long(document: MdDocument) -> bool:
    return len(document.text) > 10_000        # AttributeError: 'MdDocument' object has no attribute 'text'

docs(corpus(roots=["docs/**"])).that().satisfy(define_predicate("are long", long)).should().have_title().check()
```

A document is handed to a function as `file`, `rel_path` and `frozen`. In TypeScript it also has `text`, `sections`, `tables`,
`codeBlocks` and `root`. An author who needs the text of a corpus read from a folder opens `document.file`; of a corpus made by
`corpus_from_text()` the file is not on disk, and the author has the texts they gave.

## Root cause

The engine sends a document by its path, with its file and whether it is frozen. TypeScript's runtime reads the rest from the
engine when code asks for it, by the corpus's ticket (`packages/md/src/native-documents.ts`: the parts `text` and `model`). The
description marks those five fields as TypeScript's alone (`READ_BY_TYPESCRIPT`, `scripts/api/extract.mjs`), and Python's record,
which is frozen and read whole off what was sent, has none of them.

## Fix

Not built: a decision first. Either Python's record reads them when asked, as TypeScript's does (the engine's `read` op answers
`text` and `model` by ticket and index; a record that asks the engine is no longer plain data, and is another form than eess-py's
`Function`), or every document a function is asked about is sent whole, which costs its text once for each rule that has a function.

## Verification

- [ ] A predicate that reads a document's text, its sections and its tables judges from Python as from TypeScript, over a corpus read from a folder and one made of texts.
