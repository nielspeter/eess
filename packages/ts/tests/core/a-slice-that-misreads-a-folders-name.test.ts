import path from 'node:path'
import { describe, it, expect } from 'vitest'
import { crossLayer, haveMatchingCounterpart, project, slices } from '../../src/index.js'
import { layeredArchitecture } from '../../src/presets/index.js'
import type { ArchViolation } from '@nielspeter/eess'

/**
 * Bug 1142: a slice or a layer whose glob is written with a folder's real name, where the glob
 * language reads part of that name as syntax. The slice held no file, and one empty slice among
 * live ones was said by nothing: a rule about it passed over every import of the folder.
 *
 * The fixture is bug 1118's: `src/app/(shop)/home/page.ts` imports `src/app/(staff)/layout.ts`.
 */
const p = project(path.resolve(import.meta.dirname, '../fixtures/folder-names/tsconfig.json'))

const SHOP = 'src/app/\\(shop\\)/**'
const MISREAD = 'src/app/(staff)/**'
const WRITTEN = 'src/app/\\(staff\\)/**'

const staffAs = (glob: string) => slices(p).assignedFrom({ shop: SHOP, staff: glob }).should()

/** What each finding says. */
const said = (found: readonly ArchViolation[]) => found.map((v) => v.message)

/** The rule's own findings: that `of` misreads the folder, each with a way to write it. */
function configuration(found: readonly ArchViolation[], of: string): string[] {
  return said(found.filter((v) => v.bypassFilters === true)).map((message) => {
    expect(message).toContain('does not name "src/app/(staff)", which exists')
    expect(message).toContain('write "src/app/\\\\(staff\\\\)/**"')
    expect(message).toContain('cannot be suppressed')
    return message.startsWith(`The glob of ${of} misses the path it is written like`)
      ? `${of} misreads`
      : message
  })
}

describe("a slice or layer whose glob misreads a folder's name (bug 1142)", () => {
  it('fails a slice among live ones, for each condition', () => {
    for (const rule of [
      staffAs(MISREAD).notDependOn('staff'),
      staffAs(MISREAD).beFreeOfCycles(),
      staffAs(MISREAD).respectLayerOrder('staff', 'shop'),
    ]) {
      expect(configuration(rule.violations(), 'slice "staff"')).toEqual(['slice "staff" misreads'])
    }
  })

  it('finds the import once the glob is written as the finding says', () => {
    const found = staffAs(WRITTEN).notDependOn('staff').violations()
    expect(found.map((v) => path.basename(v.file))).toContain('page.ts')
    expect(found.filter((v) => v.bypassFilters === true)).toEqual([])
  })

  it('says one thing where every slice is empty, and keeps the other words where none is misread', () => {
    const alone = slices(p).assignedFrom({ staff: MISREAD }).should().beFreeOfCycles().violations()
    expect(configuration(alone, 'slice "staff"')).toEqual(['slice "staff" misreads'])
    expect(said(alone).join()).not.toContain('is empty')
    const gone = slices(p).assignedFrom({ gone: 'src/app/(gone)/**' }).should().beFreeOfCycles()
    expect(said(gone.violations())).toEqual([
      expect.stringContaining('Every slice in assignedFrom(...) is empty'),
    ])
  })

  it('names a slice that is empty for another reason beside the misread one', () => {
    // `src/ap` is mistyped. Mended as the first finding says, `staff` alone would be live, and one
    // empty slice among live ones is said by nothing: `shop` is named while both are empty.
    const both = slices(p)
      .assignedFrom({ staff: MISREAD, shop: 'src/ap/shop/**' })
      .should()
      .beFreeOfCycles()
    const found = said(both.violations())
    expect(found).toEqual([
      expect.stringContaining('The glob of slice "staff" misses'),
      expect.stringContaining('Every slice in assignedFrom(...) is empty'),
    ])
    expect(found[1]).toContain('shop: "src/ap/shop/**"')
    expect(found[1]).not.toContain('staff:')
  })

  it('still judges the live slices beside a misread one', () => {
    const found = slices(p)
      .assignedFrom({
        shop: SHOP,
        home: 'src/app/\\(staff\\)/layout.ts',
        staff: 'src/app/{a,b}/**',
      })
      .should()
      .notDependOn('home')
      .violations()
    expect(found.map((v) => v.bypassFilters === true)).toEqual([true, false])
  })

  it('leaves alone a slice of a folder that is gone, and a pattern that is meant', () => {
    expect(said(staffAs('src/app/(gone)/**').notDependOn('staff').violations())).toEqual([])
    const meant = slices(p)
      .assignedFrom({ shop: SHOP, both: 'src/(core|probe)/**' })
      .should()
      .notDependOn('both')
    expect(said(meant.violations())).toEqual([])
    // Where a folder of that very name exists, the form the finding gives says the pattern.
    const pattern = slices(p).assignedFrom({ shop: SHOP, ab: 'src/app/@(a|b)/**' }).should()
    expect(said(pattern.notDependOn('ab').violations())).toEqual([])
  })

  it('fails layeredArchitecture over such a layer', () => {
    const run = (staff: string) =>
      layeredArchitecture(p, { layers: { staff, shop: SHOP }, report: 'return' })
    const found = run(MISREAD)
    expect(configuration(found, 'slice "staff"')).toEqual([
      'slice "staff" misreads',
      'slice "staff" misreads',
    ])
    expect(new Set(found.map((v) => v.ruleId))).toEqual(
      new Set(['preset/layered/layer-order', 'preset/layered/no-cycles']),
    )
    expect(run(WRITTEN).map((v) => [v.ruleId, path.basename(v.file)])).toContainEqual([
      'preset/layered/layer-order',
      'page.ts',
    ])
  })

  it('says why a cross-layer rule has an empty layer', () => {
    const over = (staff: string) =>
      crossLayer(p)
        .layer('shop', SHOP)
        .layer('staff', staff)
        .mapping(() => true)
        .forEachPair()
        .should(haveMatchingCounterpart())
        .violations()
    expect(configuration(over(MISREAD), 'layer "staff"')).toEqual(['layer "staff" misreads'])
    expect(said(over(WRITTEN))).toEqual([])
    expect(said(over('src/app/(gone)/**'))).toEqual([
      expect.stringContaining('Layer "staff" matched 0 files'),
    ])
  })
})
