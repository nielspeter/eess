import { describe, it, expect } from 'vitest'
import { runInNewContext } from 'node:vm'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import { corpus, type MdDocument } from '@nielspeter/eess-md'
import { features } from '@nielspeter/eess-gherkin'
import { tableErAgree, tableErStats, type TableErAgreeOptions } from '../src/md-mermaid-er.js'
import {
  scenarioCitationsResolve,
  scenarioCitationStats,
  defaultExtract,
  type ScenarioCitationsResolveOptions,
} from '../src/md-gherkin.js'
import { project } from '@nielspeter/eess-ts'
import {
  scenarioTestsResolve,
  scenariosCovered,
  scenarioExemptionsCurrent,
  defaultExtract as defaultTestExtract,
  type ScenarioTestsResolveOptions,
} from '../src/gherkin-ts.js'

// Bug 1040. A function of the caller's that answers a value of another kind than its place takes
// refuses the call by name. Before, the engine read such an answer as "none": the document, or the
// line, left the judgement and the call was green.
//
// The answers here are ones TypeScript's types forbid, so each function is typed loosely on
// purpose: that is how a rule file in JavaScript, or one whose answer comes from untyped data,
// reaches them.

const fixtures = join(dirname(fileURLToPath(import.meta.url)), 'fixtures')

/** A function with the type `T` that answers `value`, whatever its kind. */
function answering<T>(value: unknown): () => T
function answering(value: unknown): () => unknown {
  return () => value
}

/** An option with the type `T` that holds `value`, whatever its kind. */
function given<T>(value: unknown): T
function given(value: unknown): unknown {
  return value
}

/** A value made in another realm, where `instanceof` of this realm's classes does not hold. */
function elsewhere(source: string): unknown {
  const made: unknown = runInNewContext(source)
  return made
}

/** A function that has a `toJSON`, which `JSON.stringify` asks as it asks an object's. */
function functionWithToJSON(answer: unknown): unknown {
  return Object.assign(() => 0, { toJSON: () => answer })
}

/** An object that holds itself. */
function holdingItself(): unknown {
  const self: Record<string, unknown> = {}
  self['self'] = self
  return self
}

describe('tableErAgree(): an `entity` that answers no text (bug 1040)', () => {
  const root = join(fixtures, 'table-er')
  // `bad-extra-attribute.md` draws an attribute its table lacks; `good-entity.md` agrees.
  const docs = () => corpus({ roots: ['bad-extra-attribute.md', 'good-entity.md'], cwd: root })
  const fromH1 = (doc: MdDocument): string | undefined => {
    const m = /^# Entity: (.+)$/m.exec(doc.text)
    return m?.[1] === undefined ? undefined : m[1].replace(/\s+/g, '')
  }
  const table = { section: /Properties/, name: /^Property$/, type: /^Type$/ }
  /** `entity` answering `value` for the document with the drift, and the heading's name for the other. */
  const options = (value: unknown): TableErAgreeOptions => ({
    table,
    entity: (doc) =>
      doc.relPath === 'bad-extra-attribute.md'
        ? answering<string | undefined>(value)()
        : fromH1(doc),
  })

  it('the fixture is red: the drift is found where `entity` answers the name', () => {
    const result = tableErAgree(docs(), { table, entity: fromH1, report: 'return' })
    expect(result.map((v) => v.message)).toEqual([
      "erDiagram attribute 'phantomField' of 'JobSchedule' is not a row of the property table",
    ])
    expect(result.examined).toBe(2)
  })

  it('`undefined` passes the document over, as the option says', () => {
    const result = tableErAgree(docs(), { ...options(undefined), report: 'return' })
    expect(result).toHaveLength(0)
    expect(result.examined).toBe(1)
  })

  it('`null` passes the document over, as `undefined` does', () => {
    const result = tableErAgree(docs(), { ...options(null), report: 'return' })
    expect(result).toHaveLength(0)
    expect(result.examined).toBe(1)
    expect(tableErStats(docs(), options(null)).docs).toBe(1)
  })

  // What `JSON.stringify` wrote of an answer up to 1.0.5 is still what is read: a boxed text is
  // the text, and an object with a `toJSON` is what that answers.
  it.each([
    ['a `String` object', new String('JobSchedule')],
    ['a `String` object of another realm', elsewhere("new String('JobSchedule')")],
    ['an object whose `toJSON` answers the name', { toJSON: () => 'JobSchedule' }],
    ['a function whose `toJSON` answers the name', functionWithToJSON('JobSchedule')],
  ])('%s is the name', (_kind, value) => {
    const result = tableErAgree(docs(), { ...options(value), report: 'return' })
    expect(result.map((v) => v.message)).toEqual([
      "erDiagram attribute 'phantomField' of 'JobSchedule' is not a row of the property table",
    ])
    expect(result.examined).toBe(2)
  })

  const kinds: [string, unknown, RegExp][] = [
    ['a number', 5, /answered the number 5 for the document bad-extra-attribute\.md/],
    ['a bigint', 5n, /answered a bigint for/],
    ['a `BigInt` object', Object(5n), /answered an object for/],
    ['an object that holds itself', holdingItself(), /answered an object for/],
    ['an object with a `then`', { name: 'JobSchedule', then: () => 0 }, /answered an object for/],
    // A caller's own object is never read as what the host names a value by.
    ['the object `{ $null: true }`', { $null: true }, /answered an object for/],
    ['the object `{ $opaque: "function" }`', { $opaque: 'function' }, /answered an object for/],
    ['a promise of another realm', elsewhere('Promise.resolve(5)'), /answered a promise \(/],
    [
      'a promise',
      Promise.resolve('JobSchedule'),
      /answered a promise \(the function is not awaited: make it synchronous\) for/,
    ],
    ['a list', ['JobSchedule'], /answered a list for/],
    ['an object', { name: 'JobSchedule' }, /answered an object for/],
    ['true', true, /answered true for/],
    ['a function', () => 'JobSchedule', /answered a function for/],
    ['NaN', Number.NaN, /answered the number NaN for/],
    ['a symbol', Symbol('JobSchedule'), /answered a symbol for/],
  ]

  it.each(kinds)('%s refuses tableErAgree(), which throws', (_kind, value, said) => {
    const call = () => tableErAgree(docs(), options(value))
    expect(call).toThrow(/declined rule "tableErAgree\(\)" \(value-not-data\)/)
    expect(call).toThrow(/`entity`/)
    expect(call).toThrow(said)
  })

  it.each(kinds)('%s refuses tableErAgree() that hands its findings back', (_kind, value) => {
    expect(() => tableErAgree(docs(), { ...options(value), report: 'return' })).toThrow(
      /\(value-not-data\)/,
    )
  })

  it.each(kinds)('%s refuses tableErAgree() that warns', (_kind, value) => {
    expect(() => tableErAgree(docs(), { ...options(value), report: 'warn' })).toThrow(
      /\(value-not-data\)/,
    )
  })

  it.each(kinds)('%s refuses tableErStats()', (_kind, value) => {
    expect(() => tableErStats(docs(), options(value))).toThrow(
      /declined rule "tableErStats\(\)" \(value-not-data\)/,
    )
  })

  it('the refusal says what `entity` answers', () => {
    expect(() => tableErAgree(docs(), options(5))).toThrow(
      /a text, the name of the entity the document describes, or `undefined` to pass the document over/,
    )
  })
})

describe('scenarioCitationsResolve(): an `extract` that answers no list of citations (bug 1040)', () => {
  const root = join(fixtures, 'gherkin-citations')
  // `bad-missing-feature.md` cites a feature file that is not there; `good.md` cites three that are.
  const docs = () => corpus({ roots: ['docs/bad-missing-feature.md', 'docs/good.md'], cwd: root })
  const set = () => features({ cwd: root, roots: ['features/**', 'other/**'] })
  type Extract = NonNullable<ScenarioCitationsResolveOptions['extract']>
  /** `extract` answering `value` for the line with the dangling citation, and eess's reading for the others. */
  const extract =
    (value: unknown): Extract =>
    (line) =>
      line.includes('customer-sync')
        ? answering<ReturnType<Extract>>(value)()
        : defaultExtract(line)
  const dangling = 'cites `customer-sync.feature` — no such feature file in the set'

  it('the fixture is red: the dangling citation is found where `extract` answers it', () => {
    const result = scenarioCitationsResolve(docs(), set(), {
      extract: extract([{ path: 'customer-sync.feature', title: 'Import customers' }]),
      report: 'return',
    })
    expect(result.map((v) => v.message)).toEqual([dangling])
    expect(result.examined).toBe(4)
  })

  it('an empty list is a line that cites nothing', () => {
    const result = scenarioCitationsResolve(docs(), set(), {
      extract: extract([]),
      report: 'return',
    })
    expect(result).toHaveLength(0)
    expect(result.examined).toBe(3)
  })

  it('a title that is `undefined` is a citation of the file', () => {
    const result = scenarioCitationsResolve(docs(), set(), {
      extract: extract([{ path: 'customer-sync.feature', title: undefined }]),
      report: 'return',
    })
    expect(result.map((v) => v.message)).toEqual([dangling])
    expect(result.examined).toBe(4)
  })

  // As for `entity`: what `JSON.stringify` wrote of an answer up to 1.0.5 is still what is read.
  it.each([
    ['a path that is a `String` object', [{ path: new String('customer-sync.feature') }]],
    [
      'a path that is a `String` object of another realm',
      [{ path: elsewhere("new String('customer-sync.feature')") }],
    ],
    [
      'a function whose `toJSON` answers the list',
      functionWithToJSON([{ path: 'customer-sync.feature' }]),
    ],
    ['a citation with a `then`', [{ path: 'customer-sync.feature', then: () => 0 }]],
    ['a list with a `then`', Object.assign([{ path: 'customer-sync.feature' }], { then: () => 0 })],
    [
      'a citation with a member that holds itself',
      [{ path: 'customer-sync.feature', more: holdingItself() }],
    ],
    ['a citation with a member that is a bigint', [{ path: 'customer-sync.feature', more: 5n }]],
    [
      'a title whose `toJSON` answers `undefined`',
      [{ path: 'customer-sync.feature', title: { toJSON: () => undefined } }],
    ],
    [
      'an object whose `toJSON` answers the list',
      { toJSON: () => [{ path: 'customer-sync.feature' }] },
    ],
  ])('%s is the citation', (_kind, value) => {
    const result = scenarioCitationsResolve(docs(), set(), {
      extract: extract(value),
      report: 'return',
    })
    expect(result.map((v) => v.message)).toEqual([dangling])
    expect(result.examined).toBe(4)
  })

  it('a citation with a member named as a tag is a citation', () => {
    const result = scenarioCitationsResolve(docs(), set(), {
      extract: extract([{ path: 'customer-sync.feature', $null: true }]),
      report: 'return',
    })
    expect(result.map((v) => v.message)).toEqual([dangling])
  })

  it('the refusal names the first document and line that hold the line', () => {
    expect(() => scenarioCitationsResolve(docs(), set(), { extract: extract(null) })).toThrow(
      /for line 3 of docs\/bad-missing-feature\.md \("See `customer-sync\.feature`/,
    )
  })

  const holes = (): unknown[] => {
    const list: unknown[] = new Array<unknown>(2)
    list[1] = { path: 'customer-sync.feature' }
    return list
  }

  const kinds: [string, unknown, RegExp][] = [
    ['null', null, /answered null for line 3 of/],
    [
      'a promise',
      Promise.resolve([]),
      /answered a promise \(the function is not awaited: make it synchronous\) for/,
    ],
    ['a list with a hole', holes(), /a citation that is `undefined`/],
    ['a bigint', 5n, /answered a bigint for/],
    ['a list of a bigint', [5n], /a citation that is a bigint/],
    ['a path that is a bigint', [{ path: 5n }], /a citation whose `path` is a bigint/],
    ['an object that holds itself', holdingItself(), /answered an object for/],
    [
      'a citation that is `{ $null: true }`',
      [{ $null: true }],
      /a citation with no `path` of its own/,
    ],
    ['undefined', undefined, /answered `undefined` for line 3 of/],
    ['a text', 'customer-sync.feature', /answered a text for line 3 of/],
    ['an empty text', '', /answered a text for line 3 of/],
    ['a number', 5, /answered the number 5 for line 3 of/],
    ['one citation that is no list', { path: 'customer-sync.feature' }, /answered an object for/],
    ['a list of lists', [['customer-sync.feature']], /a citation that is a list/],
    ['a list of null', [null], /a citation that is null/],
    ['a list of `undefined`', [undefined], /a citation that is `undefined`/],
    ['a citation with no path', [{}], /a citation with no `path` of its own/],
    ['a path that is a number', [{ path: 5 }], /a citation whose `path` is the number 5/],
    [
      'a title that is a number',
      [{ path: 'customer-sync.feature', title: 5 }],
      /a citation whose `title` is the number 5/,
    ],
    [
      'a title that is null',
      [{ path: 'customer-sync.feature', title: null }],
      /a citation whose `title` is null/,
    ],
    [
      'a title that is a function',
      [{ path: 'customer-sync.feature', title: () => 'Import customers' }],
      /a citation whose `title` is a function/,
    ],
  ]

  it.each(kinds)('%s refuses scenarioCitationsResolve(), which throws', (_kind, value, said) => {
    const call = () => scenarioCitationsResolve(docs(), set(), { extract: extract(value) })
    expect(call).toThrow(/declined rule "scenarioCitationsResolve\(\)" \(value-not-data\)/)
    expect(call).toThrow(/`extract`/)
    expect(call).toThrow(said)
  })

  it.each(kinds)(
    '%s refuses scenarioCitationsResolve() that hands its findings back',
    (_kind, value) => {
      expect(() =>
        scenarioCitationsResolve(docs(), set(), { extract: extract(value), report: 'return' }),
      ).toThrow(/\(value-not-data\)/)
    },
  )

  it.each(kinds)('%s refuses scenarioCitationsResolve() that warns', (_kind, value) => {
    expect(() =>
      scenarioCitationsResolve(docs(), set(), { extract: extract(value), report: 'warn' }),
    ).toThrow(/\(value-not-data\)/)
  })

  it.each(kinds)('%s refuses scenarioCitationStats()', (_kind, value) => {
    expect(() => scenarioCitationStats(docs(), set(), { extract: extract(value) })).toThrow(
      /declined rule "scenarioCitationStats\(\)" \(value-not-data\)/,
    )
  })

  it('the refusal says what `extract` answers', () => {
    expect(() => scenarioCitationsResolve(docs(), set(), { extract: extract(null) })).toThrow(
      /a list of citations, each `\{ path, title\? \}` with a text for each, and an empty list for a line that cites nothing/,
    )
  })

  const noFunction: [string, unknown][] = [
    ['a number', 5],
    ['zero', 0],
    ['a text', 'stories'],
    ['an object', {}],
    ['true', true],
    ['false', false],
  ]

  it.each(noFunction)('an `extract` that is %s is no function, and is refused', (_kind, value) => {
    const options = { extract: given<Extract>(value) }
    for (const call of [
      () => scenarioCitationsResolve(docs(), set(), options),
      () => scenarioCitationsResolve(docs(), set(), { ...options, report: 'return' }),
      () => scenarioCitationStats(docs(), set(), options),
    ]) {
      expect(call).toThrow(/\(rule-kind-not-ported\)/)
      expect(call).toThrow(/was given an `extract` that is no function/)
    }
  })

  it('an `extract` that is null is the option left out, as `undefined` is', () => {
    const result = scenarioCitationsResolve(docs(), set(), {
      extract: given<Extract>(null),
      report: 'return',
    })
    expect(result.map((v) => v.message)).toEqual([dangling])
    expect(result.examined).toBe(4)
  })
})

// The three functions of gherkin↔ts are not fixed here (bug 1041), and what they are handed of an
// answer is what 1.0 handed them: `undefined` as `null`, and the rest as `JSON.stringify` writes it,
// which throws where it threw. The host names a value only for the two functions above. Two earlier
// writings of this fix named it for these too, and each lost a finding or a throw here.
describe('gherkin↔ts: an answer is handed over as it was (bug 1040)', () => {
  const root = join(fixtures, 'gherkin-ts')
  const set = () => features({ cwd: root, roots: ['features/**'] })
  const proj = (name: string) => project(join(root, name, 'tsconfig.json'))
  const asTrue: [string, unknown][] = [
    ['a `Boolean` object', new Boolean(true)],
    ['an object whose `toJSON` answers true', { toJSON: () => true }],
  ]

  it.each(asTrue)('scenariosCovered(): an `include` answering %s is true', (_kind, value) => {
    // No test cites `A dup scenario`: it is a finding where `include` holds for it.
    const covered = (answer: unknown) =>
      scenariosCovered(proj('green'), set(), {
        include: (s) => (s.title === 'A dup scenario' ? answering<boolean>(answer)() : true),
        report: 'return',
      })
    const plain = covered(true)
    expect(plain).toHaveLength(2)
    expect(plain.examined).toBe(4)
    const result = covered(value)
    expect(result.map((v) => v.element)).toEqual(plain.map((v) => v.element))
    expect(result.examined).toBe(4)
  })

  it.each(asTrue)(
    'scenarioExemptionsCurrent(): an `isExempt` answering %s is true',
    (_kind, value) => {
      // A test cites the scenario tagged `@wip`: the exemption is stale where `isExempt` holds for it.
      const current = (answer: unknown) =>
        scenarioExemptionsCurrent(proj('covered'), set(), {
          isExempt: (s) => (s.tags.includes('wip') ? answering<boolean>(answer)() : false),
          report: 'return',
        })
      const plain = current(true)
      expect(plain.map((v) => v.ruleId)).toEqual(['crossval/scenario-exemption-stale'])
      const result = current(value)
      expect(result.map((v) => v.message)).toEqual(plain.map((v) => v.message))
      expect(result.examined).toBe(1)
    },
  )

  const covered = (answer: unknown) =>
    scenariosCovered(proj('green'), set(), {
      include: (s) => (s.title === 'A dup scenario' ? answering<boolean>(answer)() : true),
      report: 'return',
    })
  const current = (answer: unknown) =>
    scenarioExemptionsCurrent(proj('covered'), set(), {
      isExempt: (s) => (s.tags.includes('wip') ? answering<boolean>(answer)() : false),
      report: 'return',
    })
  const resolved = (answer: unknown) =>
    scenarioTestsResolve(proj('red'), set(), {
      extract: (title) =>
        title.includes('ghost')
          ? answering<ReturnType<NonNullable<ScenarioTestsResolveOptions['extract']>>>(answer)()
          : defaultTestExtract(title),
      report: 'return',
    })

  // What `JSON.stringify` refuses is thrown, as in 1.0: never read as false or as no citation.
  it.each([
    ['a bigint', 5n, /BigInt/],
    ['a `BigInt` object', Object(5n), /BigInt/],
    ['an object that holds itself', holdingItself(), /circular/],
  ])('an `include`, an `isExempt` or an `extract` answering %s throws', (_kind, value, said) => {
    expect(() => covered(value)).toThrow(said)
    expect(() => current(value)).toThrow(said)
    expect(() => resolved(value)).toThrow(said)
  })

  it.each([
    ['a function whose `toJSON` answers true', functionWithToJSON(true)],
    ['a `Boolean` object of another realm', elsewhere('new Boolean(true)')],
  ])('an `include` or an `isExempt` answering %s is true', (_kind, value) => {
    expect(covered(value).map((v) => v.element)).toEqual(covered(true).map((v) => v.element))
    expect(covered(value).examined).toBe(4)
    expect(current(value).map((v) => v.message)).toEqual(current(true).map((v) => v.message))
    expect(current(value).examined).toBe(1)
  })

  it.each([
    [
      'a title that is a `String` object of another realm',
      { path: 'ghost.feature', title: elsewhere("new String('Nope')") },
    ],
    [
      'a function whose `toJSON` answers the record',
      functionWithToJSON({ path: 'ghost.feature', title: 'Nope' }),
    ],
    ['a record with a `then`', { path: 'ghost.feature', title: 'Nope', then: () => 0 }],
  ])('scenarioTestsResolve(): an `extract` answering %s is the citation', (_kind, value) => {
    const plain = resolved({ path: 'ghost.feature', title: 'Nope' })
    expect(plain).toHaveLength(3)
    expect(resolved(value).map((v) => v.message)).toEqual(plain.map((v) => v.message))
    expect(resolved(value).examined).toBe(3)
  })

  type TestExtract = NonNullable<ScenarioTestsResolveOptions['extract']>
  it.each([
    ['a title that is a `String` object', { path: 'ghost.feature', title: new String('Nope') }],
    [
      'an object whose `toJSON` answers the record',
      { toJSON: () => ({ path: 'ghost.feature', title: 'Nope' }) },
    ],
  ])('scenarioTestsResolve(): an `extract` answering %s is the citation', (_kind, value) => {
    // One test of the project cites `ghost.feature`, which is not there.
    const resolved = (answer: unknown) =>
      scenarioTestsResolve(proj('red'), set(), {
        extract: (title) =>
          title.includes('ghost')
            ? answering<ReturnType<TestExtract>>(answer)()
            : defaultTestExtract(title),
        report: 'return',
      })
    const plain = resolved({ path: 'ghost.feature', title: 'Nope' })
    expect(plain).toHaveLength(3)
    const result = resolved(value)
    expect(result.map((v) => v.message)).toEqual(plain.map((v) => v.message))
    expect(result.examined).toBe(3)
  })
})
