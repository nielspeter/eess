# Bug 1113: the Python pages and docstrings say a row is read by role, and show no rule over rows

## Status

- **State:** Draft. Each point read on 2026-12-28 in the released eess-md 1.0.6 (from PyPI, Python 3.12), in `packages/md/python/src/eess_md/_builder.py` and in `docs/python.md` and `docs/markdown.md` as they stand on `eess-py-next`.
- **Severity:** Low. Documentation: two docstrings promise what Python's row does not have, and the Python page has no example of the thing asked. No runtime effect. What the row lacks is [bug 1114](./1114-a-row-in-python-drops-the-cells-by-role-that-the-engine-sends.md).
- **Origin:** inbound · a second Python adopter's question on how to write a rule over the rows of a table in Python, 2026-12-28 (its first try read `row.cells` by a role's name); each point checked here
- **Reported:** 2026-12-28

## Symptom

1. **Two docstrings say "each named by a role of yours", and nothing in Python reads a role.** `rows()`
   (`packages/md/python/src/eess_md/_builder.py:2139`) and `have_table_rows_satisfying()`
   (`packages/md/python/src/eess_md/_builder.py:2049`) take `columns={"name": pattern("^Name$")}`. In TypeScript the
   role is what `row.get("name")` reads. A row in Python has `cells`, `row_index`, `line`, `doc` and `table`
   (`MdRow`, `packages/md/python/src/eess_md/_builder.py:338`), and no `get`. Neither docstring says so, nor what
   `cells` holds.
2. **Nothing says what `cells` is.** Its docstring is "The row's cells, trimmed." Measured: every cell of the row, in
   the table's own order, not the order of `columns` and not only the columns named. A table written
   `| Grade | Item |` with `columns={"item": …, "grade": …}` gives `cells == ("3", "tea")`. The way to a cell by its
   heading is `row.cells[row.table.header.index("Grade")]`, which no page shows.
3. **`docs/markdown.md` shows only `r.get('pkg')`** for reading a row, in each of its examples of `rows()` and
   `haveTableRowsSatisfying()`. A Python author who follows the guide writes `row.get("grade")` and is told
   `AttributeError: 'MdRow' object has no attribute 'get'`; one who follows the docstring's "role" writes
   `row.cells["grade"]` and is told `TypeError: tuple indices must be integers or slices, not str`. Both are reported
   with the rule file's line and fail the rule; neither says what to write.
4. **The "Markdown: `eess_md`" part of `docs/python.md` shows `links` and `docs` and no more** (from
   `docs/python.md:607` to the next part): no `rows()`, no function of the author's own over an element of eess-md, no
   `each()`, no `define_condition()`, no `have_table_rows_satisfying()`. The answer the adopter needed was a
   two-line example of each.

## Reproduction

Read the lines named. For 2 and 3, in a new, empty folder:

```bash
uv venv -q --python 3.12 && uv pip install -q --link-mode=copy --no-cache eess-md==1.0.6
cat > role.py <<'PY'
from eess_md import corpus_from_text, define_condition, each, pattern, rows

c = corpus_from_text({"notes/001.md": "# Note\n\n## Grades\n\n| Grade | Item |\n| --- | --- |\n| 3 | tea |\n| 9 | salt |\n"})
COLUMNS = {"item": pattern("^Item$"), "grade": pattern("^Grade$")}


def judged(read):
    seen = []

    def has_a_grade(row):
        seen.append((row.cells, [name for name in dir(row) if not name.startswith("_")]))
        return read(row) in "12345"

    try:
        found = rows(c, section="Grades", columns=COLUMNS).should().satisfy(define_condition("have a grade", each(has_a_grade, "no grade"))).violations()
        return f"{[(v.line, v.message) for v in found]}; a row holds {seen[0]}"
    except Exception as error:
        return f"{type(error).__name__}: {str(error).split(' (at ')[0]}"


print(judged(lambda row: row.cells[row.table.header.index("Grade")]))
print(judged(lambda row: row.get("grade")))
print(judged(lambda row: row.cells["grade"]))
PY
.venv/bin/python role.py
```

## Root cause

The docstrings are generated from the description, whose words were written for TypeScript, where the role is read
by `get`; the description marks `get` as TypeScript's alone (`native/api/eess-md.json:6516`) and the words beside it
were not changed for a host without it. The Python page's Markdown part was written before a caller's function over
eess-md's elements was offered in Python.

## Fix

Not written. Where Python keeps no `get`
([bug 1114](./1114-a-row-in-python-drops-the-cells-by-role-that-the-engine-sends.md) decides that): the two docstrings
and `cells`'s own say what a row holds and how a cell is found by its heading. Either way: `docs/python.md` gains an
example of `rows()` with `each()`, and of `have_table_rows_satisfying()`, each reading a cell; `docs/markdown.md` says
beside `r.get('pkg')` how Python writes it.

## Verification

- [ ] The docstrings of `rows()`, `have_table_rows_satisfying()` and `MdRow.cells` say what Python's row holds, by the description they are generated from.
- [ ] `docs/python.md` shows a rule over rows with a function of the author's own, and the example is run by the docs tests.
- [ ] `docs/markdown.md` says how a row is read in Python.

Deferred: none
