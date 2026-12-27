import { afterEach, describe, expect, it, vi } from 'vitest'
import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ArchRuleError, diffAware } from '@nielspeter/eess'
import { corpus, links } from '../src/index.js'
import { tree } from './helpers/tree.js'

/**
 * Bug 0812 through eess-md: the kernel's one diff filter took the text git writes for a name it
 * quotes (`"caf\303\251.md"`) as the changed file's path, so a finding in that document was dropped.
 * `core.quotePath` is git's default, set in the repository so a developer's own cannot hide it.
 */
const before = process.cwd()

afterEach(() => {
  process.chdir(before)
  vi.unstubAllEnvs()
})

/** The documents with a finding that `check()` reports, diffed against `main`. */
function reported(dir: string): string[] {
  try {
    links(corpus({ cwd: dir, roots: ['**/*.md'] }))
      .should()
      .resolve()
      .check({ diff: diffAware('main') })
  } catch (error) {
    if (error instanceof ArchRuleError) return error.violations.map((v) => v.file)
    throw error
  }
  return []
}

describe('check({ diff: diffAware() }) over a document whose name git quotes (bug 0812)', () => {
  it('keeps the finding in the changed document and drops the one in the other', () => {
    // Without git's own variables, so a hook that runs the suite cannot point git at its repository.
    for (const name of Object.keys(process.env)) {
      if (name.startsWith('GIT_')) vi.stubEnv(name, undefined)
    }
    const dir = tree({ 'old.md': '[gone](./gone.md)\n' })
    const committer = ['user.name=eess-test', 'user.email=eess-test@example.invalid']
    const config = [...committer, 'commit.gpgsign=false', 'core.hooksPath=/dev/null']
    const git = (...args: string[]) =>
      execFileSync('git', [...config.flatMap((c) => ['-c', c]), ...args], {
        cwd: dir,
        stdio: 'pipe',
      })
    git('init', '-q', '-b', 'main')
    git('config', 'core.quotePath', 'true')
    git('add', '-A')
    git('commit', '-q', '-m', 'main')
    git('checkout', '-q', '-b', 'feature')
    writeFileSync(join(dir, 'café.md'), '[gone](./gone.md)\n')
    git('add', '-A')
    git('commit', '-q', '-m', 'feature')
    process.chdir(dir)
    expect(reported(process.cwd())).toEqual([join(process.cwd(), 'café.md')])
  })
})
