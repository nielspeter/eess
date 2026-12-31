import fs from 'node:fs'
import path from 'node:path'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

/**
 * `resetProjectCache()` promises that nothing read of a project is kept. Each store has to be told of
 * it by its author, and three were not (bug 1172): TypeScript's program, a tsconfig's options, and
 * the list of a held project's files. Nothing asked about the SET of stores (bug 0176).
 *
 * So the set is read off the source, eess-ts's and the kernel's: every binding of a module that can
 * hold something between two calls. The reset reaches it, or it is named below by why it may outlive
 * one. A new one that is neither fails here, by its file and name.
 *
 * What counts is the shape, not a marker, since a marker is what an author forgets: a `let`, and a
 * `const` that starts as an empty `Map`, `Set`, `WeakMap`, `WeakSet`, array or object, or an object
 * with one of these or `undefined` in it. A table made with its contents is taken for a constant, and
 * a store inside a class is seen by neither: of those (`KeptAnswers`, the selection memo) each
 * registers itself where it is made.
 *
 * Not seen either: a static field, a variable in a closure, `globalThis`, `Object.create(null)`, a cast
 * and a `FinalizationRegistry`. And a reset that only reads a store, or names a property called like
 * it, counts as reaching it.
 */
const SOURCES = {
  core: path.resolve(import.meta.dirname, '../../../core/src'),
  ts: path.resolve(import.meta.dirname, '../../src'),
}

/** Where a reset is carried out: what a callback registered with it names, and what these functions name. */
const RESETS = new Set(['resetProjectCache', 'clearRegisteredCaches', 'clearNative'])

interface Stores {
  readonly kept: string[]
  readonly reset: Set<string>
}

/** The stores of one module's text, and which of its names a reset reaches. */
function storesOf(text: string): Stores {
  const file = ts.createSourceFile('module.ts', text, ts.ScriptTarget.Latest, true)
  const kept: string[] = []
  for (const statement of file.statements) {
    if (!ts.isVariableStatement(statement)) continue
    const constant = (statement.declarationList.flags & ts.NodeFlags.Const) !== 0
    for (const d of statement.declarationList.declarations)
      if (ts.isIdentifier(d.name) && (!constant || startsEmpty(d.initializer)))
        kept.push(d.name.text)
  }
  const reset = new Set<string>()
  const names = (node: ts.Node): void => {
    if (ts.isIdentifier(node)) reset.add(node.text)
    ts.forEachChild(node, names)
  }
  const visit = (node: ts.Node): void => {
    if (
      ts.isCallExpression(node) &&
      ts.isIdentifier(node.expression) &&
      node.expression.text === 'registerCacheReset'
    )
      node.arguments.forEach(names)
    if (ts.isFunctionDeclaration(node) && node.name !== undefined && RESETS.has(node.name.text))
      if (node.body !== undefined) names(node.body)
    ts.forEachChild(node, visit)
  }
  visit(file)
  return { kept, reset }
}

function startsEmpty(e: ts.Expression | undefined): boolean {
  if (e === undefined) return false
  if (ts.isIdentifier(e)) return e.text === 'undefined'
  if (ts.isArrayLiteralExpression(e)) return e.elements.length === 0
  if (ts.isObjectLiteralExpression(e))
    return (
      e.properties.length === 0 ||
      e.properties.some((p) => ts.isPropertyAssignment(p) && startsEmpty(p.initializer))
    )
  return (
    ts.isNewExpression(e) &&
    ts.isIdentifier(e.expression) &&
    /^(Weak)?(Map|Set)$/.test(e.expression.text) &&
    (e.arguments ?? []).every(startsEmpty)
  )
}

/** Every store of the two packages the reset does not reach, as `package/file#name`. */
function unreached(): { outlives: string[]; reached: string[] } {
  const outlives: string[] = []
  const reached: string[] = []
  for (const [pkg, dir] of Object.entries(SOURCES))
    for (const entry of fs.readdirSync(dir, { recursive: true, encoding: 'utf8' })) {
      if (!entry.endsWith('.ts')) continue
      const { kept, reset } = storesOf(fs.readFileSync(path.join(dir, entry), 'utf8'))
      const file = `${pkg}/${entry.split(path.sep).join('/').replace(/\.ts$/, '')}`
      for (const name of kept) (reset.has(name) ? reached : outlives).push(`${file}#${name}`)
    }
  return { outlives: outlives.sort(), reached: reached.sort() }
}

/** The stores a reset leaves, by why it may. */
const OUTLIVES: Record<string, readonly string[]> = {
  "registered or loaded once, as eess's modules load: no project is in it": [
    'core/cli-config#specifierResolutionEnabled',
    'core/native-seam#collectors',
    'core/native-seam#dialectClasses',
    'core/native-seam#heads',
    'core/native-seam#kernelClasses',
    'core/native-seam#LibraryRefusal',
    'core/native-seam#loadedBinding',
    'core/native-seam#made',
    'core/native-seam#NativeRefusal',
    'core/native-seam#presetRules',
    'core/native-seam#presets',
    'core/native-seam#threadsAsked',
    'core/stderr#listenerAttached',
    'core/undecided#factories',
    'ts/core/native-hooks#glue',
    'ts/core/native-hooks#runHooks',
    'ts/graphql/schema-loader#cachedGraphQL',
    'ts/graphql/schema-loader#loadGraphQL',
    'ts/native-collect#baseClasses',
    'ts/native-collect#ownClasses',
    'ts/native-collect#strangerHooks',
    'ts/native-view#makers',
  ],
  'of the packages this process has loaded (TypeScript, ts-morph), which Node itself loads once': [
    'ts/native-numberings#apartByPair',
    'ts/native-readers#entries',
    'ts/native-readers#fresh',
    'ts/native-readers#held',
    'ts/native-readers#loaded',
    'ts/native-readers#ofRun',
    'ts/native-readers#packages',
    'ts/native-typescript#kindTables',
    'ts/native-typescript#loaded',
    'ts/native-typescript#sameNumbers',
    'ts/native-typescript#tsMorphByAnchor',
    'ts/native-typescript#tsMorphByFolder',
    'ts/native-typescript#tsMorphKindTables',
  ],
  "worked out from eess's own tables, or from the texts it is kept by, whatever the project": [
    'core/rule-description#described',
    'ts/native-view#anyNodeMembers',
    'ts/native-view#kindMembers',
    'ts/native-view#kindsOfView',
    'ts/native-view#namedClasses',
    'ts/native-view#objectMembers',
    'ts/native-view#sharedCovered',
    'ts/native-view#sharedRoles',
  ],
  'the call under way: set when it begins and put back when it ends': [
    'core/native-seam#depth',
    'core/native-seam#entered',
    'core/native-seam#expanding',
    'core/native-seam#hostDepth',
    'core/native-seam#pending',
    'core/native-seam#probing',
    'core/native-seam#replaying',
    'core/native-seam#reporting',
    'ts/core/execute-rule#callerAggregatesReports',
    'ts/native-collect#handedNow',
    'ts/native-collect#heldAsking',
    'ts/native-collect#kindWalks',
    'ts/native-collect#next',
    'ts/native-collect#owning',
    'ts/native-view#answering',
    'ts/native-view#inHand',
  ],
  'a count, or a number handed out that must never come again': [
    'core/native-seam#calledBack',
    'ts/core/execute-rule#violationsWrittenHere',
    'ts/native-call#nextHeldId',
    'ts/native-collect#heldNext',
    'ts/native-collect#heldVersion',
    'ts/native-collect#memoNext',
    'ts/native-view#refusals',
  ],
  'what the run has reported, not what it read': [
    'core/native-seam#keptFiles',
    'core/native-seam#nestedReporters',
    'core/native-seam#reporter',
  ],
  "by a rule, a builder, a predicate or a receipt of the caller's: what was said when it was made, never an answer about files":
    [
      'core/cardinality#CARDINALITY_ASSERTERS',
      'core/native-seam#kernelChecks',
      'core/native-seam#nativeReceipts',
      'core/native-seam#probeSignals',
      'core/native-seam#readAtTheCondition',
      'core/native-seam#recipeOf',
      'core/native-seam#waiting',
      'core/native-seam#wrapped',
      'core/owns-empty-discovery#OWNERS',
      'core/undecided#asked',
      'core/undecided#askedPairs',
      'core/undecided#selections',
      'ts/core/engine-marks#broadWarned',
      'ts/core/engine-marks#EMPTY_BY_ENGINE',
      'ts/core/recorded#answeredEach',
      'ts/core/recorded#declared',
      'ts/core/recorded#said',
      'ts/native-collect#expansions',
      'ts/native-collect#matchesTests',
      'ts/native-collect#outcomes',
      'ts/native-collect#plans',
      'ts/native-collect#receipts',
    ],
  'by a node, a type or an answer of one read: another read makes others': [
    'core/native-seam#waiverFiles',
    'ts/core/engine-marks#DECLARED_MISSING',
    'ts/models/arch-function#functionFacts',
    'ts/models/arch-function#functionValues',
    'ts/native-call#byEnd',
    'ts/native-call#bySpan',
    'ts/native-call#placeByEnd',
    'ts/native-call#placeBySpan',
    'ts/native-checker#symbolViews',
    'ts/native-checker#typeViews',
    'ts/native-collect#elementsOver',
    'ts/native-view#compilerNodes',
    'ts/native-view#viewTsconfigs',
  ],
  'by a file, with the text it was read from, and read again where that is another': [
    'ts/models/arch-function#valueOfNode',
    'ts/native-call#fileAnswers',
    'ts/native-call#heldVersions',
    'ts/native-view#heldByPath',
  ],
  "by an engine's handle, which the reset itself drops (`clearNative()`)": [
    'ts/native-collect#sentTo',
    'ts/native-collect#viewsByHandle',
  ],
  'by a ts-morph project or a value the caller holds: which one it is, or how it was made': [
    'core/native-seam#heldIds',
    'ts/core/project#callerHeld',
    'ts/core/project#loadedFrom',
    'ts/core/project#workspaceOf',
    'ts/native-call#batchSizes',
    'ts/native-collect#heldIds',
    'ts/native-readers#makers',
    'ts/native-view#numbersOf',
    'ts/native-view#projectOfStand',
  ],
  "a project's own ts-morph project, which the next `project()` of the tsconfig replaces; a caller who holds the old one is judged by it (bug 1179)":
    ['ts/core/project#ownTsMorph'],
  "a walk of the disk the engine keeps for a caller's project (finding 5350); no rule reads it": [
    'ts/core/disk-set#cache',
  ],
}

describe('every store that outlives `resetProjectCache()` is named by why (bugs 1172, 0176)', () => {
  it('names each, and none that is gone or that the reset reaches', () => {
    // A name on one side only: a new store, to be told of the reset (`registerCacheReset`) or named
    // above by why not; or a line above whose store is gone, or is reached now.
    expect(unreached().outlives).toEqual(Object.values(OUTLIVES).flat().sort())
  })

  it('sees the stores the reset does reach', () => {
    expect(unreached().reached).toEqual(
      expect.arrayContaining([
        'core/native-seam#handles',
        'ts/core/path-universe#cache',
        'ts/core/project#cache',
        'ts/core/project#workspaceCache',
        'ts/native-checker#optionsByTsconfig',
        'ts/native-checker#programs',
        'ts/native-collect#outsideViews',
        'ts/native-view#handedByProject',
      ]),
    )
  })

  it('takes a store no reset names for one that outlives it, however it is written', () => {
    const { kept, reset } = storesOf(`
      const TABLE = new Map([['a', 1]])
      const byPath = new Map<string, WeakRef<object>>()
      let last: string | undefined
      export const listed: string[] = []
      const forgotten = new WeakMap<object, string>()
      const none = new Map<string, string>([])
      const slot = { last: undefined }
      const both = { byName: new Map<string, string>(), size: 1 }
      const SIZES = { small: 1 }
      registerCacheReset(() => { byPath.clear() })
      function clearNative(): void { listed.length = 0 }
      function other(): void { forgotten.delete({}) }
    `)
    expect(kept.filter((name) => !reset.has(name))).toEqual([
      'last',
      'forgotten',
      'none',
      'slot',
      'both',
    ])
  })
})
