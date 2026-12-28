# Bug 1112: a `row` function that answers no list passes every row

## Status

- **State:** Draft. Reproduced on the released packages, in Python (eess-md 1.0.6, `eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12) and in Node (`@nielspeter/eess-md` 1.0.6 from npm, Node 24), on an invented corpus; the cause read at the release's sources. No red test written.
- **Severity:** High — **false green**, in released code, in both hosts. A `row` function of `haveTableRowsSatisfying` that answers `False`, `True`, `None`, a text or a dict of a faulty row gives a rule that examines its documents, finds nothing and passes, with no word. An author who guesses that `row` answers a bool, as the test of `each()` does, has a rule that can never fail. Graded as [bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) was, which is this shape in eess-crossvalidate. What lowers the reach and not the grade: in TypeScript the parameter's type is `(row) => string[]`, so a typed rule file is told by its compiler; a rule file in JavaScript or Python is not.
- **Origin:** self-found · found beside [bug 1111](./1111-have-table-rows-satisfying-with-a-row-function-is-refused-past-sixteen-rows.md) by this repository's own agent while it answered a second Python adopter's question, 2026-12-28; reproduced here on an invented corpus
- **Reported:** 2026-12-28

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
is as it should be" (`packages/md/python/src/eess_md/_builder.py:2050`). Nothing holds an answer to it.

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

`TableRows::problems` reads the host's answer for a row as its list of faults where it is a list, and as no fault
where it is anything else (`native/crates/eess-md-native/src/docs_rule.rs:327`, and the arm `_ => Vec::new()` at
`native/crates/eess-md-native/src/docs_rule.rs:331`). A member of the list that is no text is written out
(`native/crates/eess-md-native/src/docs_rule.rs:329`). The place declares no kind of answer to the host, so neither
host's runtime can refuse one.

It is the family's known shape: an answer of another kind than a place takes read as the quiet answer.
[Bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) closed it for two functions of
eess-crossvalidate, and [bug 1076](./fixed/1076-the-kernel-reads-a-match-that-is-not-true-as-no-match.md) and
[bug 1077](./fixed/1077-a-relation-of-another-kind-passes-in-typescript.md) for the kernel's `match` and for a
relation's function, each by a refusal by name. This place was not among them.

## Fix

Not built; the direction is theirs: `row` answers a list of texts, or the rule is refused by name, with what the
function answered and what the place takes, in both hosts. Whether `None` is "no fault" is decided with it, and said
in the docstring either way; today the docstring says `[]`.

## Verification

- [ ] Red test written first, through `docs(c).should().satisfy(haveTableRowsSatisfying(…))` in each host: a `row` that answers `False` of a faulty row does not pass; red today.
- [ ] The same for `True`, `None`, a text, a dict and, in Node, a number; a list that holds a member that is no text is refused too.
- [ ] A sabotage row for the branch that refuses.
- [ ] The other places where eess-md reads a caller's answer are read once for the same arm, and what is found is recorded, not built here.

Deferred: none
