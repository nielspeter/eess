/**
 * eess-py's requests reach its engine through the binding's `judge` (plan 0686, task 23): the
 * facts of a file and the resolution of its imports, over the resolution fixture, with an
 * environment as eess-py's host hands it over (ADR-026 clause 1).
 */
import { createRequire } from 'node:module'
import { realpathSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const binding: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')

/** The binding's `judge`, read without a cast (ADR-005). */
function judgeOf(library: unknown): ((request: string) => string) | undefined {
  if (typeof library !== 'object' || library === null || !('judge' in library)) return undefined
  const judge: unknown = library.judge
  if (typeof judge !== 'function') return undefined
  return (request: string): string => {
    const out: unknown = Reflect.apply(judge, library, [request])
    return typeof out === 'string' ? out : ''
  }
}
const judge = judgeOf(binding)

const tree = realpathSync(
  join(
    dirname(fileURLToPath(import.meta.url)),
    '../../../native/conformance/cases/py-resolve/fixture/tree',
  ),
)
const environment = {
  version_info: [3, 12, 0],
  sys_path: ['site', 'site2'],
  builtin_module_names: ['sys'],
  frozen_module_names: ['os'],
  frozen_package_names: [],
  stdlib_module_names: ['os', 'sys', 'json'],
  extension_suffixes: ['.abi3.so', '.so'],
  meta_path_finders: [],
  pth_import_lines: [],
}

/** The judged answer's line, as JSON. */
function said(request: object): unknown {
  if (judge === undefined) throw new Error('the binding exports no judge')
  const answer: unknown = JSON.parse(
    judge(
      JSON.stringify({
        version: 'eess-plan/1',
        dialect: 'eess-py',
        answers: 1,
        cwd: tree,
        ...request,
      }),
    ),
  )
  if (
    typeof answer !== 'object' ||
    answer === null ||
    !('stdout' in answer) ||
    typeof answer.stdout !== 'string'
  ) {
    throw new Error(`not judged: ${JSON.stringify(answer)}`)
  }
  return JSON.parse(answer.stdout)
}

describe('eess-py through the binding (plan 0686, task 23)', () => {
  it('answers the facts of a file and the resolution of its imports', () => {
    const facts = said({ op: 'facts', environment, files: ['root_a/app/core.py'] })
    expect(facts).toHaveProperty(['files', 0, 'file'], 'root_a/app/core.py')
    expect(facts).toHaveProperty(['files', 0, 'facts', 'variables', 0, 'name'], 'VALUE')
    const resolved = said({
      op: 'resolve',
      environment,
      roots: [
        { path: 'root_a', reason: 'given' },
        { path: 'root_b', reason: 'given' },
      ],
      files: ['root_a/app/sub/leaf.py'],
    })
    expect(resolved).toHaveProperty(['files', 0, 'module'], 'app.sub.leaf')
    expect(resolved).toHaveProperty(
      ['files', 0, 'imports', 0, 'resolved', 'submodule', 'module'],
      'app.sub.sibling',
    )
  })
})
