// What eess's own matchers find in whole files, and by what identity a baseline knows each finding: stock
// eess's command against this tree's, over the same project. It stands beside `ts-files.mjs`, which
// compares the tree a function of one's own walks and sees neither: a comment eess's own rule passed over,
// and an identity that moved, both stood while every node was ts-morph's (bug 1151).
//
//   node native/conformance/replay/ts-findings.mjs <engine> <file or folder>...
//   node native/conformance/replay/ts-findings.mjs --fixed [<engine>]
//   node native/conformance/replay/ts-findings.mjs --renew [<file>...]
//
// `--fixed`, which CI runs, compares the files of `ts-findings.files.json`: those written there, one for each
// fault this has found, and installed ones, each held by the hash of its text. One that is gone or is another
// text since a dependency moved stops the run, which says to renew the list; so does a run that compared fewer
// files, findings or identities than the list's `atLeast`, which a renewal could have emptied; and one over a
// file either side will not judge. `--renew` hashes the installed files anew, leaves out those that are gone,
// by name, and adds the files given; `atLeast` it leaves alone.
//
// A difference we want is written down under `decided`, by its file, as in every `decided.json` (SCHEMA.md,
// "Decided answers"; `decided.mjs`): the bug that decided it, why, and every difference of that file, word for
// word. It is red where the file differs in anything else, no longer differs, or left the list, and where the
// bug has no record. Such a file stays on the list, so what is right in it is still compared.
// `DECIDE_FROM_NATIVE=<file>` writes each differing file's answer there, to copy from.
//
// `<engine>`: a built library (`eess-binding.<platform>.node`), run through this tree's built eess-ts. The
// files are copied, two hundred to a project, each under a name made of its path (an identity holds it) and
// with its own extension; of a folder, each `.js`, `.ts` and their kin under 300 kB. The rules are `comment()`
// of every comment with a word in it and `call()` of every call, from `modules()`, `functions()` and
// `classes()`. A finding is matched by its rule, file and message (which names the line); an identity is a
// baseline entry's, as `eess-ts baseline` writes it, matched by its file. Said are those only one side has;
// any that is not decided fails the run, and so does a run that compared no finding or no identity.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import { basename, join, relative, resolve } from 'node:path'
import { EESS_ROOT, REPO, eessPin, scratch } from '../eess-root.mjs'
import { decided } from './decided.mjs'

const LIST = join(import.meta.dirname, 'ts-findings.files.json')
const args = process.argv.slice(2)
const fixed = args[0] === '--fixed'
const list = fixed || args[0] === '--renew' ? JSON.parse(readFileSync(LIST, 'utf8')) : undefined
const [engine, ...given] = list ? args.slice(1) : args
const stop = (why) => {
  console.error(`ts-findings: ${why}`)
  process.exit(2)
}
if (list ? fixed && given.length > 0 : given.length === 0) {
  stop('usage: ts-findings.mjs <engine> <file or folder>... | --fixed [<engine>] | --renew [<file>...]')
}
/** The hash of the file at `path` of this repository, or undefined where it is not there. */
const hashOf = (path) => {
  const file = join(REPO, path)
  return existsSync(file) ? createHash('sha256').update(readFileSync(file)).digest('hex') : undefined
}
if (list && !fixed) {
  const added = args.slice(1).map((file) => relative(REPO, resolve(file)))
  const paths = [...new Set([...Object.keys(list.installed), ...added])].sort()
  const gone = paths.filter((path) => hashOf(path) === undefined)
  const other = paths.filter((path) => !gone.includes(path) && hashOf(path) !== list.installed[path])
  list.installed = Object.fromEntries(paths.filter((path) => !gone.includes(path)).map((path) => [path, hashOf(path)]))
  writeFileSync(LIST, `${JSON.stringify(list, undefined, 1)}\n`)
  const now = Object.keys(list.installed).length + Object.keys(list.written).length
  console.log(`ts-findings: ${other.length} hashed anew or added, ${gone.length} gone${gone.map((path) => `\n  ${path}`).join('')}`)
  console.log(`${now} files, and at least ${list.atLeast.files} are asked for: where they are fewer, add others (--renew <file>...), then run --fixed.`)
  process.exit(0)
}
const RULES = `import { call, classes, comment, functions, modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const doors = { modules, functions, classes }
export default Object.entries(doors).flatMap(([door, of]) => [
  of(p).should().notContain(comment(/\\w/)).rule({ id: door + '/comment', because: 'x' }),
  of(p).should().notContain(call(/./)).rule({ id: door + '/call', because: 'x' }),
])
`
/** Each file to compare: what it is called here, its extension, and its text. */
const files = []
const EXTENSION = /(\.d)?\.[cm]?[jt]sx?$/
const collect = (path) => {
  if (statSync(path).isDirectory()) for (const name of readdirSync(path).sort()) collect(join(path, name))
  else if (given.includes(path) || (EXTENSION.test(path) && statSync(path).size < 3e5)) add(path, readFileSync(path))
}
const add = (name, text) => files.push({ name, extension: EXTENSION.exec(name)?.[0] ?? '.js', text })
if (list) {
  const { commit } = eessPin()
  if (commit !== list.stock) stop(`${EESS_ROOT} is eess at ${commit}, and the list is compared with ${list.stock}. Set EESS_ROOT to that.`)
  const installed = Object.entries(list.installed)
  const moved = installed.filter(([path, hash]) => hashOf(path) !== hash)
  if (moved.length > 0) {
    stop(
      `renew the list: ${moved.length} of its ${installed.length} installed files are gone or are other texts, as after a dependency's update:${moved.map(([path]) => `\n  ${path}`).join('')}\n` +
        'Nothing was compared. After `npm ci`: node native/conformance/replay/ts-findings.mjs --renew',
    )
  }
  for (const [name, { text }] of Object.entries(list.written)) add(name, text)
  for (const [path] of installed) add(path, readFileSync(join(REPO, path)))
} else given.forEach(collect)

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
/** By file: what one side alone says of it, under whose it is. */
const other = new Map()
const HERE = '<this file>'
const PROJECT = 200
for (let from = 0; from < files.length; from += PROJECT) {
  const dir = mkdtempSync(join(scratch(), 'findings-'))
  mkdirSync(join(dir, 'src'))
  const names = new Map()
  let failed
  files.slice(from, from + PROJECT).forEach((file) => {
    const name = `f${createHash('sha256').update(file.name).digest('hex').slice(0, 12)}${file.extension}`
    names.set(name, file.name)
    writeFileSync(join(dir, 'src', name), file.text)
  })
  const compilerOptions = { allowJs: true, checkJs: false, noEmit: true, noResolve: true, module: 'esnext', moduleResolution: 'bundler', target: 'esnext', jsx: 'preserve', types: [] }
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions, include: ['src'] }))
  writeFileSync(join(dir, 'package.json'), '{ "name": "findings", "private": true, "type": "module" }')
  writeFileSync(join(dir, 'arch.rules.mjs'), RULES)
  try {
    const stock = said(dir, EESS_ROOT, {})
    const mine = said(dir, REPO, engine === undefined ? {} : { EESS_BINDING_PATH: resolve(engine) })
    projects++
    for (const what of ['findings', 'identities']) {
      const [its, own] = [counted(stock[what]), counted(mine[what])]
      for (const key of new Set([...its.keys(), ...own.keys()])) {
        const [a, b] = [its.get(key) ?? 0, own.get(key) ?? 0]
        same[what] += Math.min(a, b)
        if (a === b) continue
        const [name] = key.split(' | ', 1)
        const file = names.get(name) ?? `the project's own ${name}`
        const differs = other.get(file) ?? other.set(file, {}).get(file)
        const group = `${what} of ${a > b ? 'stock eess' : 'this tree'} alone`
        const one = key.slice(name.length + 3).replaceAll(name, HERE)
        differs[group] = [...(differs[group] ?? []), ...Array(Math.abs(a - b)).fill(one)].sort()
      }
    }
  } catch (error) {
    failed = error.message.replace(/\S*\/src\/(f[\da-f]{12}[.\w]*)/g, (_, name) => names.get(name) ?? name)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
  if (failed !== undefined) stop(`not compared: ${failed}`)
}
const pinned = list && decided(import.meta.dirname, ['decided'], undefined, basename(LIST))
if (pinned) for (const { name } of files) pinned.judge(name, other.has(name), true, () => other.get(name) ?? {})
const problems = pinned?.finish(true) ?? []
const size = (its) => Object.values(its).reduce((n, group) => n + group.length, 0)
const open = [...other].filter(([file]) => !pinned?.has(file))
const settled = [...other].filter(([file]) => pinned?.has(file))
const total = (some) => some.reduce((n, [, its]) => n + size(its), 0)
const by = Object.keys(pinned?.summary().byRecord ?? {}).sort().join(', ')
console.log(
  `ts-findings: ${files.length} files in ${projects} projects: ${same.findings} findings and ${same.identities} identities the same, ` +
    `${settled.length === 0 ? '' : `${total(settled)} decided (${by}), `}${total(open)} not`,
)
for (const [file, its] of open) {
  for (const [group, list] of Object.entries(its)) console.log(`  ${group}: ${list.length} in ${file}, the first: ${list[0].slice(0, 200)}`)
}
for (const problem of problems) console.log(`  ${problem}`)
if (same.findings === 0 || same.identities === 0 || open.length > 0 || problems.length > 0) process.exit(1)
if (list) {
  const now = { files: files.length, ...same }
  const fewer = Object.entries(list.atLeast).filter(([what, least]) => now[what] < least)
  if (fewer.length > 0) stop(fewer.map(([what, least]) => `${now[what]} ${what} compared, and the list asks for ${least} at least`).join('; '))
}
