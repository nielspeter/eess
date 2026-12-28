# Bug 1112: a `row` function that answers no list passes every row

## Status

- **State:** Fixed — 2026-12-28, on `fix-eess-md-row-function`, with [bug 1111](./1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md): a `row` that answers anything but a list of texts refuses the rule by name (`value-not-data`), in the engine, so in both hosts. Before that: Draft, reproduced on the released packages, in Python (eess-md 1.0.6, `eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12) and in Node (`@nielspeter/eess-md` 1.0.6 from npm, Node 24), on an invented corpus; the cause read at the release's sources.
- **Severity:** High — **false green**, in released code, in both hosts. A `row` function of `haveTableRowsSatisfying` that answers `False`, `True`, `None`, a text or a dict of a faulty row gives a rule that examines its documents, finds nothing and passes, with no word. An author who guesses that `row` answers a bool, as the test of `each()` does, has a rule that can never fail. Graded as [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) was, which is this shape in eess-crossvalidate. What lowers the reach and not the grade: in TypeScript the parameter's type is `(row) => string[]`, so a typed rule file is told by its compiler; a rule file in JavaScript or Python is not.
- **Origin:** self-found · found beside [bug 1111](./1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md) by this repository's own agent while it answered a second Python adopter's question, 2026-12-28; reproduced here on an invented corpus
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

## Symptom

Two notes, each with a table of two rows under "Grades"; the second row of each holds the grade 9, which a `row`
function written as documented reports. What `row` answers, and what the rule then says:

| `row` answers                    | Python                                      | Node                        |
| -------------------------------- | ------------------------------------------- | --------------------------- |
| a list of texts (as documented)  | examined 2, 2 found                         | examined 2, 2 found         |
| `False` / `false`                | **examined 2, 0 found**                     | **examined 2, 0 found**     |
| `True` / `true`                  | **examined 2, 0 found**                     | **examined 2, 0 found**     |
| `None` / `null`                  | **examined 2, 0 found**                     | **examined 2, 0 found**     |
| a text, `"the grade is wrong"`   | **examined 2, 0 found**                     | **examined 2, 0 found**     |
| a dict, `{"grade": "wrong"}`     | **examined 2, 0 found**                     | **examined 2, 0 found**     |
| an empty tuple `()`              | examined 2, 0 found (a list of none: right) | not run                     |
| a number, `1`                    | refused: `author-function-answered-no-data` | **examined 2, 0 found**     |
| a list holding a number, `[1]`   | refused: `author-function-answered-no-data` | 4 found, each saying "1"    |
| a list holding nothing, `[None]` | 4 found, each saying "null"                 | 4 found, each saying "null" |

The eleven cells in bold are passes over two faulty rows. Python refuses a number because its runtime takes no number
as data anywhere; that is another check, and it does not ask what this place takes. A list that holds something that
is no text is not a pass: it is a finding whose message is that thing written out.

The docstring says what is expected: "`row`: What is wrong with a row, a text for each fault, and `[]` for a row that
is as it should be" (`have_table_rows_satisfying` in `packages/md/python/src/eess_md/_builder.py`, as it stood). Nothing holds an answer to it.

## Reproduction

In a new, empty folder, both hosts:

```bash
uv venv -q --python 3.12 && uv pip install -q --link-mode=copy --no-cache eess-md==1.0.6
cat > repro.py <<'PY'
from eess_md import corpus_from_text, docs, have_table_rows_satisfying, pattern

COLUMNS = {"item": pattern("^Item$"), "grade": pattern("^Grade$")}


def text(number, rows_each):
    body = "".join(f"| item {number}.{at} | {9 if at == 1 else 1 + at % 5} |\n" for at in range(rows_each))
    return f"# Note {number}\n\n## Grades\n\n| Item | Grade |\n| --- | --- |\n{body}"


def judged(notes, rows_each, answer="list"):
    c = corpus_from_text({f"notes/{number:03d}.md": text(number, rows_each) for number in range(1, notes + 1)})

    def row_is_wrong(row):
        if answer != "list":
            return answer
        grade = row.cells[row.table.header.index("Grade")]
        return [] if grade in "12345" else [f"grade {grade}"]

    try:
        found = docs(c).should().satisfy(have_table_rows_satisfying(columns=COLUMNS, row=row_is_wrong, section="Grades")).violations()
        return f"judged: examined {found.examined}, {len(found)} found"
    except Exception as refused:
        return f"{type(refused).__name__}: {str(refused).splitlines()[0]}"


for answer in ("list", False, True, None, "the grade is wrong", {"grade": "wrong"}, (), 1, [1], [None]):
    print(f"`row` answers {answer!r}: {judged(2, 2, answer)}")
PY
.venv/bin/python repro.py
npm init -y > /dev/null && npm install --silent --no-audit --no-fund @nielspeter/eess-md@1.0.6
cat > repro.mjs <<'JS'
import { corpusFromText, docs, haveTableRowsSatisfying } from '@nielspeter/eess-md'
const COLUMNS = { item: /^Item$/, grade: /^Grade$/ }
const text = (n, each) => `# Note ${n}\n\n## Grades\n\n| Item | Grade |\n| --- | --- |\n` + Array.from({ length: each }, (_, at) => `| item ${n}.${at} | ${at === 1 ? 9 : 1 + (at % 5)} |\n`).join('')
function judged(notes, each, answer) {
  const c = corpusFromText(Object.fromEntries(Array.from({ length: notes }, (_, i) => [`notes/${String(i + 1).padStart(3, '0')}.md`, text(i + 1, each)])))
  const row = (r) => (answer !== 'list' ? answer : '12345'.includes(r.get('grade')) ? [] : [`grade ${r.get('grade')}`])
  try {
    const v = docs(c).should().satisfy(haveTableRowsSatisfying({ columns: COLUMNS, row, section: 'Grades' })).violations()
    return `judged: examined ${v.examined}, ${v.length} found`
  } catch (e) { return `${e.constructor.name}: ${String(e.message).split('\n')[0]}` }
}
for (const answer of ['list', false, true, null, 'the grade is wrong', { grade: 'wrong' }, 1, [1], [null]]) console.log(`row answers ${JSON.stringify(answer)}: ${judged(2, 2, answer)}`)
JS
node repro.mjs
```

## Root cause

`TableRows::problems` (`native/crates/eess-md-native/src/docs_rule.rs`) read the host's answer for a row as its list
of faults where it was a list, and as no fault where it was anything else (the arm `_ => Vec::new()`). A member of
the list that was no text was written out as JSON writes it. The place declared no kind of answer to the host, so
neither host's runtime could refuse one.

It is the family's known shape: an answer of another kind than a place takes read as the quiet answer.
[Bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) closed it for two functions of
eess-crossvalidate, and [bug 1076](./1076-the-kernel-reads-a-match-that-is-not-true-as-no-match.md) and
[bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md) for the kernel's `match` and for a
relation's function, each by a refusal by name. This place was not among them.

## Fix

- **The engine decides, since it knows what the place takes** (`faults` in
  `native/crates/eess-md-native/src/docs_rule.rs`). `row` answers a list of texts, an empty one for a row that is as it
  should be. An answer that is no list, and a list with a member that is no text, refuses the rule; the refusal names
  the step as the rule's host writes it, what the function answered in that host's words (`host::shown`), the row and
  its document, and what the function answers:

  ```
  eess-native declined rule "…" (value-not-data): have_table_rows_satisfying()'s `row` answered `False` for row 1 of the table in notes/001.md. It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.
  ```

  The first row so answered, in the documents' order, is the one named. The refusal is thrown by `check()`, `warn()`
  and `violations()` alike; no receipt is made.

- **By a reason that was there**: `value-not-data`, as [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md),
  [bug 1076](./1076-the-kernel-reads-a-match-that-is-not-true-as-no-match.md) and
  [bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md) took it. Both hosts already read the reason
  off a refusal that opens with it (`decline` in `packages/core/src/native-seam.ts`, `judged` in
  `packages/core/python/src/eess/_engine.py`), so no host changed.
- **By the mechanism that was there**: the reading notes that it ends declined (`Outcome::Decline`, as a cause the
  engine cannot carry does), and the judgement is the refusal once nothing more is wanted of the host. Nothing new
  was built but the function that reads the answer and the one that shows it.
- **`None` is not "no fault".** Decided here, as the record asked: `None` is what a function answers that ends
  without a `return`, which is the likeliest way to have judged nothing, and stock threw for it. The docstring says
  so now: "Any other answer (`None`, `False`, a text) refuses the rule."

### What was decided, answer by answer

Stock eess 8595143, run (`haveTableRowsSatisfying` calls `opts.row(row).map(…)`); 1.0.6 as the Symptom has it.

| `row` answers                                         | stock 8595143                              | 1.0.6                        | now                     |
| ----------------------------------------------------- | ------------------------------------------ | ---------------------------- | ----------------------- |
| a list of texts                                       | a finding for each                         | the same                     | the same                |
| `[]`                                                  | no finding                                 | the same                     | the same                |
| `false`, `true`, a number, a text, `''`, an object    | `TypeError`: `….map is not a function`     | **no finding**               | refused                 |
| `null`, `undefined`                                   | `TypeError`: `Cannot read properties of …` | **no finding**               | refused                 |
| a `Set` of texts                                      | `TypeError`: `….map is not a function`     | **no finding** (an object)   | refused: "an object"    |
| a list that holds no text: `[1]`, `[null]`, `[['a']]` | a finding whose message is that value      | a finding, the value as text | **refused**, on purpose |
| Python: a tuple of texts                              | (no Python)                                | a finding for each           | the same                |
| Python: a number, a list that holds a number          | (no Python)                                | refused by the host          | the same, by the host   |

One row differs from stock on purpose and none turns a run that stock passed into a refusal: a list that holds a
member that is no text was a finding in stock and in 1.0.6 (both fail the run), and is a refusal now, because the
finding's message came from writing the value out (`1`, `null`), which names nothing the author wrote. No recorded
case holds a `row` that answers another kind (the recorded calls are `adrEnforcement`'s own two functions, which
answer lists of texts), so no recorded answer moves and no `decided.json` is written: this table is the decision.

### Left as it is

- **Python's own check of a number.** Python's host takes no number as data in any place, and refuses before the
  engine is answered, by `author-function-answered-no-data`:

  ```
  the function (`row_is_wrong`) answered 1 (int), which is no data that a rule takes there, so the rule judged nothing. Have it answer what its place in the rule takes: a text, True or False, None, or a list or a dict of those.
  ```

  It is kept: it names the function. Its last sentence is the host's general one and does not know this place,
  where True, False and None are not taken; an author who follows it to one of those meets the engine's refusal,
  which says what `row` answers. The same words would need eess-md's Python host to say what each function's place
  takes, as eess-crossvalidate's does (`Reader.takes`); not built here.

- **The other places where eess-md reads a caller's answer**, read once for the same arm:
  an anchor rule's `ids` and `aliases` and a field's `split`. `ids` answering no list is a pass, measured:
  [bug 1122](../1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md). A field's `value`, a
  `normalize` and a key of `beUniqueBy` take what they are given as a value and have no quiet arm.

## Verification

- [x] Red test written first, through `docs(c).should().satisfy(haveTableRowsSatisfying(…))` in each host:
      `packages/md/tests/a-row-function.test.ts` (20 of its 24 tests red on the engine as it was, for this bug and
      [bug 1111](./1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md) together) and
      `packages/md/python/tests/test_md_functions.py` (17 of its 24 new tests red).
- [x] The same for `True`, `None`, a text, a dict and, in Node, a number, `undefined`, `NaN` and a function; a list
      that holds a member that is no text is refused too.
- [x] The engine's own tests (`native/crates/eess-md-native/src/host/tests_row_function.rs`) and the seam's
      (`native/crates/eess-seam/tests/seam/row_function.rs`), in TypeScript's words and in Python's.
- [x] The branch that refuses, broken in place once (the old arm again): red, in the engine's tests and in both
      hosts'. eess-md's engine has no matrix of planted faults for its own branches (its mutants are those of eess's
      non-vacuity rows over eess-md's examples).
- [x] The other places where eess-md reads a caller's answer are read once for the same arm, and what is found is
      recorded, not built here: [bug 1122](../1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md).
- [x] The recorded cases of eess-md and the seam do not move.

Deferred: none
