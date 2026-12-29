// The parts of the coverage run: `node --test code-coverage/parts.test.mjs`, in the job `coverage`.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { PARTS, REST, filterOf, problemsOf, ranIn, readRecords, targetsOf } from './parts.mjs'

const pkg = (name, targets) => ({
  id: `path+${name}`,
  name,
  manifest_path: `/w/crates/${name}/Cargo.toml`,
  targets: targets.map(([kind, target, src, runs = true]) => ({
    kind: [kind],
    name: target,
    src_path: `/w/crates/${name}/${src}`,
    test: runs,
  })),
})
const metadata = (() => {
  const packages = [
    pkg('md', [
      ['lib', 'md', 'src/lib.rs'],
      ['bin', 'md', 'src/main.rs'],
      ['test', 'gates', 'tests/gates.rs'],
      ['test', 'cases', 'tests/cases.rs'],
      ['custom-build', 'build-script-build', 'build.rs', false],
      ['example', 'show', 'examples/show.rs', false],
    ]),
    pkg('py', [
      ['lib', 'py', 'src/lib.rs'],
      ['test', 'laws', 'tests/laws/main.rs'],
      ['test', 'cases', 'tests/cases.rs'],
    ]),
    pkg('host', [['cdylib', 'host', 'src/lib.rs']]),
  ]
  return { packages, workspace_members: packages.map((p) => p.id) }
})()
const targets = targetsOf(metadata, ['host'])
const named = { gates: ['gates'], laws: ['laws'] }
const parts = ['gates', 'laws', REST]
const fileOf = (key) => `build/${key.replace(/\W+/g, '-')}/0a/out/x`
const record = (part, keys) => ({
  part,
  ran: keys.map((key) => ({ key, file: fileOf(key) })),
  profiles: 3,
  profileBytes: 10,
  objects: keys.map(fileOf),
})
const ranToo = (r, key) => { r.ran.push({ key, file: fileOf(key) }); r.objects.push(fileOf(key)) }
const whole = () => [
  record('gates', ['md tests/gates.rs']),
  record('laws', ['py tests/laws/main.rs']),
  record(REST, ['md src/lib.rs', 'md src/main.rs', 'md tests/cases.rs', 'py src/lib.rs', 'py tests/cases.rs']),
]
const problems = (records) => problemsOf(targets, records, parts)

test('the list is what Cargo tests of the crates not left out', () => {
  assert.deepEqual(targets.map((t) => t.key).sort(), whole().flatMap((r) => r.ran.map((t) => t.key)).sort())
  assert.throws(() => targetsOf(metadata, ['hots']), /left out, but not in the workspace: hots/)
})

test('a part runs the tests it names, and the rest every other target', () => {
  assert.deepEqual(filterOf('laws', targets, named), ['--test', 'laws'])
  assert.deepEqual(filterOf(REST, targets, named), ['--lib', '--bins', '--test', 'cases'])
  assert.throws(() => filterOf('law', targets, named), /no part "law": gates, laws, rest/)
  assert.throws(() => filterOf(REST, targets, { laws: ['lawz'] }), /no integration test: lawz/)
})

test('what ran is read from the lines Cargo prints, coloured or not', () => {
  const output = [
    '     Running unittests src/lib.rs (target/quick/build/eess-md-native/26cbee4b94c5ed50/out/eess_md_native-26cbee4b94c5ed50)',
    'test a_test_that_says::Running ... ok',
    '\x1b[1m\x1b[92m     Running\x1b[0m tests/seam/main.rs (/w/target/quick/build/eess-seam/55267fa2c31f7e52/out/seam-55267fa2c31f7e52)',
  ].join('\n')
  assert.deepEqual(ranIn(output), [
    { key: 'eess-md-native src/lib.rs', file: 'build/eess-md-native/26cbee4b94c5ed50/out/eess_md_native-26cbee4b94c5ed50' },
    { key: 'eess-seam tests/seam/main.rs', file: 'build/eess-seam/55267fa2c31f7e52/out/seam-55267fa2c31f7e52' },
  ])
  assert.deepEqual(ranIn('     Running tests/a.rs (target/quick/deps/a-26cbee4b94c5ed50)'), [])
})

test('every target in one part is no problem', () => {
  assert.deepEqual(problems(whole()), [])
})

test('a target that ran in no part is named', () => {
  const records = whole()
  records[2].ran = records[2].ran.filter((t) => t.key !== 'md tests/cases.rs')
  assert.deepEqual(problems(records), ['md tests/cases.rs: ran in no part'])
})

test('a target that ran in two parts is named, with both', () => {
  const records = whole()
  ranToo(records[2], 'md tests/gates.rs')
  assert.deepEqual(problems(records), ['md tests/gates.rs: ran 2 times (gates, rest)'])
})

test('a target Cargo does not list is another tree\'s', () => {
  const records = whole()
  ranToo(records[0], 'md tests/old.rs')
  assert.deepEqual(problems(records), ['md tests/old.rs: ran in gates, and Cargo lists no such target'])
})

test('a part that handed over nothing is named, with every target it owed', () => {
  assert.deepEqual(problems(whole().slice(1)), [
    'the part "gates" handed over no record: it failed or was cancelled, or it ran more than a day ago ' +
      '(what a part hands over is kept for one day: rerun all jobs then, not the failed ones)',
    'md tests/gates.rs: ran in no part',
  ])
  assert.equal(problems([]).length, parts.length + targets.length)
})

test('a part without profiles or objects is named, and so is a record twice or of no part', () => {
  const of = (change) => problems(whole().map((r) => (r.part === 'laws' ? { ...r, ...change } : r)))
  assert.deepEqual(of({ profiles: 0 }), ['the part "laws" collected no profiles'])
  assert.deepEqual(of({ profiles: undefined }), ['the part "laws" collected no profiles'])
  assert.deepEqual(of({ profileBytes: 0 }), ['the part "laws" handed over no profile'])
  assert.deepEqual(of({ objects: [] }), ['the part "laws" handed over 0 of the 1 test executables it ran'])
  assert.deepEqual(problems([...whole(), record('laws', [])]), ['the part "laws" handed over 2 records'])
  assert.deepEqual(problems([...whole(), record('law', [])]), ['a record of "law", which is no part'])
})

test('a workspace with no test target is no pass', () => {
  assert.deepEqual(problemsOf([], []).at(-1), 'Cargo lists no test target')
  assert.equal(PARTS.at(-1), REST)
})

// A tar of nothing is a file of some bytes, so its size says nothing of what is in it.
test('the executables of a part are counted in its archive: none, one of two, all, no archive', () => {
  const folder = mkdtempSync(join(tmpdir(), 'coverage-parts-'))
  try {
    const keys = ['py src/lib.rs', 'py tests/laws/main.rs']
    const { objects, profileBytes, ...told } = record('laws', keys)
    writeFileSync(join(folder, 'laws.json'), JSON.stringify(told))
    writeFileSync(join(folder, 'laws.profraw'), 'counts')
    const pack = (files) => {
      for (const f of files) { mkdirSync(join(folder, 'quick', dirname(f)), { recursive: true }); writeFileSync(join(folder, 'quick', f), '') }
      mkdirSync(join(folder, 'quick'), { recursive: true })
      const list = join(folder, 'list')
      writeFileSync(list, files.map((f) => `${f}\n`).join(''))
      execFileSync('tar', ['-C', join(folder, 'quick'), '--zstd', '-cf', join(folder, 'laws.tar.zst'), `--files-from=${list}`])
    }
    const found = () => problemsOf(targets, readRecords(folder), ['laws']).filter((p) => p.startsWith('the part'))
    const short = (n) => [`the part "laws" handed over ${n} of the 2 test executables it ran`]
    assert.deepEqual(found(), short(0))
    pack([])
    assert.deepEqual(found(), short(0))
    pack([objects[0]])
    assert.deepEqual(found(), short(1))
    pack(objects)
    assert.deepEqual(found(), [])
  } finally { rmSync(folder, { recursive: true }) }
})
