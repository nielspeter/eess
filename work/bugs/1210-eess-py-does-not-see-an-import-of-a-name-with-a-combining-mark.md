# Bug 1210: eess-py does not see `import_module()` of a name written with a combining mark

## Status

- **State:** Draft. Reproduced through the public door on eess-py 1.1.2. A known limit: no import of this form is in the corpus. No red test is written.
- **Severity:** Low. **A false green, in released code**, in a form met nowhere: a rule about imports passes over such a call without a word.
- **Origin:** self-found · the wide comparison of the facts, run for [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`app/café.py` is a file whose name holds `e` and U+0301, the combining acute accent, and not the one character `é` (U+00E9). `app/a.py` holds
`import_module("app.café")`, with the same two characters. CPython 3.13 imports the module.

```python
modules(project()).that().reside_in("app/a.py").should().not_import(files("app/caf*.py"))
```

passes. With the one character `é` in both places the rule finds the import, as it should.

An `import app.café` statement is not concerned: Python reads its name in the composed form (NFKC) and does not find such a file, and eess-py says
that the module is not found.

## Root cause

By reading: `is_name` (`native/crates/eess-py-native/src/resolve.rs`) takes a part of a dotted name for an identifier where each character is a letter
or a digit (`char::is_alphanumeric`). Python's rule is Unicode's `XID_Continue`, which holds the combining marks too, so
`"cafe\u0301".isidentifier()` is `True`. The text is then no module's name to `by_name` (`facts.rs`), and the call is no import.

## Where it was met

The one place in six projects and 10,405 files (`wide.py compare`): a test of Django's that shortens the text `"ou\u0308ou\u0308ou\u0308ou\u0308"`, which
imports nothing. CPython's oracle says the text could be a module's name, and the engine says it could not.

## Fix

Not built. `is_name` is to ask for `XID_Start` and `XID_Continue`, which the vendored parser's own crate (`unicode-ident`) answers.

## Verification

- [ ] Red test written first, through `check()`: the rule above.
- [ ] `wide.py compare`: the line of Django's agrees.

Deferred: none
