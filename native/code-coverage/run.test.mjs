// What run.sh refuses, and what it lets run at once (bug 1230), with a `cargo` and a `systemd-run` of the
// test's own first on its path: nothing is built and nothing is instrumented here.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, beforeEach, test } from 'node:test'
import { fileURLToPath } from 'node:url'

const RUN = fileURLToPath(new URL('./run.sh', import.meta.url))
let home
const log = () => (existsSync(join(home, 'log')) ? readFileSync(join(home, 'log'), 'utf8').trim().split('\n') : [])

beforeEach(() => {
  home = mkdtempSync(join(tmpdir(), 'eess-coverage-run-'))
  const bin = join(home, '.cargo', 'bin')
  mkdirSync(bin, { recursive: true })
  const stub = (name, body) => {
    writeFileSync(join(bin, name), `#!/usr/bin/env bash\n${body}\n`)
    chmodSync(join(bin, name), 0o755)
  }
  stub('cargo', `if [ "$1" = llvm-cov ]; then echo 'export __CARGO_LLVM_COV_RUSTC_WRAPPER=1'; exit 0; fi
echo "begin jobs=\${CARGO_BUILD_JOBS:-none} ceiling=\${IN_SCOPE:-none}" >> '${home}/log'; sleep "\${BUILD_SECONDS:-0}"; echo end >> '${home}/log'`)
  stub('systemd-run', `while [ "\${1#-}" != "$1" ]; do [ "$1" = -p ] && { echo "$2" >> '${home}/ceiling'; shift; }; shift; done
IN_SCOPE=yes exec "$@"`)
})
afterEach(() => rmSync(home, { recursive: true, force: true }))

/** What the shell that runs these tests may hold, and what each test says for itself. */
const NOT_OURS = [
  '__CARGO_LLVM_COV_RUSTC_WRAPPER',
  'CARGO_LLVM_COV_SHOW_ENV',
  'RUSTC_WRAPPER',
  'XDG_CACHE_HOME',
  'CI',
  'CARGO_BUILD_JOBS',
  'RUST_TEST_THREADS',
  'EESS_COVERAGE_CEILING',
]

/** One `run.sh tests`, with a build folder of its own as each worktree has. */
const run = (name, more = {}) =>
  new Promise((resolve) => {
    const env = { ...process.env }
    for (const name of NOT_OURS) delete env[name]
    const child = spawn(RUN, ['tests'], {
      env: { ...env, HOME: home, COVERAGE_TARGET: join(home, name), COVERAGE_OUT: join(home, name, 'out'), ...more },
    })
    let err = ''
    child.stderr.on('data', (d) => (err += d))
    child.stdout.resume()
    child.on('close', (code) => resolve({ code, err }))
  })

test('a shell that is instrumented already is refused, and cargo is not called', async () => {
  for (const inside of [{ __CARGO_LLVM_COV_RUSTC_WRAPPER: '1' }, { CARGO_LLVM_COV_SHOW_ENV: '1' }, { RUSTC_WRAPPER: '/bin/cargo-llvm-cov' }]) {
    const { code, err } = await run('a', inside)
    assert.equal(code, 2)
    assert.match(err, /instrumented already/)
  }
  assert.deepEqual(log(), [])
})

test('two runs started at once follow each other', async () => {
  const both = await Promise.all([run('a', { BUILD_SECONDS: '2' }), run('b', { BUILD_SECONDS: '2' })])
  assert.deepEqual(both.map(({ code }) => code), [0, 0])
  assert.deepEqual(log().map((line) => line.split(' ')[0]), ['begin', 'end', 'begin', 'end'])
  assert.equal(both.filter(({ err }) => /another coverage run/.test(err)).length, 1)
})

test('outside CI a run has a ceiling and four jobs, and in CI the machine is its own', async () => {
  await run('a')
  assert.deepEqual(log()[0], 'begin jobs=4 ceiling=yes')
  const ceiling = readFileSync(join(home, 'ceiling'), 'utf8')
  assert.match(ceiling, /TasksMax=\d+/)
  assert.match(ceiling, /MemoryMax=\d+G/)
  rmSync(join(home, 'ceiling'))
  rmSync(join(home, 'log'))
  await run('b', { CI: 'true' })
  assert.deepEqual(log()[0], 'begin jobs=none ceiling=none')
  assert.equal(existsSync(join(home, 'ceiling')), false)
})
