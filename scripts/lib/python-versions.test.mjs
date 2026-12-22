import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { PYTHON_MANIFESTS, writeVersions } from './python-versions.mjs'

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

test("every Python manifest says its npm package's version, and pins each it stands on at its", () => {
  const versions = new Map(
    readdirSync(join(root, 'packages'))
      .map((d) => join(root, 'packages', d, 'package.json'))
      .filter((f) => existsSync(f))
      .map((f) => JSON.parse(readFileSync(f, 'utf8')))
      .map((p) => [p.name, p.version]),
  )
  assert.equal(PYTHON_MANIFESTS.length, 4)
  for (const m of PYTHON_MANIFESTS) {
    const pins = Object.fromEntries(
      Object.entries(m.pins).map(([py, npm]) => [py, versions.get(npm)]),
    )
    const r = writeVersions(readFileSync(join(root, m.file), 'utf8'), versions.get(m.version), pins)
    assert.deepEqual(r.refused, [], m.file)
    assert.deepEqual(r.changes, [], `${m.file}: run node scripts/write-python-versions.mjs`)
  }
})

test("a pin is a dependency changesets knows, so a binding release moves eess-py's version", () => {
  // Without the edge, `changeset version` moves the binding and write-python-versions moves the pin, and
  // eess-py keeps its version: a wheel of the same version pinning another binding, which PyPI's
  // skip-existing never ships (the devops review of tasks 46 to 49).
  const packages = readdirSync(join(root, 'packages'))
    .map((d) => join(root, 'packages', d, 'package.json'))
    .filter((f) => existsSync(f))
    .map((f) => JSON.parse(readFileSync(f, 'utf8')))
  const byName = new Map(packages.map((p) => [p.name, p]))
  let pins = 0
  for (const m of PYTHON_MANIFESTS) {
    for (const npm of Object.values(m.pins)) {
      pins += 1
      const deps = byName.get(m.version)?.dependencies ?? {}
      assert.equal(
        deps[npm],
        byName.get(npm)?.version,
        `${m.version} declares no dependency on ${npm}`,
      )
    }
  }
  assert.equal(pins, 3)
})

test('a release writes the version and the pin, and nothing else', () => {
  const r = writeVersions(manifest, '1.1.0', { 'eess-binding': '1.1.0' })
  assert.deepEqual(r.refused, [])
  assert.deepEqual(r.changes, [
    { what: 'version', from: '1.0.0', to: '1.1.0' },
    { what: 'eess-binding', from: '1.0.3', to: '1.1.0' },
  ])
  assert.equal(
    r.text,
    manifest.replace('version = "1.0.0"', 'version = "1.1.0"').replace('==1.0.3', '==1.1.0'),
  )
  assert.deepEqual(writeVersions(r.text, '1.1.0', { 'eess-binding': '1.1.0' }).changes, [])
})

test('a manifest it cannot read as one is refused by name, not guessed', () => {
  assert.deepEqual(writeVersions('[project]\nname = "x"\n', '1.0.0').refused, [
    '0 lines `version = "…"`, not one',
  ])
  assert.deepEqual(writeVersions(`${manifest}version = "2.0.0"\n`, '1.0.0').refused, [
    '2 lines `version = "…"`, not one',
  ])
  assert.deepEqual(writeVersions(manifest, '1.0.0', { 'eess-md': '1.0.0' }).refused, [
    '0 pins `"eess-md==…"`, not one',
  ])
})
