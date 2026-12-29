import { readFileSync } from 'node:fs'
import path from 'node:path'
import { describe, it, expect } from 'vitest'
import {
  calls,
  classes,
  functions,
  modules,
  not,
  project,
  resideInFolder,
  types,
} from '../../src/index.js'
import { notExist } from '../../src/conditions/structural.js'
import { layeredArchitecture } from '../../src/presets/index.js'
import type { ArchViolation } from '@nielspeter/eess'

/**
 * Bug 1126: `resideInFolder('src/core/*\/**')`, "everything under each folder of `src/core`", left
 * out the files directly in each of them. The glob was asked of a file's folder, and a closing
 * `/**` holds for the folder named before it only where that name does not end in a star.
 *
 * The fixture: `src/index`, `src/core/root`, `src/core/db/pool`, `src/core/http/backend`,
 * `src/core/http/generated/client`, `src/core/text/trim`. Each imports `node:path` and holds one
 * class, one interface, one function and one call.
 */
const p = project(path.resolve(import.meta.dirname, '../fixtures/folder-globs/tsconfig.json'))

const EACH = 'src/core/*/**'
const UNDER_EACH = ['client', 'backend', 'pool', 'trim'].sort()
const OTHERS = ['index', 'root']

const files = (found: readonly ArchViolation[]) =>
  [...new Set(found.map((v) => path.basename(v.file, '.ts')))].sort()

describe('a folder glob whose last level ends in a star (bug 1126)', () => {
  it.each([
    ['modules', modules(p).that().resideInFolder(EACH).should().satisfy(notExist())],
    ['classes', classes(p).that().resideInFolder(EACH).should().notExist()],
    ['types', types(p).that().resideInFolder(EACH).should().notExist()],
    ['functions', functions(p).that().resideInFolder(EACH).should().notExist()],
    ['calls', calls(p).that().resideInFolder(EACH).should().notExist()],
  ])('selects the %s of the files directly in each folder', (_, rule) => {
    expect(files(rule.violations())).toEqual(UNDER_EACH)
  })

  it('judges the file a rule passed over', () => {
    const found = modules(p).that().resideInFolder(EACH).should().notImportFrom('node:path')
    expect(files(found.violations())).toEqual(UNDER_EACH)
    const by = modules(p)
      .that()
      .resideInFolder('src/core/h*/**')
      .should()
      .notImportFrom('node:path')
    expect(files(by.violations())).toEqual(['backend', 'client'])
  })

  it('does not report a file for residing where it does', () => {
    const outside = [
      modules(p).should().resideInFolder(EACH),
      classes(p).should().resideInFolder(EACH),
      functions(p).should().resideInFolder(EACH),
    ].map((rule) => files(rule.violations()))
    expect(outside).toEqual([OTHERS, OTHERS, OTHERS])
  })

  it('leaves the same files out of an exclusion, for a selection and its complement are one', () => {
    const complements = [
      modules(p)
        .that()
        .satisfy(not(resideInFolder(EACH))),
      modules(p).that().resideInFolder(`!${EACH}`),
    ].map((selection) => files(selection.should().satisfy(notExist()).violations()))
    expect(complements).toEqual([OTHERS, OTHERS])
  })

  it.each([
    // A folder is named, and not a file that has such a name: `root.ts` is in no folder of `core`.
    ['src/core/!(text)/**', ['backend', 'client', 'pool']],
    // No closing `/**`: the files directly in each folder alone, as before.
    ['src/core/*', ['backend', 'pool', 'trim']],
    ['src/core/http/**', ['backend', 'client']],
    ['src/core/**', [...UNDER_EACH, 'root'].sort()],
  ])('selects what %s selected before', (glob, selected) => {
    const found = modules(p).that().resideInFolder(glob).should().satisfy(notExist()).violations()
    expect(files(found)).toEqual(selected)
  })

  it('judges a folder that holds files directly and no folder, and still reports one that is not there', () => {
    const rule = (glob: string) =>
      modules(p).that().resideInFolder(glob).should().notImportFrom('node:path').violations()
    expect(files(rule('src/core/d*/**'))).toEqual(['pool'])
    expect(rule('src/core/x*/**').map((v) => v.message)).toEqual([
      expect.stringContaining('can never match anything in this project'),
    ])
  })

  it('reads a layer so in layeredArchitecture', () => {
    const layered = (options: object) =>
      layeredArchitecture(p, { layers: { core: EACH }, report: 'return', ...options })
    const strict = layered({ strict: true }).filter((v) => v.ruleId?.endsWith('isolation'))
    expect(files(strict)).toEqual(UNDER_EACH)
    const allowed = layered({ restrictedPackages: { [EACH]: ['node:path'] } })
    expect(files(allowed)).toEqual(OTHERS)
  })
})

/**
 * The places of eess-ts's and eess-crossvalidate's public API that take a path glob, by what the
 * glob is asked of. The list is held against their descriptions (`native/api/*.json`): a parameter
 * or an option that is a text or a list of texts, and whose name holds one of the words of `NAMED`,
 * fails this test until it is placed here. One whose name holds none of them is not seen.
 *
 * One that is asked of a folder goes through `PathGlob::folder` of the kernel
 * (`native/crates/eess-kernel-native/src/path_universe.rs`), as every other does, and is shown to
 * select the files directly in the folder it names: above, or in eess-crossvalidate's
 * `a-scope-names-its-own-folders.test.ts`.
 */
const NAMED =
  /glob|folder|path|dir|layer|include|exclude|ignore|scope|files|src|repositor|shared|definition|allowed|restricted|pattern/i
const ASKED_OF = {
  folder: [
    'DiagramMatchesCodeOptions.scope',
    'EmbeddedDiagramsMatchCodeOptions.scope',
    'conditionResideInFolder(glob)',
    'resideInFolder(glob)',
  ],
  // A preset's option that becomes `resideInFolder`, some of them other steps too.
  'folder, by a preset': [
    'DataLayerIsolationOptions.repositories',
    'LayeredArchitectureOptions.layers',
    'LayeredArchitectureOptions.restrictedPackages',
    'LayeredArchitectureOptions.typeImportsAllowed',
    'StrictBoundariesOptions.folders',
    'StrictBoundariesOptions.shared',
  ],
  file: [
    'AdrCitationsResolveOptions.dir',
    'AgentGuardrailsOptions.ruleFiles',
    'AgentGuardrailsOptions.src',
    'FilesOptions.glob',
    'FilesOptions.ignore',
    'RecommendedOptions.include',
    'ScenarioCitationsResolveOptions.dir',
    'assignedFrom(definition)',
    'conditionResideInFile(glob)',
    'havePathMatching(glob)',
    'ignorePaths(globs)',
    'inFolder(glob)',
    'layer(pattern)',
    'loadSchemaFromGlob(glob)',
    'matching(glob)',
    'onlyBeImportedVia(globs)',
    'resideInFile(glob)',
    'resolvers(glob)',
    'schema(glob)',
  ],
  import: [
    'LayeredArchitectureOptions.shared',
    'conditionNotImportFrom(globs)',
    'dependOn(globs)',
    'importFrom(globs)',
    'importFromWithOptions(globs)',
    'mustNotDependOn(globs)',
    'notImportFrom(globs)',
    'notImportFromWithOptions(globs)',
    'onlyDependOn(globs)',
    'onlyHaveTypeImportsFrom(globs)',
    'onlyImportFrom(globs)',
    'onlyImportFromWithOptions(globs)',
    'predicateNotImportFrom(globs)',
    'typeOnlyFrom(globs)',
  ],
  'no path, or no glob': [
    'ArchViolation.relatedFiles',
    'CliConfig.watchDirs',
    'DeclaredGlob.glob',
    'ExtractedCitation.path',
    'ExtractedTestCitation.path',
    'FileEntry.absPath',
    'FileEntry.path',
    'Layer.pattern',
    'LayerPair.leftLayer',
    'LayerPair.rightLayer',
    'generateBaseline(outputPath)',
    'loadSchemaFromGlob(rootDir)',
    'loadSchemaFromSDL(sourcePath)',
    'parseExclusionComments(filePath)',
    'project(tsConfigPath)',
    'relativeToRoot(absolutePath)',
    'relativeToRoot(fallbackTsConfigPath)',
    'respectLayerOrder(layers)',
    'rootFromTsConfigPath(tsConfigPath)',
    'rootOf(fallbackTsConfigPath)',
    'schemaFromSDL(sourcePath)',
    'syntacticFault(glob)',
    'withBaseline(baselinePath)',
    'withStringArg(glob)',
    'workspace(tsConfigPaths)',
  ],
}

/** The parameters and options of both descriptions that are texts and named as `NAMED` says. */
function namedAsPaths(): string[] {
  const found = new Set<string>()
  const oneText = /^(string( \| (readonly )?string\[\])?|SliceDefinition)$/
  const manyTexts = /^((readonly )?string\[\]|Record<string, string(\[\])?>)$/
  const isText = (type: string) => {
    const given = type.replace(/ \| undefined$/, '')
    return oneText.test(given) || manyTexts.test(given)
  }
  const visit = (value: unknown, owner: string): void => {
    if (Array.isArray(value)) value.forEach((part: unknown) => visit(part, owner))
    if (typeof value !== 'object' || value === null || Array.isArray(value)) return
    const of = 'name' in value && typeof value.name === 'string' ? value.name : owner
    if ('type' in value && typeof value.type === 'object' && value.type !== null) {
      const type = 'ts' in value.type ? value.type.ts : undefined
      if (typeof type === 'string' && isText(type) && NAMED.test(of)) found.add(`${owner} ${of}`)
    }
    for (const [key, part] of Object.entries(value)) {
      if (key === 'params' || key === 'methods' || Array.isArray(part)) visit(part, of)
    }
  }
  for (const dialect of ['eess-ts', 'eess-crossvalidate']) {
    const file = path.resolve(import.meta.dirname, `../../../../native/api/${dialect}.json`)
    visit(JSON.parse(readFileSync(file, 'utf8')), '')
  }
  return [...found].sort()
}

describe('the places that take a path glob', () => {
  it('are each placed by what the glob is asked of', () => {
    const placed = Object.values(ASKED_OF)
      .flat()
      .map((place) => place.replace(/[.(]/, ' ').replace(')', ''))
    expect(namedAsPaths()).toEqual(placed.sort())
  })
})
