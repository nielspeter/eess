/**
 * ADR-021 (plan 0486): a predicate that cannot judge a subject says so. Membership is strong Kleene,
 * decided once; an undecided subject is neither selected nor dropped silently; every door that hands
 * no findings back refuses.
 */
import { describe, it, expect, expectTypeOf } from 'vitest'
import {
  RuleBuilder,
  and,
  not,
  or,
  type ArchViolation,
  type Predicate,
  type Undecided,
} from '@nielspeter/eess'
import { matchingElements } from '@nielspeter/eess/internal'

interface Item {
  readonly name: string
  readonly folder: string
  /** `'?'` is a status no predicate can read. */
  readonly status: string
}

/** A status no one can read is undecided, with one cause per item. */
const statusIs = (wanted: string): Predicate<Item> => ({
  description: `have status ${wanted}`,
  undecided: (i) =>
    i.status === '?'
      ? [
          {
            file: `${i.name}.md`,
            line: 3,
            element: `${i.name}.md:3`,
            message: `${i.name}: status cannot be read`,
          },
        ]
      : [],
  test: (i) => {
    if (i.status === '?') throw new Error('test() called on an undecided subject')
    return i.status === wanted
  },
})
const always: Predicate<Item> = { description: 'always', test: () => true }
const never: Predicate<Item> = { description: 'never', test: () => false }

class ItemRules extends RuleBuilder<Item, readonly Item[]> {
  protected getElements(): Item[] {
    return [...this.project]
  }
  beNamedA(): this {
    return this.addCondition({
      description: 'be named a',
      evaluate: (items, ctx) =>
        items
          .filter((i) => i.name !== 'a')
          .map((i) => ({
            rule: ctx.rule,
            element: i.name,
            file: `${i.name}.md`,
            line: 1,
            message: `${i.name} is not a`,
          })),
    })
  }
}

const done: Item = { name: 'done', folder: 'bugs', status: 'done' }
const open: Item = { name: 'open', folder: 'bugs', status: 'open' }
const unread: Item = { name: 'unread', folder: 'bugs', status: '?' }
const said = (vs: readonly ArchViolation[]): string[] =>
  vs.map((v) => `${v.element}: ${v.message}${v.bypassFilters === true ? ' [bypass]' : ''}`)

describe('the truth table (ADR-021 clause 2)', () => {
  const u = statusIs('done')
  it('and(): a decided false input decides false; otherwise unknown wins', () => {
    expect(and(never, u).undecided?.(unread)).toEqual([])
    expect(and(never, u).test(unread)).toBe(false)
    expect(and(always, u).undecided?.(unread)).toHaveLength(1)
  })
  it('or(): a decided true input decides true; otherwise unknown wins', () => {
    expect(or(always, u).undecided?.(unread)).toEqual([])
    expect(or(always, u).test(unread)).toBe(true)
    expect(or(never, u).undecided?.(unread)).toHaveLength(1)
  })
  it('not(): unknown stays unknown', () => {
    expect(not(u).undecided?.(unread)).toHaveLength(1)
    expect(not(u).undecided?.(done)).toEqual([])
    expect(not(u).test(done)).toBe(false)
  })
  it('a combinator over predicates that cannot be undecided declares no undecided', () => {
    expect(and(always, never).undecided).toBeUndefined()
    expect(not(never).undecided).toBeUndefined()
  })
  it('the combinator cache answers an undefined element, as any other', () => {
    const maybe: Predicate<string | undefined> = {
      description: 'is set',
      undecided: (s) =>
        s === undefined ? [{ file: 'x', line: 1, element: 'x', message: 'unset' }] : [],
      test: (s) => s !== undefined,
    }
    const both = and(maybe, { description: 'any', test: () => true })
    expect(both.undecided?.(undefined)).toHaveLength(1)
    expect(both.undecided?.('a')).toEqual([])
  })
  it("a combinator's test() refuses a subject it cannot decide, naming the cause", () => {
    expect(() => and(always, u).test(unread)).toThrow(/unread: status cannot be read/)
  })
})

describe('a rule over an undecided subject (ADR-021 clauses 3, 5, 7)', () => {
  it('reports the cause once, unsuppressable, and selects only decided subjects', () => {
    const found = new ItemRules([done, open, unread])
      .that()
      .satisfy(not(statusIs('done')))
      .should()
      .beNamedA()
      .violations()
    expect(said(found)).toEqual([
      'open: open is not a',
      'unread.md:3: unread: status cannot be read [bypass]',
    ])
    expect(found.examined).toBe(1)
  })
  it('a more specific zero-examined finding still stands beside the causes', () => {
    const found = new ItemRules([unread])
      .that()
      .satisfy(statusIs('done'))
      .should()
      .beNamedA()
      .expectNonEmpty()
      .violations()
    expect(said(found)[0]).toBe('unread.md:3: unread: status cannot be read [bypass]')
    expect(found).toHaveLength(2)
    expect(found[1]?.message).toMatch(/declared \.expectNonEmpty\(\) but examined zero units/)
  })
  it('a rule with no assertion names the causes beside its own finding', () => {
    const found = new ItemRules([done, unread]).that().satisfy(statusIs('done')).violations()
    expect(said(found)).toContain('unread.md:3: unread: status cannot be read [bypass]')
    expect(found).toHaveLength(2)
    expect(found.some((v) => v.message.includes('asserts nothing about them'))).toBe(true)
  })
  it('a condition finding with the same text does not stand in for the cause', () => {
    // A condition that happens to say exactly what the cause says, at the same place, without
    // `bypassFilters`: the unsuppressable cause is still reported, so `.excluding()` cannot hide it.
    const echo = new ItemRules([done, unread])
      .that()
      .satisfy(not(statusIs('open')))
      .should()
      .satisfy({
        description: 'echo the cause',
        evaluate: (_items, ctx) => [
          {
            rule: ctx.rule,
            element: 'unread.md:3',
            file: 'unread.md',
            line: 3,
            message: 'unread: status cannot be read',
          },
        ],
      })
      .violations()
    expect(said(echo)).toContain('unread.md:3: unread: status cannot be read [bypass]')
  })
  it('a rule whose every subject is undecided reports the causes and no generic zero-examined finding', () => {
    const found = new ItemRules([unread])
      .that()
      .satisfy(statusIs('done'))
      .should()
      .beNamedA()
      .violations()
    expect(said(found)).toEqual(['unread.md:3: unread: status cannot be read [bypass]'])
    expect(found.examined).toBe(0)
    expect(found.declaredEmpty).toBeUndefined()
  })
})

describe('a door that hands no findings back refuses (ADR-021 clause 6)', () => {
  it('matchingElements throws, naming the first cause', () => {
    expect(() => matchingElements([done, unread], [statusIs('done')], 'this caller')).toThrow(
      /unread: status cannot be read/,
    )
  })
  it('select() throws, naming the first cause', () => {
    const rule = new ItemRules([done, unread]).that().satisfy(statusIs('done'))
    expect(() => rule.select({ label: 'item', identify: (i) => ({ name: i.name }) })).toThrow(
      /unread: status cannot be read/,
    )
  })
  it('matchingElements over decided subjects is unchanged', () => {
    expect(matchingElements([done, open], [statusIs('done')], 'this caller')).toEqual([done])
  })
  it("select()'s refusal names select(), the door the caller used", () => {
    const rule = new ItemRules([unread]).that().satisfy(statusIs('done'))
    expect(() => rule.select({ label: 'item', identify: (i) => ({ name: i.name }) })).toThrow(
      /^select\(\) cannot answer/,
    )
  })
})

describe('a third-party predicate whose test() does not refuse (ADR-021 clause 6)', () => {
  /** Declares what it cannot judge, but answers `false` from `test` instead of refusing. */
  const lenient: Predicate<Item> = {
    description: 'lenient',
    undecided: statusIs('done').undecided,
    test: (i) => i.status === 'done',
  }
  it("not()'s test refuses rather than negating a guess", () => {
    expect(() => not(lenient).test(unread)).toThrow(/unread: status cannot be read/)
  })
})

describe('the member (ADR-021 clause 1)', () => {
  it('takes the element only, and returns the causes', () => {
    type Member = NonNullable<Predicate<Item>['undecided']>
    expectTypeOf<Parameters<Member>>().toEqualTypeOf<[element: Item]>()
    expectTypeOf<ReturnType<Member>>().toEqualTypeOf<readonly Undecided[]>()
  })
})
