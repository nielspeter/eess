// What eess's own matchers find in whole files, and by what identity a baseline knows each finding: stock
// eess's command against this tree's, over the same project. A run by hand beside `ts-files.mjs`, which
// compares the tree a function of one's own walks and sees neither: a comment eess's own rule passed over,
// and an identity that moved, both stood while every node was ts-morph's (bug 1151).
//
//   node native/conformance/replay/ts-findings.mjs <engine> <file or folder>...
//
// `<engine>`: a built library (`eess-binding.<platform>.node`), run through this tree's built eess-ts. The
// files are copied, a hundred to a project, each under a name of its own with its own extension; of a
// folder, each `.js`, `.ts` and their kin under 300 kB. The rules are `comment()` of every comment with a
// word in it and `call()` of every call, from `modules()`, `functions()` and `classes()`. A finding is
// matched by its rule, file and message (which names the line); an identity is a baseline entry's, as
// `eess-ts baseline` writes it, matched by its file. Said are those only one side has; any fails the
// run, and so does a run that compared no finding or no identity.
import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { EESS_ROOT, REPO, scratch } from '../eess-root.mjs'

const [engine, ...given] = process.argv.slice(2)
if (given.length === 0) {
  console.error('usage: ts-findings.mjs <engine> <file or folder>...')
  process.exit(2)
}
const RULES = `import { call, classes, comment, functions, modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const doors = { modules, functions, classes }
export default Object.entries(doors).flatMap(([door, of]) => [
  of(p).should().notContain(comment(/\\w/)).rule({ id: door + '/comment', because: 'x' }),
  of(p).should().notContain(call(/./)).rule({ id: door + '/call', because: 'x' }),
])
`
const files = []
const collect = (path) => {
  if (statSync(path).isDirectory()) for (const name of readdirSync(path).sort()) collect(join(path, name))
  else if (given.includes(path) || (/\.[cm]?[jt]sx?$/.test(path) && statSync(path).size < 3e5)) files.push(path)
}
given.forEach(collect)

/** How often each of `list` is in it. */
const counted = (list) => list.reduce((of, one) => of.set(one, (of.get(one) ?? 0) + 1), new Map())

/** What `root`'s own commands say of the project at `dir`: its findings, and its baseline's entries. */
function said(dir, root, env) {
  const modules = join(dir, 'node_modules')
  rmSync(modules, { recursive: true, force: true })
  mkdirSync(join(modules, '@nielspeter'), { recursive: true })
  symlinkSync(join(root, 'packages/ts'), join(modules, '@nielspeter/eess-ts'))
  const from = [join(root, 'packages/ts/node_modules/ts-morph'), join(root, 'node_modules/ts-morph')].find(existsSync)
  symlinkSync(from, join(modules, 'ts-morph'))
  const bin = join(root, 'packages/ts/dist/cli/bin.js')
  const run = (...args) => {
    const ran = spawnSync(process.execPath, [bin, ...args], { cwd: dir, encoding: 'utf8', maxBuffer: 1 << 30, env: { ...process.env, ...env } })
    return { ...ran, all: `${bin} ${args[0]} (exit ${ran.status ?? ran.signal}): ${(ran.stderr + ran.stdout).slice(0, 600)}` }
  }
  const checked = run('check', 'arch.rules.mjs', '--format', 'json')
  if (!checked.stdout.startsWith('{')) throw new Error(checked.all)
  const findings = JSON.parse(checked.stdout).violations.map((v) => {
    if (!/^(modules|functions|classes)\//.test(v.ruleId ?? '')) throw new Error(`${bin}: ${v.message}`)
    return `${basename(v.file)} | ${v.ruleId} | ${v.message}`
  })
  const written = run('baseline', 'arch.rules.mjs', '--output', 'baseline.json')
  if (!existsSync(join(dir, 'baseline.json'))) throw new Error(written.all)
  const { violations } = JSON.parse(readFileSync(join(dir, 'baseline.json'), 'utf8'))
  rmSync(join(dir, 'baseline.json'))
  return { findings, identities: violations.map((v) => `${basename(v.file)} | ${v.rule} | ${v.hash} ${v.subject ?? ''}`) }
}

let projects = 0
const same = { findings: 0, identities: 0 }
const other = { 'findings of stock eess alone': [], 'findings of this tree alone': [], 'identities of stock eess alone': [], 'identities of this tree alone': [] }
for (let from = 0; from < files.length; from += 100) {
  const dir = mkdtempSync(join(scratch(), 'findings-'))
  mkdirSync(join(dir, 'src'))
  const names = new Map()
  files.slice(from, from + 100).forEach((file, i) => {
    const name = `f${i}${/(\.d)?\.[cm]?[jt]sx?$/.exec(file)?.[0] ?? '.js'}`
    names.set(name, file)
    copyFileSync(file, join(dir, 'src', name))
  })
  const compilerOptions = { allowJs: true, checkJs: false, noEmit: true, noResolve: true, module: 'esnext', moduleResolution: 'bundler', target: 'esnext', jsx: 'preserve', types: [] }
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions, include: ['src'] }))
  writeFileSync(join(dir, 'package.json'), '{ "name": "findings", "private": true, "type": "module" }')
  writeFileSync(join(dir, 'arch.rules.mjs'), RULES)
  try {
    const stock = said(dir, EESS_ROOT, {})
    const mine = said(dir, REPO, { EESS_BINDING_PATH: resolve(engine) })
    projects++
    for (const what of ['findings', 'identities']) {
      const [its, own] = [counted(stock[what]), counted(mine[what])]
      for (const key of new Set([...its.keys(), ...own.keys()])) {
        const [a, b] = [its.get(key) ?? 0, own.get(key) ?? 0]
        same[what] += Math.min(a, b)
        const where = key.replace(/^\S+/, (name) => names.get(name) ?? `the project's own ${name}`)
        if (a !== b) other[`${what} of ${a > b ? 'stock eess' : 'this tree'} alone`].push(where)
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
const differing = Object.values(other).reduce((n, list) => n + list.length, 0)
console.log(
  `ts-findings: ${files.length} files in ${projects} projects: ${same.findings} findings and ${same.identities} identities the same, ${differing} not`,
)
for (const [group, list] of Object.entries(other)) {
  if (list.length === 0) continue
  const byFile = Map.groupBy(list, (one) => one.slice(0, one.indexOf(' | ')))
  console.log(`  ${group}: ${list.length}, in ${byFile.size} files`)
  for (const [file, its] of byFile) console.log(`     ${its.length} in ${file}, the first:${its[0].slice(file.length, file.length + 200)}`)
}
if (same.findings === 0 || same.identities === 0 || differing > 0) process.exit(1)
