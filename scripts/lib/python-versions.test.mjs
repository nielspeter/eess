import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { PYTHON_MANIFESTS, pythonRange, wanted, writeVersions } from './python-versions.mjs'

const root = join(import.meta.dirname, '..', '..')

const manifest = [
  '[project]',
  'name = "eess-py"',
  'version = "1.0.0"',
  'dependencies = ["eess-binding==1.0.3"]',
  '',
  '[tool.other]',
  'target-version = "py312"',
  '',
].join('\n')

const packages = new Map(
  readdirSync(join(root, 'packages'))
    .map((d) => join(root, 'packages', d, 'package.json'))
    .filter((f) => existsSync(f))
    .map((f) => JSON.parse(readFileSync(f, 'utf8')))
    .map((p) => [p.name, p]),
)

test("every Python manifest says its npm package's version, and asks for what it stands on as that does", () => {
  assert.equal(PYTHON_MANIFESTS.length, 8)
  for (const m of PYTHON_MANIFESTS) {
    const { version, asks, refused } = wanted(m, packages)
    const r = writeVersions(readFileSync(join(root, m.file), 'utf8'), version, asks)
    assert.deepEqual([...refused, ...r.refused], [], m.file)
    assert.deepEqual(r.changes, [], `${m.file}: run node scripts/write-python-versions.mjs`)
  }
})

test('the kernel alone pins the binding, and a dialect takes a range of the kernel', () => {
  // Two dialects that pin one kernel each cannot be installed together once one of them is released
  // without the other, and pip then keeps both on the older engine (the review of task 82's part a, finding 8).
  const asked = PYTHON_MANIFESTS.flatMap((m) =>
    Object.entries(wanted(m, packages).asks).map(([on, range]) => [
      m.version,
      on,
      range.slice(0, 2),
    ]),
  )
  assert.deepEqual(asked, [
    ['@nielspeter/eess', 'eess-binding', '=='],
    ['@nielspeter/eess-md', 'eess', '>='],
    ['@nielspeter/eess-gherkin', 'eess', '>='],
    ['@nielspeter/eess-mermaid', 'eess', '>='],
    ['@nielspeter/eess-crossvalidate', 'eess', '>='],
    ['@nielspeter/eess-crossvalidate', 'eess-gherkin', '>='],
    ['@nielspeter/eess-crossvalidate', 'eess-md', '>='],
    ['eess-py', 'eess', '>='],
  ])
})

test("npm's ranges in Python's words", () => {
  assert.equal(pythonRange('1.0.4'), '==1.0.4')
  assert.equal(pythonRange('^1.0.4'), '>=1.0.4,<2')
  assert.equal(pythonRange('^12.3.0'), '>=12.3.0,<13')
  assert.equal(pythonRange('^0.3.1'), '>=0.3.1,<0.4')
  assert.equal(pythonRange('>=1.0.4'), '>=1.0.4')
  for (const other of [
    '^0.0.3',
    '>=1.0.5 <2',
    '>1.0.5',
    '~1.0.4',
    '^1',
    '*',
    '^1.0.4-rc.1',
    undefined,
  ])
    assert.equal(pythonRange(other), undefined, other)
  const eess = (range) => new Map([['x', { version: '1.0.0', dependencies: { k: range } }]])
  assert.deepEqual(wanted({ version: 'x', on: { eess: 'k' } }, eess('~1.0.4')).refused, [
    'x depends on k by ~1.0.4, neither a version nor one after `^` or `>=`',
  ])
  assert.deepEqual(wanted({ version: 'x', on: { eess: 'k' } }, new Map()).refused, [
    'no package x under packages/',
  ])
})

test('a release writes the version and what it asks for, and nothing else', () => {
  const r = writeVersions(manifest, '1.1.0', { 'eess-binding': '==1.1.0' })
  assert.deepEqual(r.refused, [])
  assert.deepEqual(r.changes, [
    { what: 'version', from: '1.0.0', to: '1.1.0' },
    { what: 'eess-binding', from: '==1.0.3', to: '==1.1.0' },
  ])
  assert.equal(
    r.text,
    manifest.replace('version = "1.0.0"', 'version = "1.1.0"').replace('==1.0.3', '==1.1.0'),
  )
  assert.deepEqual(writeVersions(r.text, '1.1.0', { 'eess-binding': '==1.1.0' }).changes, [])
  const ranged = writeVersions(r.text, '1.1.0', { 'eess-binding': '>=1.1.0,<2' })
  assert.match(ranged.text, /^dependencies = \["eess-binding>=1\.1\.0,<2"\]$/m)
  assert.deepEqual(
    writeVersions(ranged.text, '1.1.0', { 'eess-binding': '>=1.1.0,<2' }).changes,
    [],
  )
})

test('a manifest it cannot read as one is refused by name, not guessed', () => {
  assert.deepEqual(writeVersions('[project]\nname = "x"\n', '1.0.0').refused, [
    '0 lines `version = "…"`, not one',
  ])
  assert.deepEqual(writeVersions(`${manifest}version = "2.0.0"\n`, '1.0.0').refused, [
    '2 lines `version = "…"`, not one',
  ])
  assert.deepEqual(writeVersions(manifest, '1.0.0', { 'eess-md': '==1.0.0' }).refused, [
    '0 dependencies on `eess-md`, not one',
  ])
})
