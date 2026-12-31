/**
 * The first example of each package's README runs, is green over a project that keeps its rules, and finds what it says over one
 * that does not (bug 1289). A README is the package's page on npm, so its first example is the first thing that an adopter runs:
 * eess-mermaid's was refused, for a rule that asserts nothing, and compiled.
 *
 * They stand here, for this package alone has every dialect beside it. eess-py's README has its own, `packages/py/tests/test_docs.py`.
 */
import { spawnSync } from 'node:child_process'
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'

const packages = resolve(import.meta.dirname, '../..')
const readme = (name: string): string => readFileSync(join(packages, name, 'README.md'), 'utf8')

/** The first example in TypeScript of a page, or `undefined` for a page that has none. */
const firstExample = (page: string): string | undefined =>
  /^```(?:ts|typescript)\n([\s\S]*?)^```$/m.exec(page)?.[1]

const CLASSES = `classDiagram
  class BaseRepository
  class OrderRepository {
    <<repository>>
  }
  class NotFoundError
  BaseRepository <|-- OrderRepository
`

/** A small project that keeps the rules of every first example. */
const KEPT = {
  'package.json': '{ "name": "shop", "private": true, "type": "module" }\n',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "strict": true, "types": [] }, "include": ["src"] }\n',
  'src/repositories/base.repository.ts': 'export abstract class BaseRepository {}\n',
  'src/repositories/order.repository.ts': `import { BaseRepository } from './base.repository.js'

export class NotFoundError extends Error {}
export class OrderRepository extends BaseRepository {
  findById(id: string): never {
    throw new NotFoundError(id)
  }
}
`,
  // eess-mermaid's rule is about every class that is named so, and eess-crossvalidate's about every class.
  'docs/architecture.mmd': CLASSES.replace(
    'class BaseRepository\n',
    'class BaseRepository {\n    <<repository>>\n  }\n',
  ),
  'docs/index.md':
    '# Shop\n\nSee [the decision](adr/0001.md), and `src/repositories/base.repository.ts:1`.\n',
  'docs/adr/0001.md': '# Errors have a type\n\n## Context\n\nA caller tells them apart.\n',
  'specs/behaviors/features/checkout.feature':
    'Feature: Checkout\n\n  Scenario: Apply a code\n    Given a code\n\n  Scenario: Apply two codes\n    Given two codes\n',
}

/** Each fault that an example is there to find: the file that holds it, and what the run says of it. */
const FOUND: Record<string, readonly (readonly [string, string, string, string])[]> = {
  ts: [
    [
      'a repository that throws an Error, reported as the page shows it',
      'src/repositories/webhook.repository.ts',
      `import { BaseRepository } from './base.repository.js'

export class WebhookRepository extends BaseRepository {
  findById(id: string): string {
    const result = this.rows.get(id)
    if (!result) {
      throw new Error(\`Webhook '\${id}' not found\`)
    }
    return result
  }

  private readonly rows = new Map<string, string>()
}
`,
      /^```\n(Architecture Violation[\s\S]*?)^```$/m.exec(readme('ts'))?.[1] ?? 'no report shown',
    ],
  ],
  mermaid: [
    [
      'a repository that is not marked',
      'docs/architecture.mmd',
      CLASSES,
      'docs/architecture.mmd:2 — BaseRepository',
    ],
  ],
  md: [
    [
      'a link to nothing',
      'docs/index.md',
      '# Shop\n\nSee [the decision](adr/0002.md).\n',
      'docs/index.md:3',
    ],
    [
      'a pointer past the end of its file',
      'docs/index.md',
      '# Shop\n\nSee [the decision](adr/0001.md), and `src/repositories/base.repository.ts:9`.\n',
      'docs/index.md → src/repositories/base.repository.ts:9',
    ],
    ['a decision with no context', 'docs/adr/0002.md', '# Another\n', 'docs/adr/0002.md:1'],
  ],
  gherkin: [
    [
      'two scenarios of one title',
      'specs/behaviors/features/checkout.feature',
      'Feature: Checkout\n\n  Scenario: Apply a code\n    Given a code\n\n  Scenario: Apply a code\n    Given two codes\n',
      'checkout.feature:6 › Apply a code',
    ],
  ],
  crossvalidate: [
    [
      'a class that the diagram has and the code has not',
      'docs/architecture.mmd',
      `${CLASSES}  class CustomerRepository\n`,
      'CustomerRepository',
    ],
    [
      'a class that the code has and the diagram has not',
      'src/repositories/customer.repository.ts',
      'export class CustomerRepository {}\n',
      'src/repositories/customer.repository.ts:1 — CustomerRepository',
    ],
  ],
}

let dir: string

const write = (name: string, text: string): void => {
  mkdirSync(dirname(join(dir, name)), { recursive: true })
  writeFileSync(join(dir, name), text)
}

/** What a run of the first example of `name`'s README says, and the status it ends with. */
function run(name: string): { status: number | null; said: string } {
  write('example.ts', firstExample(readme(name)) ?? '')
  // On a terminal: a runner of GitHub is told in annotations.
  const env: NodeJS.ProcessEnv = { ...process.env, NO_COLOR: '1' }
  delete env['GITHUB_ACTIONS']
  delete env['CI']
  const ran = spawnSync(process.execPath, ['--no-warnings', 'example.ts'], {
    cwd: dir,
    encoding: 'utf8',
    env,
  })
  return { status: ran.status, said: ran.stdout + ran.stderr }
}

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-readme-1289-')))
  mkdirSync(join(dir, 'node_modules/@nielspeter'), { recursive: true })
  for (const name of Object.keys(FOUND)) {
    symlinkSync(join(packages, name), join(dir, 'node_modules/@nielspeter', `eess-${name}`))
  }
  for (const [name, text] of Object.entries(KEPT)) write(name, text)
})
afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

it('each README with an example in TypeScript is one of these', () => {
  const pages = readdirSync(packages).filter((name) =>
    existsSync(join(packages, name, 'README.md')),
  )
  const withExample = pages.filter((name) => firstExample(readme(name)) !== undefined)
  expect(withExample.sort()).toEqual(Object.keys(FOUND).sort())
})

// Each case starts a Node of its own, which a loaded machine takes its time over.
describe.each(Object.keys(FOUND))('the first example of eess-%s', { timeout: 30_000 }, (name) => {
  it('is green over a project that keeps its rules', () => {
    expect(run(name)).toEqual({ status: 0, said: '' })
  })

  it.each(FOUND[name] ?? [])('finds %s', (_, file, fault, finding) => {
    const kept = Object.entries(KEPT).find(([each]) => each === file)?.[1]
    write(file, fault)
    try {
      const ran = run(name)
      expect(ran.said).toContain(finding)
      expect(ran.status).toBe(1)
    } finally {
      if (kept === undefined) rmSync(join(dir, file))
      else write(file, kept)
    }
  })
})
