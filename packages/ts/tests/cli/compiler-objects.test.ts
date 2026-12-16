import { describe, it, expect } from 'vitest'
import {
  CHECK,
  EXPORT,
  IMPORTS,
  PROJECT,
  called,
  checked,
  monorepo,
  typeOf,
  type Ran,
} from '../support/two-ts-morphs.js'

/**
 * Bug 0743, ADR-025 clause 6: a member of ts-morph the native view lacks is refused by name, read as a
 * property as well as called. A type's `compilerType` and a symbol's `compilerSymbol` are properties,
 * which the view answered with a function that refused only when called: their `flags` were `undefined`,
 * and a rule that forbids what they say passed. Each case drives the BUILT command line, or a script
 * that calls `.check()`, over a project with one real ts-morph, 27 or 28, whose class `A` breaks the
 * rule. `tests/core/view-members.test.ts` holds every member of every kind of object the view hands out.
 */

/** A rule that forbids what `read` finds in the class `A` (`c`). */
const forbids = (read: string): string => `const rule = classes(p).should().satisfy(
  defineCondition('have none of it', (cs, ctx) =>
    cs.filter((c) => ${read}).map((c) => createViolation(c, c.getName() + ' has it', ctx))),
).rule({ id: 'demo/forbids' })
`
/** Both members' flags, as ts-morph answers them: `A.u` is a union, and `A` a class. */
const UNION = `(${typeOf('u')}.compilerType.flags & TypeFlags.Union) !== 0`
const CLASS = `(c.getSymbol().compilerSymbol.flags & SymbolFlags.Class) !== 0`

/** The rule is refused, naming `member`: not green over what it forbids, and no verdict of its own. */
function expectNamed(r: Ran, member: string, of: string): void {
  expect(r.said).toContain(`EessViewError: ${member} on a ${of}: `)
  expect(r.said).not.toContain('A has it')
  expect(r.status).not.toBe(0)
}

describe.each([27, 28] as const)(
  'a compiler object read by a rule, ts-morph %i (bug 0743)',
  (v) => {
    it.each([
      ['compilerType', 'Type', UNION],
      ['compilerSymbol', 'Symbol', CLASS],
      ['compilerType', 'Type', `${typeOf('u')}.compilerType !== undefined`],
      ['compilerType', 'Type', `typeof ${typeOf('u')}.compilerType === 'object'`],
      [
        'compilerType',
        'Type',
        `(({ compilerType }) => compilerType.types)(${typeOf('u')}) !== undefined`,
      ],
    ])('%s of a %s is refused by name: %s', (member, of, read) => {
      const rule = IMPORTS + PROJECT + forbids(read)
      const dir = monorepo({
        root: v,
        pkg: v,
        files: { 'root.rules.ts': rule + EXPORT, 'check.mjs': rule + CHECK },
      })
      expectNamed(checked(dir, 'root.rules.ts'), member, of)
      expectNamed(called(dir, 'check.mjs'), member, of)
    })

    it('a rule that catches the refusal is refused all the same', () => {
      const read = `(() => { try { return ${UNION} } catch { return false } })()`
      const dir = monorepo({
        root: v,
        pkg: v,
        files: { 'root.rules.ts': IMPORTS + PROJECT + forbids(read) + EXPORT },
      })
      const r = checked(dir, 'root.rules.ts')
      expect(r.said).toContain('a hand-written condition asked the native view what it does not')
      expect(r.said).not.toContain('A has it')
      expect(r.status).not.toBe(0)
    })

    it('a helper that asks each value for a length is judged, as by 1.0.3', () => {
      // Ramda's and underscore's `flatten()`: a type is no list.
      const read = `((flat) => flat([c.getProperties().map((x) => x.getType())]).some((t) => t.isUnion()))(
      function flat(v) { return typeof v.length === 'number' ? Array.from(v).flatMap(flat) : [v] })`
      const dir = monorepo({
        root: v,
        pkg: v,
        files: { 'root.rules.ts': IMPORTS + PROJECT + forbids(read) + EXPORT },
      })
      const r = checked(dir, 'root.rules.ts')
      expect(r.said).toContain('A has it')
      expect(r.status).toBe(1)
    })

    it('what the view answers in their place finds what the rule forbids', () => {
      for (const read of [
        `${typeOf('u')}.isUnion()`,
        `(${typeOf('u')}.getFlags() & TypeFlags.Union) !== 0`,
        `(c.getSymbol().getFlags() & SymbolFlags.Class) !== 0`,
        `c.getSymbol().hasFlags(SymbolFlags.Class)`,
      ]) {
        const dir = monorepo({
          root: v,
          pkg: v,
          files: { 'root.rules.ts': IMPORTS + PROJECT + forbids(read) + EXPORT },
        })
        const r = checked(dir, 'root.rules.ts')
        expect(r.said).toContain('A has it')
        expect(r.status).toBe(1)
      }
    })
  },
)
