#!/usr/bin/env node
/**
 * Step 3a of a release, run by `npm run version-packages` after `changeset version`: every
 * workspace package's peer on another workspace package (eess-crossvalidate's four dialects) gets
 * the floor `>=<the version this release ships>`. See `scripts/lib/peer-floors.mjs`.
 *
 * Run: `node scripts/raise-peer-floors.mjs`. Prints each floor it moved; exits 1, writing nothing,
 * on a peer range that is not a single `>=` floor.
 */
import { readFileSync, readdirSync, existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { raisePeerFloors } from './lib/peer-floors.mjs'

const packagesDir = join(import.meta.dirname, '..', 'packages')
const files = readdirSync(packagesDir)
  .map((d) => join(packagesDir, d, 'package.json'))
  .filter((f) => existsSync(f))
const manifests = files.map((f) => JSON.parse(readFileSync(f, 'utf8')))
const { changes, refused } = raisePeerFloors(manifests)
if (refused.length > 0) {
  for (const r of refused) console.error(`raise-peer-floors: ${r}`)
  process.exit(1)
}
const moved = new Set(changes.map((c) => c.pkg))
manifests.forEach((m, i) => {
  if (moved.has(m.name)) writeFileSync(files[i], JSON.stringify(m, null, 2) + '\n')
})
for (const c of changes) console.log(`raise-peer-floors: ${c.pkg}: ${c.peer} ${c.from} -> ${c.to}`)
console.log(`raise-peer-floors: ${changes.length} floor(s) raised`)
