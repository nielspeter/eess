/**
 * Bug 0460 — the kernel exempted a cardinality rule that examined zero before
 * asking whether its selector could have selected anything. The hook
 * `cardinalitySelectorFault()` is now asked first, after an empty source and
 * before every declaration (plan 0456, Kernel (2)).
 */
import { describe, it, expect } from 'vitest'
import { RuleBuilder } from '@nielspeter/eess'
import { type SelectorFault } from '@nielspeter/eess/internal'

interface Item {
  readonly name: string
}
interface Source {
  readonly items: readonly Item[]
  readonly fault?: SelectorFault
  readonly empty?: boolean
}

class ItemRules extends RuleBuilder<Item, Source> {
  protected getElements(): Item[] {
    return [...this.project.items]
  }
  protected override sourceEmpty(): boolean {
    return this.project.empty === true
  }
  protected override cardinalitySelectorFault(): SelectorFault | undefined {
    return this.project.fault
  }
  named(name: string): this {
    return this.addPredicate({ description: `named ${name}`, test: (i) => i.name === name })
  }
}

const fault: SelectorFault = {
  origin: 'named("/x")',
  cause: 'a leading / can never match a repository-relative path',
  remedy: 'Write the glob as `x`.',
}
const items: readonly Item[] = [{ name: 'a' }]

describe('a cardinality rule reports its selector fault (bug 0460)', () => {
  it('a positive rule never asks for the selector fault', () => {
    const found = new ItemRules({ items, fault })
      .that()
      .named('/x')
      .should()
      .satisfy({ description: 'anything', evaluate: () => [] })
      .violations()
    expect(found.map((v) => v.message)).toEqual([expect.stringContaining('examined zero units')])
  })
})
