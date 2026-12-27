// What the built packages hold at run time, against their descriptions (plan 0686, task 76): the one look at
// a builder that is not the extractor's, so a method or an export the extractor passes over is seen here.
// It asks JavaScript itself: each builder class's own members, and each entry point's keys. It needs the
// build (`npm run build`), which CI's `test` job has made. What it cannot see is a member that is on no
// prototype (an arrow property), which is why the extractor refuses one.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { NOT_AN_API } from './extract.mjs'
import { PACKAGES, ROOT, manifestOf } from './recorders.mjs'

const load = (file) => {
  const path = join(ROOT, file)
  assert.ok(existsSync(path), `${file} is not built: run \`npm run build\``)
  return import(pathToFileURL(path))
}

/**
 * A package as built: each entry point's module by its key, and each described class by its name, from its
 * own module or, where that keeps it to itself (`RuleDeclaration`), as what another extends.
 */
async function builtOf(pkg, api) {
  const entries = new Map()
  for (const [key, to] of Object.entries(manifestOf(pkg).exports)) {
    if (NOT_AN_API.has(key)) continue
    const file = typeof to === 'string' ? to : (to.import ?? to.default)
    entries.set(key, await load(join('packages', pkg, file)))
  }
  const classes = new Map()
  for (const { name, file } of api.classes) {
    const built = file.replace(/\/src\//, '/dist/').replace(/\.ts$/, '.js')
    for (let c = (await load(built))[name]; c?.name; c = Object.getPrototypeOf(c))
      if (!classes.has(c.name)) classes.set(c.name, c)
  }
  return { entries, classes }
}

const apis = new Map(
  PACKAGES.map(([, dialect]) => [
    dialect,
    JSON.parse(readFileSync(join(ROOT, `native/api/${dialect}.json`), 'utf8')),
  ]),
)

/** The names of the methods a class's described bases have: the glue writes one again on a class it answers for. */
function inherited({ dialect }, { extends: bases = [] }) {
  return bases.flatMap((base) => {
    const api = apis.get(base.dialect ?? dialect)
    const found = api.classes.find((c) => c.name === base.name)
    return [...found.methods.map((m) => m.name), ...inherited(api, found)]
  })
}

/** What a description and the built package say differently, a line for each. */
function differences(api, { entries, classes }) {
  const out = []
  const named = (list) => new Set(list.map((x) => x.name))
  const anywhere = new Set([...named(api.classes), ...named(api.reExports), ...api.unrecorded])
  const seen = new Set()
  for (const [key, module] of entries) {
    const here = named(api.functions.filter((f) => f.entryPoints.includes(key)))
    for (const name of Object.keys(module)) {
      seen.add(name)
      if (!here.has(name) && !anywhere.has(name))
        out.push(`${key} exports ${name}, which the description has in no list`)
    }
    for (const name of here)
      if (!(name in module)) out.push(`${name} is described as ${key}'s, which does not export it`)
  }
  for (const name of [...named(api.reExports), ...api.unrecorded])
    if (!seen.has(name)) out.push(`${name} is described as exported, and no entry point exports it`)
  for (const cls of api.classes) {
    const { name, methods, hiddenMethods = 0 } = cls
    const built = classes.get(name)
    if (!built) {
      out.push(`${name} is described and not in its module`)
      continue
    }
    const own = Object.getOwnPropertyNames(built.prototype).filter((n) => n !== 'constructor')
    const described = new Set(methods.map((m) => m.name))
    const from = new Set(inherited(api, cls))
    const more = own.filter((n) => !described.has(n) && !from.has(n))
    if (more.length !== hiddenMethods)
      out.push(
        `${name} has ${String(more.length)} members no method describes, and ${String(hiddenMethods)} are said to be hidden: ${more.join(', ')}`,
      )
    for (const n of described)
      if (!own.includes(n)) out.push(`${name}.${n}() is described and not there`)
  }
  return out
}

const packages = []
for (const [pkg, dialect] of PACKAGES) {
  const api = apis.get(dialect)
  packages.push({ dialect, api, built: await builtOf(pkg, api) })
}

test('the built packages hold what their descriptions say, and nothing more', () => {
  assert.deepEqual(
    packages.flatMap(({ dialect, api, built }) =>
      differences(api, built).map((d) => `${dialect}: ${d}`),
    ),
    [],
  )
  const read = packages.map(({ api, built }) => [
    api.classes.length,
    [...built.entries.values()].reduce((n, m) => n + Object.keys(m).length, 0),
  ])
  const sum = (i) => read.reduce((n, r) => n + r[i], 0)
  assert.ok(sum(0) > 30 && sum(1) > 500, `${sum(0)} classes and ${sum(1)} exports read`)
})

test('a method, a function or a class the description leaves out is seen', () => {
  const { api, built } = packages.find((p) => p.dialect === 'eess-md')
  const left = (change) => {
    const copy = structuredClone(api)
    change(copy)
    return differences(copy, built)
  }
  const without = (list, name) => {
    const i = list.findIndex((x) => x.name === name)
    assert.ok(i >= 0, name)
    list.splice(i, 1)
  }
  const docs = (a) => a.classes.find((c) => c.name === 'DocsRuleBuilder')
  assert.match(
    left((a) => without(docs(a).methods, 'haveSection')).join(),
    /^DocsRuleBuilder has \d+ members no method describes, and \d+ are said to be hidden: .*haveSection/,
  )
  assert.deepEqual(
    left((a) => without(a.functions, 'findState')),
    ['./rules/ledger exports findState, which the description has in no list'],
  )
  assert.deepEqual(
    left((a) => without(a.classes, 'RowsRuleBuilder')),
    ['. exports RowsRuleBuilder, which the description has in no list'],
  )
  assert.deepEqual(
    left((a) => docs(a).methods.push({ name: 'havePlanted' })),
    ['DocsRuleBuilder.havePlanted() is described and not there'],
  )
})
