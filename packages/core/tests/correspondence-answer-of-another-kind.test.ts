import { describe, expect, it } from 'vitest'
import { correspondence, type CollectResult, type Selection } from '../src/index.js'

// Bugs 1076 and 1077: what a function of the caller's answers in a correspondence is of the kind its
// place takes, or the rule is refused by name. Read as "nothing", an answer of another kind passed
// the element over: a relation function that answered a text, or `null`, found nothing and examined
// one element, where stock eess 8595143 reported the relation or threw.
const side = (label: string, names: readonly string[] = ['a']): Selection<string> => ({
  elements: names,
  label,
  identify: (name) => ({ name }),
})

// The answers here are ones TypeScript's types forbid, so each function is typed loosely on purpose:
// that is how a rule file in JavaScript, or one whose answer comes from untyped data, reaches them.
/** A function with the type `T` that answers `value`, whatever its kind. */
function answering<T>(value: unknown): () => T
function answering(value: unknown): () => unknown {
  return () => value
}

/** A relation function of the left side that answers `answer`, whatever its type says. */
const related = (answer: unknown): CollectResult => {
  const left = answering<readonly string[]>(answer)
  return correspondence({ left: side('L'), right: side('R') })
    .should()
    .preserveRelations({ left, right: () => [] })
    .rule({ id: 'demo/related' })
    .violations()
}

const refusal = (run: () => unknown): string => {
  try {
    run()
  } catch (error) {
    return error instanceof Error ? error.message : String(error)
  }
  return 'it was judged'
}

describe('a relation function that answers another kind than a list of texts (bug 1077)', () => {
  it('CONTROL: a list of texts is compared, and an empty list is an element related to nothing', () => {
    const found = related(['x'])
    expect(found.map((v) => v.message)).toEqual([
      'L "a" relates to "x" but its R counterpart does not',
    ])
    expect(found.examined).toBe(1)
    const none = related([])
    expect([none.length, none.examined]).toEqual([0, 1])
  })

  it.each([
    ['a text', 'x', 'the text "x"'],
    ['an empty text', '', 'the text ""'],
    ['null', null, 'null'],
    ['undefined', undefined, 'null'],
    ['a number', 5, 'the number 5'],
    ['false', false, 'false'],
    ['true', true, 'true'],
    ['an object', { 0: 'x', length: 1 }, 'an object'],
    ['a set', new Set(['x']), 'an object'],
  ])('%s is refused by name, never read as no relation', (_, answer, said) => {
    const message = refusal(() => related(answer))
    expect(message).toContain('eess-native declined rule "demo/related" (value-not-data)')
    expect(message).toContain(`relations that are not a list: ${said}`)
  })

  it.each([
    ['a number among them', ['x', 5], '5'],
    ['a hole among them', ['x', undefined], 'null'],
    ['a list among them', [['x']], '["x"]'],
  ])('a list with %s is refused by name', (_, answer, said) => {
    const message = refusal(() => related(answer))
    expect(message).toContain('(value-not-data)')
    expect(message).toContain(`a relation that is not a string: ${said}`)
  })

  it.each([
    ['a text', 'x'],
    ['null', null],
  ])('the right side answering %s is refused as the left is, and is no finding', (_, answer) => {
    // Stock took a text for the one relation and passed; read as nothing here, it was a finding
    // of a relation the right side has.
    const right = answering<readonly string[]>(answer)
    for (const left of [['x'], []]) {
      const message = refusal(() =>
        correspondence({ left: side('L'), right: side('R') })
          .should()
          .preserveRelations({ left: () => left, right })
          .violations(),
      )
      expect(message).toContain('(value-not-data): relations that are not a list: ')
    }
  })
})

describe('the other functions of a correspondence (bugs 1076 and 1077)', () => {
  /** A `matchBy` that answers `answer` of every pair, whatever its type says. */
  const matched = (answer: unknown): CollectResult => {
    const matchBy = answering<boolean>(answer)
    return correspondence({ left: side('L'), right: side('R'), matchBy })
      .should()
      .preserveRelations({ left: () => ['x'], right: () => [] })
      .violations()
  }

  it('a match that is an answer is read by its truth, as stock reads it', () => {
    for (const truthy of [true, 'yes', 1, {}]) expect(matched(truthy)).toHaveLength(1)
    for (const falsy of [false, '', 0, Number.NaN]) {
      const none = matched(falsy)
      expect([none.length, none.examined]).toEqual([0, 0])
    }
  })

  it.each([
    ['undefined, as a function does that ends without a return', undefined],
    ['null', null],
  ])('a match that is no answer (%s) is refused, and is never no match', (_, nothing) => {
    // Read as "no match", a rule of relations alone compared nothing and passed, declared empty: a
    // pass made from no evidence. A falsy value is an answer; nothing is none. Stock read both alike.
    const message = refusal(() => matched(nothing))
    expect(message).toContain('(value-not-data): a match that is neither true nor false: null.')
    expect(message).toContain('`matchBy` answers true or false of each pair')
  })

  it('one pair left unanswered among answered ones refuses the rule', () => {
    const matchBy = (left: string, right: string): boolean => {
      const answers = new Map<string, boolean>([['a-a', true]])
      return answering<boolean>(answers.get(`${left}-${right}`))()
    }
    const message = refusal(() =>
      correspondence({ left: side('L', ['a', 'b']), right: side('R'), matchBy })
        .should()
        .beComplete()
        .violations(),
    )
    expect(message).toContain('(value-not-data): a match that is neither true nor false: null.')
  })

  it('a key that is no text is refused by a reason that says what is wrong', () => {
    const keyBy = answering<string>(null)
    const message = refusal(() =>
      correspondence({ left: side('L'), right: side('R'), keyBy })
        .should()
        .beComplete()
        .violations(),
    )
    expect(message).toContain('(value-not-data): a key that is not a string: null')
  })
})
