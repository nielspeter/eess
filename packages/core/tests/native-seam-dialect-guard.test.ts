// Finding 4633: a dialect's builder (a class the dialect registered beside its collector) that no
// collector owns is never judged by the kernel's own path as a builder written outside eess, made
// however it was: `new` outside every recorded entry point, so it carries no recorded chain. It is
// refused by name, and its `getElements()` (the dialect's engine, in JavaScript) is never called.
import { describe, expect, it } from 'vitest'
import { RuleBuilder, type ArchViolation } from '@nielspeter/eess'
import { nativeDialectBuilders, nativeRecipes } from '@nielspeter/eess/internal'

interface Thing {
  readonly name: string
}

let asked = 0

/** A dialect's builder on the kernel's `RuleBuilder`, which its package registers. */
class DialectThings extends RuleBuilder<Thing, readonly Thing[]> {
  protected getElements(): Thing[] {
    asked++
    return [...this.project]
  }
  beNamed(name: string): this {
    return this.addCondition({
      description: `be named ${name}`,
      evaluate: (things: Thing[]): ArchViolation[] =>
        things
          .filter((t) => t.name !== name)
          .map((t) => ({ rule: 'r', element: t.name, file: 'f', line: 1, message: 'm' })),
    })
  }
}
nativeDialectBuilders('@nielspeter/eess-fake', DialectThings)

/** A subclass the adopter wrote of the dialect's class: still the dialect's. */
class Theirs extends DialectThings {}

/** The same shape, registered by no dialect: a builder written outside eess, judged by the kernel. */
class Strangers extends RuleBuilder<Thing, readonly Thing[]> {
  protected getElements(): Thing[] {
    return [...this.project]
  }
}

describe('a dialect builder no collector owns (finding 4633)', () => {
  it('is refused by name when made outside the recorder, and its getElements() is never called', () => {
    for (const made of [new DialectThings([{ name: 'a' }]), new Theirs([{ name: 'a' }])]) {
      expect(nativeRecipes.get(made)).toBeUndefined()
      asked = 0
      expect(() => made.should().beNamed('b').violations()).toThrow(
        /rule-kind-not-ported\): a (DialectThings|Theirs) of @nielspeter\/eess-fake that no native engine of that dialect claims/,
      )
      expect(asked).toBe(0)
    }
  })

  it('refuses its select() by name too, without reading its elements', () => {
    asked = 0
    expect(() =>
      new DialectThings([{ name: 'a' }]).select({
        label: 'l',
        identify: () => ({ name: 'n', file: 'f', line: 1 }),
      }),
    ).toThrow(
      /select\(\) of a DialectThings of @nielspeter\/eess-fake that no native engine claims/,
    )
    expect(asked).toBe(0)
  })

  it('CONTROL: a builder no dialect registered is still judged by the kernel, its getElements() called back', () => {
    const found = new Strangers([{ name: 'a' }])
      .should()
      .satisfy({
        description: 'be b',
        evaluate: (ts: Thing[]) =>
          ts.map((t) => ({ rule: 'r', element: t.name, file: 'f', line: 1, message: 'not b' })),
      })
      .violations()
    expect(found.map((v) => v.element)).toEqual(['a'])
  })
})
