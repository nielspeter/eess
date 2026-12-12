import { test } from 'node:test'
import assert from 'node:assert/strict'
import { raisePeerFloors } from './peer-floors.mjs'

const family = () => [
  { name: '@nielspeter/eess', version: '1.0.0' },
  { name: '@nielspeter/eess-ts', version: '1.0.0', peerDependencies: { graphql: '^16.0.0' } },
  { name: '@nielspeter/eess-md', version: '1.0.0' },
  {
    name: '@nielspeter/eess-crossvalidate',
    version: '1.0.0',
    peerDependencies: { '@nielspeter/eess-ts': '>=0.16.0', '@nielspeter/eess-md': '>=0.19.0' },
  },
]

test('after changeset version, each floor is the version the release ships', () => {
  const manifests = family()
  const { changes, refused } = raisePeerFloors(manifests)
  assert.deepEqual(refused, [])
  assert.deepEqual(manifests[3].peerDependencies, {
    '@nielspeter/eess-ts': '>=1.0.0',
    '@nielspeter/eess-md': '>=1.0.0',
  })
  assert.deepEqual(
    changes.map((c) => `${c.peer} ${c.from} -> ${c.to}`),
    ['@nielspeter/eess-ts >=0.16.0 -> >=1.0.0', '@nielspeter/eess-md >=0.19.0 -> >=1.0.0'],
  )
})

test('a peer outside the workspace is left as it is', () => {
  const manifests = family()
  raisePeerFloors(manifests)
  assert.deepEqual(manifests[1].peerDependencies, { graphql: '^16.0.0' })
})

test('a floor already at the shipped version is not a change', () => {
  const manifests = family()
  raisePeerFloors(manifests)
  assert.deepEqual(raisePeerFloors(manifests).changes, [])
})

test('a peer range that is not a single >= floor is refused by name', () => {
  const manifests = family()
  manifests[3].peerDependencies['@nielspeter/eess-md'] = '^0.19.0'
  const { refused } = raisePeerFloors(manifests)
  assert.deepEqual(refused, [
    "@nielspeter/eess-crossvalidate: the peer @nielspeter/eess-md is '^0.19.0', not a '>=' floor",
  ])
})
