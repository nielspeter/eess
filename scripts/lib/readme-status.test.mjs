import { test } from 'node:test'
import assert from 'node:assert/strict'
import { writeStatusCells } from './readme-status.mjs'

const readme = [
  '# eess',
  '',
  '## Packages',
  '',
  '| Package                               | What it validates | Status |',
  '| ------------------------------------- | ----------------- | ------ |',
  '| [`@nielspeter/eess`](./packages/core) | The kernel        | 0.12.x |',
  '| [`@nielspeter/eess-md`](./packages/md) | Markdown          | 0.9.x  |',
  '| [`@nielspeter/eess-ts`](./packages/ts) | TypeScript        | 0.16.x |',
  '| `some-other-package`                  | Not ours          | 2.3.x  |',
  '',
  'Each dialect depends only on the kernel.',
  '',
].join('\n')

const family = (ts = '1.0.0') => [
  { name: '@nielspeter/eess', version: '1.0.0' },
  { name: '@nielspeter/eess-md', version: '1.0.0' },
  { name: '@nielspeter/eess-ts', version: ts },
]

test('after changeset version, each Status cell names the major.minor the release ships', () => {
  const { text, changes, refused } = writeStatusCells(readme, family())
  assert.deepEqual(refused, [])
  assert.deepEqual(
    changes.map((c) => `${c.pkg} ${c.from} -> ${c.to}`),
    [
      '@nielspeter/eess 0.12.x -> 1.0.x',
      '@nielspeter/eess-md 0.9.x -> 1.0.x',
      '@nielspeter/eess-ts 0.16.x -> 1.0.x',
    ],
  )
  const rows = text.split('\n').slice(6, 9)
  assert.deepEqual(rows, [
    '| [`@nielspeter/eess`](./packages/core) | The kernel        | 1.0.x  |',
    '| [`@nielspeter/eess-md`](./packages/md) | Markdown          | 1.0.x  |',
    '| [`@nielspeter/eess-ts`](./packages/ts) | TypeScript        | 1.0.x  |',
  ])
})

test('a cell that already holds the major.minor is kept, as a patch release keeps it', () => {
  const { text, changes } = writeStatusCells(readme, [
    { name: '@nielspeter/eess', version: '0.12.3' },
  ])
  assert.deepEqual(changes, [])
  assert.equal(text, readme)
})

test('a row naming no workspace package, and the text around the table, are left as they are', () => {
  const { text } = writeStatusCells(readme, family())
  const before = readme.split('\n')
  const after = text.split('\n')
  assert.equal(after.length, before.length)
  for (const i of [0, 1, 2, 3, 4, 5, 9, 10, 11, 12]) assert.equal(after[i], before[i])
})

test('a Status cell that is not <major>.<minor>.x is refused by name, not guessed', () => {
  const odd = readme.replace('| 0.16.x |', '| beta   |')
  const { refused } = writeStatusCells(odd, family())
  assert.deepEqual(refused, [
    "@nielspeter/eess-ts: the Status cell is 'beta', not '<major>.<minor>.x'",
  ])
})

test('a README without the Packages table is refused', () => {
  const { refused } = writeStatusCells(readme.replace('## Packages', '## Pakker'), family())
  assert.deepEqual(refused, ['README.md has no Packages table with a Package and a Status column'])
})
