#!/usr/bin/env node
/**
 * Step 3b of a release, run by `npm run version-packages` after `changeset version`: each README
 * Packages row's Status cell says the `major.minor` of the version this release ships, as
 * `spec/readme-status-matches-version` asks. See `scripts/lib/readme-status.mjs`.
 *
 * Run: `node scripts/write-readme-status.mjs`. Prints each cell it wrote; exits 1, writing
 * nothing, on a cell it cannot write or a README without the table. The file is written through
 * the repository's Prettier, so `format:check` passes whatever the new cells' width.
 */
import { readFileSync, readdirSync, existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import * as prettier from 'prettier'
import { writeStatusCells } from './lib/readme-status.mjs'

const root = join(import.meta.dirname, '..')
const packagesDir = join(root, 'packages')
const packages = readdirSync(packagesDir)
  .map((d) => join(packagesDir, d, 'package.json'))
  .filter((f) => existsSync(f))
  .map((f) => JSON.parse(readFileSync(f, 'utf8')))
const readme = join(root, 'README.md')
const { text, changes, refused } = writeStatusCells(readFileSync(readme, 'utf8'), packages)
if (refused.length > 0) {
  for (const r of refused) console.error(`write-readme-status: ${r}`)
  process.exit(1)
}
if (changes.length > 0) {
  const options = (await prettier.resolveConfig(readme)) ?? {}
  writeFileSync(readme, await prettier.format(text, { ...options, filepath: readme }))
}
for (const c of changes) console.log(`write-readme-status: ${c.pkg}: ${c.from} -> ${c.to}`)
console.log(`write-readme-status: ${changes.length} Status cell(s) written`)
