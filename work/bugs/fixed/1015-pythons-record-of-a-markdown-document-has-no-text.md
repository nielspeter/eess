# Bug 1015: Python's record of a Markdown document has no text, sections, tables or code blocks

## Status

- **State:** Fixed — 2026-12-25, on the branch `eess-py-hosts`, for task 83 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Severity:** Low. No verdict is wrong: a function that reads `document.text` is refused by name (`author-function-raised`, an `AttributeError`), and a type checker refuses it as it is written.
- **Origin:** self-found · building task 83 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-25 · **Fixed:** 2026-12-25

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

The coordinator's decision (2026-12-25): the document is handed whole, as plain data, and never as a record that asks when it is
read. `text`, `sections`, `tables` and `codeBlocks` are fields of the description again (`READ_BY_TYPESCRIPT` names none of them),
and Python's `MdDocument` has them. The engine names a document by its path; where a function is handed one, Python asks the engine
for what it read of it (`read`: its `text` and its `model`, by the corpus's ticket) and builds the record. It asks once for each
document of a corpus, which is what it was when it was made, and only where a function is handed a document or an element of one:
a rule without a function reads nothing.

**Measured** on this repository's own documents (`work/**`, `adr/**`, `docs/**`: 972 documents, 11.7 MB of text and 2.4 MB of
sections, tables and code blocks): a rule over documents with no function is judged in 2 ms; the first with a function in 0.19 s;
each one after it in 17 ms. A rule over the 10,295 links with a function that reads `link.doc` takes 0.5 s (17 ms without one).
The texts stay in Python's memory while the corpus does.

## Verification

- [x] `test_a_function_reads_a_documents_text_sections_tables_and_code_blocks` in `packages/md/python/tests/test_md_functions.py`: a condition fails by each of the four, over a corpus of texts, and a link's document is the same record.
- [x] `test_a_rule_without_a_function_reads_no_document_and_one_with_reads_each_once`, in the same file.
- [x] The fields are held to what the engine answers (`test_every_field_the_description_says_is_sent_and_nothing_is_sent_that_it_does_not_say`).
- [x] The same predicate from TypeScript and from Python over one folder, by hand: what it reads of each document (the length of its text, its sections, tables and code blocks with their lines), the finding, its file and `examined` are the same bytes.
