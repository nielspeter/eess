# Bug 0931: what is Python and no `.py` file is neither read nor said to be left out

## Status

- **State:** Draft
- **Severity:** Medium — a rule is green over code it did not read, and the run's note of what was left out does not name it.
- **Origin:** self-found · the adopter's review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23
- **Scope:** eess-py, the walk (`project.rs`) and its note (`judge/rests.rs`).

## Symptom

`app/` with `a.py`, `fast.pyx`, `gui.pyw`, a notebook, and a script `run` whose first line is `#!/usr/bin/env python3`; each but `a.py`
imports `socket`. Measured on 2026-12-23: `modules(p).should().not_import(modules_named("socket"))` passes, `left_out` is empty, and the
run says "read 1 Python file under `…`". Python runs each of them (`.pyx` once compiled). No page of eess-py's says that only `.py` is
read.

## Root cause

The walk keeps `.py` files, and counts only those in what it leaves out.

## Fix

Not designed. That they are said is little: the walk sees every name, so what bears a Python suffix (`.pyw`, `.pyx`, `.ipynb`) is known
at no cost, and a file of no suffix costs the read of its first line. To judge a `.pyw` file as a `.py` one is a decision about what a
module is, for nothing imports it. A `.pyi` file is a stub, and is to be decided with them.

## Verification

- [ ] Red test written first: the run's note names what is there of each kind, and says nothing where there is none.
