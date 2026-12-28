# Bug 1114: a row in Python drops the cells by role that the engine sends

## Status

- **State:** Draft. Reproduced on eess-md 1.0.6 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12), on an invented corpus; the cause read at the release's sources.
- **Severity:** Medium. A missing capability in one host, and no false pass: `columns` names each column by a role, and a function of the author's in Python cannot read a cell by it. It must find the column again by its heading's text, which is what the roles are there to spare, and which a heading matched by a pattern does not give back.
- **Origin:** inbound · a second Python adopter's rule over the rows of a table, 2026-12-28; reproduced here on an invented corpus
- **Reported:** 2026-12-28

## Symptom

`rows(c, section="Grades", columns={"item": pattern("^Item$"), "grade": pattern("^Grade$")})`, and a function that is
handed each row. In TypeScript it reads `row.get("grade")`. In Python:

```
>>> [name for name in dir(row) if not name.startswith("_")]
['cells', 'doc', 'line', 'row_index', 'table']
>>> row.get("grade")
AttributeError: 'MdRow' object has no attribute 'get'
```

What is left is `row.cells[row.table.header.index("Grade")]`: the heading's text written a second time, beside the
pattern in `columns` that already found it. Where the pattern is not a plain word (`pattern("^(Grade|Mark)$")`, a
heading that differs by case or by a note in brackets), the function has to match the header itself, and may match
another column than the rule did.

## Reproduction

The commands of [bug 1113](./1113-the-python-pages-and-docstrings-say-a-row-is-read-by-role-and-show-no-rule-over-rows.md):
the second line they print is the `AttributeError`.

## Root cause

The engine sends the answer for each role with every row it hands a host: the view holds
`"get": { "$byRole": … }` beside the cells (`view`, `native/crates/eess-md-native/src/rows_rule.rs:161`). The
description marks the member `get` as TypeScript's alone (`native/api/eess-md.json:6516`), for it is a function and a
record in Python holds data, so the generated `MdRow` has no such field and `MdRow._of` does not read it
(`packages/md/python/src/eess_md/_builder.py:353`). The data arrives and is dropped.

**Is that a defect, by [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)?** By its clause 1 it is:
"every host writes every dialect", and "where a dialect or a host is not yet built in every combination, the plan that
builds it names each missing one, with its home." A rule over rows by role is one that Python cannot write as
TypeScript does, and no plan names it: the mark `"host": "typescript"` says that the member is left out and not where
its counterpart is. Clause 5 lists what only Node can answer and is refused by name elsewhere; a lookup in data the
engine already sent is not of that kind, and is not on its list. So it is recorded as a bug and not as a wish.

## Fix

Not built; the direction only. No new word: the member is `get(role)`, which the description already holds
(`native/api/eess-md.json:6516`) and marks as TypeScript's alone. Python's row has its twin, by the generator's own
naming, read from what the engine already sends. That closes a gap
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 names, so it needs no proposal. The
description says of a member that is one host's what the other hosts have in its place, and `check:api` asks that it
does. The other member of eess-md's description with the same mark (`root`, of a code block) is read for the same
question.

## Verification

- [ ] Red test written first: a function of a rule over `rows()` in Python reads a cell by its role through the row's `get`, with the table's columns in another order than `columns`; red today, `AttributeError`.
- [ ] The same through `have_table_rows_satisfying()`.
- [ ] A member the description marks as one host's names its counterpart, or the plan that owes it.

Deferred: none
