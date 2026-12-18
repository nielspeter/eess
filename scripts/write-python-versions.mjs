#!/usr/bin/env node
/**
 * Run by `npm run version-packages` after `changeset version`: each Python distribution's
 * `pyproject.toml` says its npm package's new version, and eess-py's pin on `eess-binding` the
 * binding's (plan 0686; `scripts/lib/python-versions.mjs`). Prints each value it wrote; exits 1,
 * writing nothing, on a manifest it cannot read as one.
 */
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { PYTHON_MANIFESTS, writeVersions } from './lib/python-versions.mjs'

const root = join(import.meta.dirname, '..')
const versions = new Map(
  readdirSync(join(root, 'packages'))
    .map((d) => join(root, 'packages', d, 'package.json'))
    .filter((f) => existsSync(f))
    .map((f) => JSON.parse(readFileSync(f, 'utf8')))
    .map((p) => [p.name, p.version]),
)
const versionOf = (name) => {
  const version = versions.get(name)
  if (version === undefined) {
    console.error(`write-python-versions: no package ${name} under packages/`)
    process.exit(1)
  }
  return version
}
const written = []
const refused = []
for (const m of PYTHON_MANIFESTS) {
  const file = join(root, m.file)
  const pins = Object.fromEntries(Object.entries(m.pins).map(([py, npm]) => [py, versionOf(npm)]))
  const r = writeVersions(readFileSync(file, 'utf8'), versionOf(m.version), pins)
  refused.push(...r.refused.map((why) => `${m.file}: ${why}`))
  if (r.changes.length > 0) written.push({ file, text: r.text, changes: r.changes, name: m.file })
}
if (refused.length > 0) {
  for (const r of refused) console.error(`write-python-versions: ${r}`)
  process.exit(1)
}
for (const w of written) {
  writeFileSync(w.file, w.text)
  for (const c of w.changes)
    console.log(`write-python-versions: ${w.name}: ${c.what} ${c.from} -> ${c.to}`)
}
console.log(`write-python-versions: ${written.length} manifest(s) written`)
