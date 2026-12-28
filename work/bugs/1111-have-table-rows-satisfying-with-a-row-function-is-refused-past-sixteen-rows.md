# Bug 1111: `haveTableRowsSatisfying` with a `row` function is refused past sixteen rows

## Status

- **State:** Draft. Reproduced on the released packages, in Python (eess-md 1.0.6, `eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12) and in Node (`@nielspeter/eess-md` 1.0.6 from npm, Node 24), on an invented corpus. The cause is read from the code and not proven by a changed build.
- **Severity:** Medium. A false red, and a missing capability: it fails closed (a refusal, which fails the run), so nothing passes by it. The building block the guide names for "each row of this table" judges a corpus whose tables hold 16 rows between them and refuses one that holds 17, and the refusal names neither the cause nor what to write instead.
- **Origin:** inbound · a second Python adopter's rule over the rows of a table in nine of its records, 2026-12-28, which was refused; reproduced here on an invented corpus
- **Reported:** 2026-12-28

## Symptom

`docs(c).should().satisfy(have_table_rows_satisfying(columns=…, row=fn, section=…))`, where each note holds one table
under "Grades". How the rows are spread does not matter, nor what `fn` reads:

```
16 notes x  1 rows: judged: examined 16, 0 found
17 notes x  1 rows: Refused: eess-native declined rule "should have table rows satisfying the row validator" (rule-kind-not-ported): a hand-written function whose arguments did not settle in 16 rounds
 1 notes x 16 rows: judged: examined 1, 1 found
 1 notes x 17 rows: Refused: … did not settle in 16 rounds
 8 notes x  2 rows: judged: examined 8, 8 found
 9 notes x  2 rows: Refused: … did not settle in 16 rounds
```

Node says the same at the same counts (`NativeRefusal`, of rule "(no id)"). The function is called 16 times before
the refusal.

The words send the author the wrong way. "Arguments did not settle" reads as a fault of the function; the adopter
took it for what its function read of the row, and changed that. "rule-kind-not-ported" is the reason of a rule the
engine has not been taught, which this is not.

The same rows are judged through the other door: `rows(c, section=…, columns=…).should().satisfy(define_condition(…,
each(…)))` examined 40 rows of 20 notes, each finding at its row's line.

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


for notes, rows_each in ((16, 1), (17, 1), (1, 16), (1, 17), (8, 2), (9, 2)):
    print(f"{notes:2} notes x {rows_each:2} rows: {judged(notes, rows_each)}")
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
for (const [n, each] of [[16, 1], [17, 1], [1, 16], [1, 17], [8, 2], [9, 2]]) console.log(`${n} notes x ${each} rows: ${judged(n, each, 'list')}`)
JS
node repro.mjs
```

## Root cause

By reading.

- A rule that calls the caller's functions is read in rounds: each reading notes what it wants of the host, the host
  answers, and the rule is read again until nothing new is wanted. A round is counted
  (`native/crates/eess-md-native/src/judge.rs:276`), and past 16 the rule is declined with these words
  (`native/crates/eess-md-native/src/judge.rs:278`). The loop's own comment says what the bound is for: "a cut feeds a
  split: a few rounds", an argument that depends on an earlier answer.
- `TableRows::problems` asks the host of one row (`f.want(&view)`,
  `native/crates/eess-md-native/src/docs_rule.rs:326`). A row not yet answered marks the reading as pending, and the
  arm above it answers nothing for every later row of that reading
  (`native/crates/eess-md-native/src/docs_rule.rs:321`: "Not while this reading waits for another answer"). So each
  reading learns one new row, and a corpus of 17 rows needs 17 rounds.

A row's view depends on no answer, so nothing has to be learned a row at a time: the condition of a unique key asks
for all its documents before the reading (`prefetch`, `native/crates/eess-md-native/src/docs_rule.rs:635`).

**The 16, against [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md).** It is a bound
on an instrument, and running out is never a pass here, which is that ADR's first demand. The rest of what it asks is
not met: running out is said as a refusal under a reason that is another thing's, not as the finding of an instrument
that ran out, and it does not name what consumed the budget (17 rows, one a round). It is also met by ordinary input,
which a bound should not be.

## Fix

Not built; the direction only. Every row of a reading is asked for at once, so the rounds a rule needs do not grow
with its rows. Whatever bound stays says, when it is met, that a bound was met, how many rounds, and what was still
wanted, under a reason of its own. Until then the guide says which door judges rows without the bound.

## Verification

- [ ] Red test written first, through `docs(c).should().satisfy(haveTableRowsSatisfying(…))` in each host: 17 notes of one row are judged; red today, refused.
- [ ] A sabotage row for the branch that asks every row at once.
- [ ] A rule that does run out says so by a reason that names the bound and what was still wanted, not `rule-kind-not-ported`.
- [ ] The recorded cases of `haveTableRowsSatisfying` do not move.

Deferred: none
