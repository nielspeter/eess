/**
 * One body walk per (node, kind), shared across matchers.
 *
 * `findMatchesByKind` walks a body with `getDescendantsOfKind(kind)` and then
 * filters with the matcher. The walk is a function of the node and the kind;
 * only the filter differs. So N matchers over one body did N identical
 * traversals — and `agentGuardrails` emits one `functions()` rule per banned
 * API, which is exactly that shape.
 *
 * Measured on this repository (530 files), eight banned APIs: **8,504 walk
 * requests become 1,063 real traversals** — the ratio is the stable figure, and
 * wall clock landed between 16 and 23 ms against 88 ms across three
 * reproductions. Identical findings. The element cache from plan 0075 does not
 * help here; it removed the redundant *collection* of the functions and left the
 * body walks in place. `findMatchesBroad` remains uncached and its marginal rule
 * costs ~57 ms — see the module docstring for why that is filed, not done.
 *
 * ## The invalidation is the dangerous part, and a node key alone is unsafe
 *
 * Measured before the cache was written:
 *
 *     f.getDescendantsOfKind(CallExpression)   -> 1 call
 *     f.addStatements('eval("z")')
 *     same f object = true, f.wasForgotten() = false
 *     f.getDescendantsOfKind(CallExpression)   -> 2 calls
 *
 * A function node **survives an edit to its own body and is not forgotten**, so
 * a `WeakMap<Node, …>` serves the pre-edit list — the same trap plan 0076 found
 * one level up with `SourceFile`, except `Node` has no `onModified` to escape it.
 * Entries are therefore grouped by source file and dropped when that file
 * changes. A count assertion cannot see staleness, so the mutation tests below
 * are the ones that matter.
 */
import { describe, it, expect, afterEach } from 'vitest'
import { Project, SyntaxKind } from 'ts-morph'
import { functions } from '../../src/index.js'
import { call, expression } from '../../src/helpers/matchers.js'
import { resetProjectCache } from '../../src/core/project.js'
import type { ArchProject } from '../../src/core/project.js'

/**
 * `Object.getPrototypeOf` is typed `any`, which ADR-005 bars from flowing on.
 */
function protoOf(value: object): object | null {
  const next: unknown = Object.getPrototypeOf(value)
  return typeof next === 'object' && next !== null ? next : null
}

let restore: (() => void) | undefined
afterEach(() => {
  restore?.()
  restore = undefined
  resetProjectCache()
})

/**
 * Count real `getDescendantsOfKind` traversals while `run` executes.
 *
 * The owner prototype is found by walking the chain, not by assuming a depth —
 * `Node.prototype` is five levels above a `SourceFile` instance and patching a
 * nearer level counts only the calls made on source files. Plan 0075 recorded a
 * wrong-by-8,424 conclusion from exactly that mistake.
 */
function countMethod(name: 'getDescendantsOfKind' | 'getDescendants', run: () => void): number {
  // A THROWAWAY project for the probe, not the one under measurement. Creating a
  // file in the caller's project with `overwrite: true` fires `onModified`, so the
  // harness silently invalidated the file it was measuring — measured: pointing
  // the probe at an existing path reds the very first test.
  const sample = new Project({ useInMemoryFileSystem: true }).createSourceFile(
    '/__probe.ts',
    'const a = 1',
  )
  // The owner prototype is found by WALKING the chain, not by assuming a depth:
  // `Node.prototype` is five levels above a `SourceFile` instance and patching a
  // nearer level counts only the calls made on source files. Plan 0075 recorded a
  // wrong-by-8,424 conclusion from exactly that mistake.
  let proto: object | null = protoOf(sample)
  while (proto !== null && !Object.prototype.hasOwnProperty.call(proto, name)) {
    proto = protoOf(proto)
  }
  if (proto === null) throw new Error(`no prototype owns ${name}`)
  const owner: object = proto
  const descriptor = Object.getOwnPropertyDescriptor(owner, name)
  if (descriptor === undefined) throw new Error('no descriptor')
  const original: unknown = descriptor.value
  if (typeof original !== 'function') throw new Error('not a function')

  let count = 0
  const spy = function (this: unknown, ...args: unknown[]): unknown {
    count += 1
    return Reflect.apply(original, this, args)
  }
  Object.defineProperty(owner, name, { ...descriptor, value: spy })
  restore = () => {
    Object.defineProperty(owner, name, descriptor)
  }
  run()
  restore()
  restore = undefined
  return count
}

/** Counts the by-kind walk. */
function countWalks(_project: Project, run: () => void): number {
  return countMethod('getDescendantsOfKind', run)
}

/** The same harness, for the kind-independent `getDescendants`. */
function countBroadWalks(_project: Project, run: () => void): number {
  return countMethod('getDescendants', run)
}

describe('the broad walk is shared too', () => {
  it('is actually wired into findMatchesBroad, not merely available', () => {
    // The wiring, through the RULE path, with the violations captured inside the
    // measurement — `0` is also what a rule that analysed nothing reports. This
    // is the shape the last review showed was missing for the by-kind half.
    const tsMorphProject = new Project({ useInMemoryFileSystem: true })
    tsMorphProject.createSourceFile(
      '/src/parse.ts',
      'export function a() { JSON.parse("{}") }\nexport function b() { const x = 1; return x }',
    )
    const project: ArchProject = {
      tsConfigPath: '/tsconfig.json',
      _project: tsMorphProject,
      getSourceFiles: () => tsMorphProject.getSourceFiles(),
    }

    // Warm with one broad matcher, then measure a second over the same bodies.
    functions(project)
      .should()
      .notContain(expression(/JSON\.parse\(/))
      .violations()

    let seen: string[] = []
    const walks = countBroadWalks(tsMorphProject, () => {
      seen = functions(project)
        .should()
        .notContain(expression(/JSON\.stringify\(/))
        .violations()
        .map((v) => v.element)
    })

    expect(seen).toEqual([])
    expect(walks).toBe(0)
  })
})

describe('a forgotten descendant does not become a crash', () => {
  it('re-walks when the cached nodes were forgotten under it', () => {
    /**
     * The regression review caught, measured against `main` through the rule
     * path: 1 violation before this cache, `InvalidOperationError` after.
     *
     * `node.forget()` and `forgetNodesCreatedInBlock()` forget nodes without
     * modifying the file, so `onModified` never fires. The KEY node stays live
     * and unforgotten while the walked DESCENDANTS are gone — which is why an
     * early `node.wasForgotten()` check (what shipped first) guarded the
     * harmless case and missed this one.
     */
    const tsMorphProject = new Project({ useInMemoryFileSystem: true })
    const file = tsMorphProject.createSourceFile('/src/a.ts', 'export function f() { eval("x") }')
    const project: ArchProject = {
      tsConfigPath: '/tsconfig.json',
      _project: tsMorphProject,
      getSourceFiles: () => tsMorphProject.getSourceFiles(),
    }
    const run = (): number =>
      functions(project).should().notContain(call('eval')).violations().length

    expect(run()).toBe(1)
    file.getDescendantsOfKind(SyntaxKind.CallExpression)[0]?.forget()

    // Must not throw, and must still find it — this is `main`'s behaviour.
    expect(run()).toBe(1)
  })

  it('does not fix forgetNodesCreatedInBlock, which was already broken', () => {
    /**
     * Honest attribution, because the first version of this test asserted a fix
     * nobody made. Measured on BOTH sides: a rule re-run after
     * `forgetNodesCreatedInBlock` throws on `main` too, so this cache neither
     * causes nor cures it. The cause is one layer up — plan 0075's element cache
     * retains the `ArchFunction` wrappers created inside the block, and those are
     * what the next run reads.
     *
     * Pinned as a throw rather than left unstated, so that if someone fixes the
     * element cache this test tells them the behaviour changed rather than
     * leaving a silent difference between the two forget APIs.
     */
    const tsMorphProject = new Project({ useInMemoryFileSystem: true })
    tsMorphProject.createSourceFile('/src/a.ts', 'export function f() { eval("x") }')
    const project: ArchProject = {
      tsConfigPath: '/tsconfig.json',
      _project: tsMorphProject,
      getSourceFiles: () => tsMorphProject.getSourceFiles(),
    }
    const run = (): number =>
      functions(project).should().notContain(call('eval')).violations().length

    tsMorphProject.forgetNodesCreatedInBlock(() => {
      expect(run()).toBe(1)
    })

    expect(() => run()).toThrow(/removed or forgotten/)
    // And the escape hatch works, which is the part that IS this cache's business.
    resetProjectCache()
    expect(run()).toBe(1)
  })
})

describe('the rule that pays for it', () => {
  it('is actually wired into body-traversal, not merely available', () => {
    /**
     * The gap sabotage found: every other test here calls `descendantsOfKind`
     * directly, so reverting `findMatchesByKind` to `node.getDescendantsOfKind`
     * left them all green while removing the entire benefit. This asserts the
     * wiring by counting real traversals through the RULE path.
     *
     * Two matchers over the same bodies: uncached that is two walks per function
     * body, cached it is one.
     */
    const tsMorphProject = new Project({ useInMemoryFileSystem: true })
    tsMorphProject.createSourceFile(
      '/src/danger.ts',
      'export function a() { eval("x") }\nexport function b() { console.log(1) }',
    )
    const project: ArchProject = {
      tsConfigPath: '/tsconfig.json',
      _project: tsMorphProject,
      getSourceFiles: () => tsMorphProject.getSourceFiles(),
    }

    // Warm: the first matcher pays for the walk either way, and this test is
    // about the second.
    functions(project).should().notContain(call('eval')).violations()

    // The violations are captured INSIDE the measurement, because `0 walks` is
    // also what a rule path that analysed nothing reports. Review verified two
    // reverts — `searchFunctionBody` returning no body, and `findMatchesInNode`
    // returning `[]` — that left this test green with the count alone.
    let seen: string[] = []
    const walks = countWalks(tsMorphProject, () => {
      seen = functions(project)
        .should()
        .notContain(call('console.log'))
        .violations()
        .map((v) => v.element)
    })

    expect(seen).toEqual(['b'])
    // Zero: every body was walked by the warm-up. Uncached this is one per
    // function body, and the assertion reds.
    expect(walks).toBe(0)
  })

  it('reports the same violations cached as uncached', () => {
    // The behavioural contract: the whole point is that nothing observable
    // changes. Two matchers over the same bodies, the second served from cache.
    const tsMorphProject = new Project({ useInMemoryFileSystem: true })
    tsMorphProject.createSourceFile(
      '/src/danger.ts',
      'export function a() { eval("x") }\nexport function b() { console.log(1) }\nexport function c() { eval("y"); console.log(2) }',
    )
    const project: ArchProject = {
      tsConfigPath: '/tsconfig.json',
      _project: tsMorphProject,
      getSourceFiles: () => tsMorphProject.getSourceFiles(),
    }

    const evals = functions(project).should().notContain(call('eval')).violations()
    const logs = functions(project).should().notContain(call('console.log')).violations()
    // Second pass, now fully warm — must be identical, not merely the same size.
    const evalsAgain = functions(project).should().notContain(call('eval')).violations()

    expect(evals.map((v) => v.element).sort()).toEqual(['a', 'c'])
    expect(logs.map((v) => v.element).sort()).toEqual(['b', 'c'])
    expect(evalsAgain.map((v) => v.element).sort()).toEqual(evals.map((v) => v.element).sort())
  })
})
