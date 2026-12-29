import { describe, it, expect } from 'vitest'
import { corpusFromText, docs, haveTableRowsSatisfying, type MdRow } from '../src/index.js'

/**
 * `haveTableRowsSatisfying({ columns, row })` with a `row` of the caller's own (bugs 1111 and 1112):
 * it judges however many rows the tables hold, and a `row` that answers anything but a list of texts
 * refuses the rule by name; it never passes the row.
 */

const COLUMNS = { item: /^Item$/, grade: /^Grade$/ }

/** A note with a table of `rows` rows under "Grades": the row at 1 holds the grade 9, any other a grade from 1 to 5. */
const note = (n: number, rows: number): string =>
  `# Note ${n}\n\n## Grades\n\n| Item | Grade |\n| --- | --- |\n` +
  Array.from(
    { length: rows },
    (_, at) => `| item ${n}.${at} | ${at === 1 ? 9 : 1 + (at % 5)} |\n`,
  ).join('')

const notes = (count: number, rows: number) =>
  corpusFromText(
    Object.fromEntries(
      Array.from({ length: count }, (_, i) => [
        `notes/${String(i + 1).padStart(3, '0')}.md`,
        note(i + 1, rows),
      ]),
    ),
  )

/** What a `row` written as documented answers: a text for a grade that is none of 1 to 5. */
const faults = (r: MdRow): string[] =>
  '12345'.includes(r.get('grade')) ? [] : [`grade ${r.get('grade')}`]

const judged = (count: number, rows: number, row: (r: MdRow) => string[]) =>
  docs(notes(count, rows))
    .should()
    .satisfy(haveTableRowsSatisfying({ columns: COLUMNS, row, section: 'Grades' }))

// The answers below are ones TypeScript's types forbid, so the function is typed loosely on purpose:
// that is how a rule file in JavaScript, or one whose answer comes from untyped data, reaches them.
/** A `row` that answers `answer` whatever the row, and whatever its type says. */
function answering(answer: unknown): (r: MdRow) => string[]
function answering(answer: unknown): (r: MdRow) => unknown {
  return () => answer
}

describe('a `row` function is asked of every row (bug 1111)', () => {
  it.each([
    [16, 1, 0],
    [17, 1, 0],
    [1, 16, 1],
    [1, 17, 1],
    [8, 2, 8],
    [9, 2, 9],
    [40, 10, 40],
  ])('%i notes of %i rows are judged', (count, rows, found) => {
    const asked: string[] = []
    const violations = judged(count, rows, (r) => {
      asked.push(`${r.doc.relPath}#${r.rowIndex}`)
      return faults(r)
    }).violations()
    expect(violations.examined).toBe(count)
    expect(violations.map((v) => v.message)).toEqual(Array.from({ length: found }, () => 'grade 9'))
    // Each row once, in the documents' order and then the rows'.
    expect(asked).toEqual(
      Array.from({ length: count * rows }, (_, at) => {
        const note = String(Math.floor(at / rows) + 1).padStart(3, '0')
        return `notes/${note}.md#${at % rows}`
      }),
    )
  })

  it('a finding past the sixteenth row names its row', () => {
    const violations = judged(1, 20, (r) =>
      r.rowIndex === 18 ? ['the nineteenth'] : [],
    ).violations()
    expect(violations.map((v) => [v.element, v.line, v.message])).toEqual([
      ['notes/001.md (Grades row 19)', 5, 'the nineteenth'],
    ])
  })
})

describe('a `row` that answers no list of texts refuses the rule (bug 1112)', () => {
  const TAKES =
    'It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.'

  it.each([
    ['false', false, '`false`'],
    ['true', true, '`true`'],
    ['null', null, '`null`'],
    ['a text', 'the grade is wrong', 'the text "the grade is wrong"'],
    ['an empty text', '', 'the text ""'],
    ['an object', { grade: 'wrong' }, 'an object'],
    ['a number', 1, 'the number 1'],
    ['a list that holds a number', [1], 'a list that holds the number 1'],
    ['a list that holds null', [null], 'a list that holds `null`'],
    ['a list that holds a text and null', ['a fault', null], 'a list that holds `null`'],
    ['a list that holds a list', [['a fault']], 'a list that holds a list'],
    ['a list that holds an object', [{}], 'a list that holds an object'],
  ])('%s', (_, answer, shown) => {
    const rule = judged(2, 2, answering(answer))
    const refusal = `(value-not-data): haveTableRowsSatisfying()'s \`row\` answered ${shown} for row 1 of the table in notes/001.md. ${TAKES}`
    expect(() => rule.violations()).toThrow(refusal)
    expect(() => rule.check()).toThrow(refusal)
    expect(() => rule.warn()).toThrow(refusal)
  })

  it('a function that ends without a `return`', () => {
    const rule = judged(2, 2, answering(undefined))
    expect(() => rule.violations()).toThrow(
      "(value-not-data): haveTableRowsSatisfying()'s `row` answered nothing (`undefined`) for row 1 of the table in notes/001.md.",
    )
  })

  it('what JSON cannot hold: NaN, a function, a list that holds undefined', () => {
    expect(() => judged(2, 2, answering(Number.NaN)).violations()).toThrow(
      '`row` answered a number JSON cannot hold for row 1',
    )
    expect(() =>
      judged(
        2,
        2,
        answering(() => []),
      ).violations(),
    ).toThrow('`row` answered a function or a symbol for row 1')
    expect(() => judged(2, 2, answering([undefined])).violations()).toThrow(/\(value-not-data\)/)
  })

  it('names the first row answered so, where the rows before it were answered as documented', () => {
    const rule = judged(3, 3, (r) =>
      r.doc.relPath === 'notes/002.md' && r.rowIndex === 2 ? answering(false)(r) : faults(r),
    )
    expect(() => rule.violations()).toThrow(
      '`row` answered `false` for row 3 of the table in notes/002.md.',
    )
  })

  it('an empty list is a row that is as it should be, and a list of texts its faults', () => {
    const none = judged(2, 2, () => []).violations()
    expect([none.examined, none.length]).toEqual([2, 0])
    const two = judged(2, 2, faults).violations()
    expect([two.examined, two.length]).toEqual([2, 2])
    const twice = judged(1, 2, (r) => (r.rowIndex === 1 ? ['one', 'two'] : [])).violations()
    expect(twice.map((v) => v.message)).toEqual(['one', 'two'])
  })
})

describe('a `row` that throws at one row among many', () => {
  it("ends the rule whole with the function's own error, at every door", () => {
    let asked = 0
    const rule = judged(3, 2, (r) => {
      asked += 1
      if (r.doc.relPath === 'notes/002.md' && r.rowIndex === 1)
        throw new RangeError('no grade here')
      return faults(r)
    })
    for (const door of [() => rule.violations(), () => rule.check(), () => rule.warn()]) {
      asked = 0
      // Not a finding of the rows that were judged, nor a pass of the rest: the error itself.
      expect(door).toThrow(RangeError)
      expect(door).toThrow('no grade here')
      // The four rows up to it were asked, and none after it (the door is run twice above).
      expect(asked).toBe(8)
    }
  })
})
