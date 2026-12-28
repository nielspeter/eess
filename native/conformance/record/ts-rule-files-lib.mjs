// The recorded eess-ts rule cases as an eess-ts user runs them (finding 5500): each case's plan
// written as a rule file (`export default [ <the chain> ]`), judged by `eess-ts check <rule file>
// --format json` in the case's working directory, over the eess tree a recording or a replay names.
// Shared by `record/ts-rule-files.mjs` (stock eess's answers, into `cases/ts-rule-files/`) and
// `replay/ts-rule-files.mjs` (the native package's, through its host, compared answer for answer).
//
// The cases are those `proto/binding-spike/bench/ts-cases.mjs` judges: a plan, every project on disk,
// a working directory that exists. A plan that holds what a rule file cannot carry (a hand-written
// builder class, a value that is an instance, a function whose recorded text was cut) is not written
// and is listed by its reason.
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, readdirSync, symlinkSync, writeFileSync, rmSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

export const CASES = resolve(import.meta.dirname, '../cases')
export const SOURCE = join(CASES, 'eess-ts')
export const RECORDED = join(CASES, 'ts-rule-files')
export const SCHEMA = 'eess-rule-file-cases/1'
/** The arguments after the rule file: one format, so that every field of every finding is compared. */
export const ARGS = ['--format', 'json']
/** The cut `record/setup.mjs` makes of a function's text. */
const CUT = 4000

/** `{ file, case }` of every selected case of `cases/eess-ts/`, in file and case order. */
export function selectedCases(eess) {
  const out = []
  for (const file of readdirSync(SOURCE).filter((f) => f.endsWith('.json') && f !== 'known-differences.json' && f !== 'decided.json').sort()) {
    const data = JSON.parse(readFileSync(join(SOURCE, file), 'utf8'))
    for (const c of data.cases ?? []) {
      if (!c.plan || !(c.projects ?? []).every((p) => p.kind === 'disk')) continue
      const cwd = c.cwd?.replaceAll('<EESS>', eess)
      if (!cwd || !existsSync(cwd)) continue
      out.push({ file, case: c })
    }
  }
  return out
}

/**
 * Where the recorded rule-file cases (`cases/ts-rule-files/<file>`, not the `written__` ones) and
 * the eess-ts cases they were recorded from no longer agree (finding 5837): a rule-file case or a
 * case not carried whose key no case of its source holds, a selected source case none of them names,
 * a source file that is gone, or a source file with selected cases and no rule-file file. One line
 * each; empty when they agree. `keep(file)` limits it to the files a run reads.
 */
export function keyMismatches(eess, keep = () => true) {
  const out = []
  const recorded = readdirSync(RECORDED).filter((f) => f.endsWith('.json') && f !== 'known-differences.json' && f !== 'decided.json' && !f.startsWith('written__') && keep(f))
  const selected = Map.groupBy(selectedCases(eess).filter((s) => keep(s.file)), (s) => s.file)
  for (const file of recorded) {
    const data = JSON.parse(readFileSync(join(RECORDED, file), 'utf8'))
    const source = join(CASES, '..', data.source)
    if (!existsSync(source)) {
      out.push(`${file}: its source ${data.source} does not exist`)
      continue
    }
    const sourceKeys = new Set((JSON.parse(readFileSync(source, 'utf8')).cases ?? []).map((c) => c.key))
    const named = new Set([...data.cases, ...(data.notCarried ?? [])].map((c) => c.key))
    for (const key of named) if (!sourceKeys.has(key)) out.push(`${file}#${key}: no case of that key in ${data.source}`)
    for (const s of selected.get(file) ?? []) if (!named.has(s.case.key)) out.push(`${file}#${s.case.key}: a case of ${data.source} that no rule-file case names`)
  }
  for (const [file, list] of selected) if (!recorded.includes(file)) out.push(`${file}: ${list.length} case(s) of cases/eess-ts/${file}, and no cases/ts-rule-files/${file}`)
  return out
}

class NotCarried extends Error {}

/** A recorded plan Value as JavaScript source; `imp(from, name)` names an import. */
function valueSource(v, imp) {
  if (Array.isArray(v)) return `[${v.map((x) => valueSource(x, imp)).join(', ')}]`
  if (v === null || typeof v !== 'object') return JSON.stringify(v)
  const keys = Object.keys(v)
  if (Array.isArray(v.chain) && keys.length === 1) return chainSource(v.chain, imp)
  if (typeof v.regex === 'string' && keys.every((k) => k === 'regex' || k === 'flags')) return `new RegExp(${JSON.stringify(v.regex)}, ${JSON.stringify(v.flags ?? '')})`
  if (Array.isArray(v.set) && keys.length === 1) return `new Set(${valueSource(v.set, imp)})`
  if (typeof v.opaque === 'string') {
    if (v.opaque === 'function') return `(${fnSource(v.source)})`
    if (v.opaque === 'object with functions') {
      const parts = []
      for (const [k, x] of Object.entries(v)) {
        if (k === 'opaque' || k === 'members' || k === 'sources') continue
        parts.push(`${JSON.stringify(k)}: ${valueSource(x, imp)}`)
      }
      for (const m of v.members ?? []) {
        const text = fnSource(v.sources?.[m])
        // A method written as `name(…) { … }` is a member as it stands; anything else is a value.
        parts.push(new RegExp(`^(async\\s+)?\\*?\\s*${m}\\s*\\(`).test(text) ? text : `${JSON.stringify(m)}: (${text})`)
      }
      return `{ ${parts.join(', ')} }`
    }
    throw new NotCarried(`a value that is ${v.opaque}`)
  }
  return `{ ${Object.entries(v).map(([k, x]) => `${JSON.stringify(k)}: ${valueSource(x, imp)}`).join(', ')} }`
}

function fnSource(text) {
  if (typeof text !== 'string') throw new NotCarried('a function whose text was not recorded')
  if (text.length >= CUT) throw new NotCarried(`a function whose recorded text was cut at ${CUT} characters`)
  return text
}

/**
 * How a rule file reaches what a step's `from` and name recorded, read from the tree a recording
 * judges: `{ spec, call }`. The entry point the step names when it exports the name; otherwise
 * (a function a preset or another module uses inside, recorded under the entry that reached it, or
 * a subpath the package does not export) the one built file of that package that exports it,
 * through the rule file's own `node_modules`. `call` is false for an export that is an object (the
 * `smells` namespace, recorded as a call without arguments).
 */
export async function resolverOf(tree) {
  const packages = { '@nielspeter/eess-ts': 'ts', '@nielspeter/eess': 'core' }
  const seen = new Map()
  const exportsOf = async (file) => {
    let m = seen.get(file)
    if (m === undefined) seen.set(file, (m = await import(pathToFileURL(file).href)))
    return m
  }
  const builtFiles = new Map()
  const dist = (pkg) => {
    let list = builtFiles.get(pkg)
    if (list === undefined) {
      const root = join(tree, 'packages', pkg, 'dist')
      list = readdirSync(root, { recursive: true }).filter((f) => f.endsWith('.js')).sort().map((f) => ({ rel: f, text: readFileSync(join(root, f), 'utf8') }))
      builtFiles.set(pkg, list)
    }
    return list
  }
  const answers = new Map()
  const resolveOne = async (from, name) => {
    const internal = /^internal:(.+)\.ts$/.exec(from)
    if (internal !== null) return { spec: `./node_modules/@nielspeter/eess-ts/dist/${internal[1]}.js`, file: join(tree, 'packages', 'ts', 'dist', `${internal[1]}.js`) }
    const match = typeof from === 'string' ? /^(@nielspeter\/eess(?:-ts)?)(\/.+)?$/.exec(from) : null
    if (match === null || packages[match[1]] === undefined) throw new NotCarried(`a step from ${String(from)}`)
    const pkg = packages[match[1]]
    const manifest = JSON.parse(readFileSync(join(tree, 'packages', pkg, 'package.json'), 'utf8'))
    const entry = manifest.exports?.[`.${match[2] ?? ''}`]?.import
    if (entry !== undefined && name in (await exportsOf(join(tree, 'packages', pkg, entry)))) return { spec: from, file: join(tree, 'packages', pkg, entry) }
    const declares = new RegExp(`export (?:async )?(?:function\\*?|const|let|class) ${name.replace(/\$/g, '\\$')}\\b`)
    const found = dist(pkg).filter((f) => declares.test(f.text))
    if (found.length !== 1) throw new NotCarried(`${name}, which ${from} does not export and ${found.length} built files of ${match[1]} declare`)
    return { spec: `./node_modules/${match[1]}/dist/${found[0].rel}`, file: join(tree, 'packages', pkg, 'dist', found[0].rel) }
  }
  return async (from, name) => {
    const id = `${from}\0${name}`
    let a = answers.get(id)
    if (a === undefined) {
      const r = await resolveOne(from, name)
      a = { spec: r.spec, call: typeof (await exportsOf(r.file))[name] === 'function' }
      answers.set(id, a)
    }
    return a
  }
}

/** Every `{ from, name }` of a step that heads a chain, anywhere in a plan. */
function heads(v, out = []) {
  if (Array.isArray(v)) v.forEach((x) => heads(x, out))
  else if (v !== null && typeof v === 'object') {
    if (Array.isArray(v.chain) && v.chain[0]?.from !== undefined) out.push(v.chain[0])
    Object.values(v).forEach((x) => heads(x, out))
  }
  return out
}

function chainSource(chain, imp) {
  const [head, ...rest] = chain
  for (const step of chain) if (step.handWritten !== undefined) throw new NotCarried(`a builder class the test wrote (${step.handWritten.class})`)
  const args = (head.args ?? []).map((a) => valueSource(a, imp))
  const local = imp(head.from, head.name)
  let text = local.call === false && args.length === 0 ? local.name : `${local.name}(${args.join(', ')})`
  for (const step of rest) text += `\n    .${step.name}(${(step.args ?? []).map((a) => valueSource(a, imp)).join(', ')})`
  return text
}

/**
 * The rule file of a case's plan, `<EESS>` left in its paths: `{ text }`, or `{ why }` when the
 * plan holds what a rule file cannot carry. `resolver` is `resolverOf(<the recorded tree>)`.
 */
export async function ruleFileOf(file, c, resolver) {
  const imports = new Map()
  const taken = new Set()
  const resolved = new Map()
  let body
  try {
    for (const h of heads(c.plan)) {
      if (h.handWritten !== undefined) continue
      resolved.set(`${h.from}\0${h.name}`, await resolver(h.from, h.name))
    }
    const imp = (from, name) => {
      const r = resolved.get(`${from}\0${name}`)
      let byName = imports.get(r.spec)
      if (byName === undefined) imports.set(r.spec, (byName = new Map()))
      let local = byName.get(name)
      if (local === undefined) {
        local = name
        for (let i = 2; taken.has(local); i++) local = `${name}$${i}`
        taken.add(local)
        byName.set(name, local)
      }
      return { name: local, call: r.call }
    }
    body = chainSource(c.plan.chain, imp)
  } catch (error) {
    if (error instanceof NotCarried) return { why: error.message }
    throw error
  }
  const lines = [`// eess-ts rule case ${file.replace(/\.json$/, '')}#${c.key}, written as a rule file (proto/conformance/record/ts-rule-files-lib.mjs).`]
  for (const [spec, byName] of imports) {
    lines.push(`import { ${[...byName].map(([n, l]) => (n === l ? n : `${n} as ${l}`)).join(', ')} } from ${JSON.stringify(spec)}`)
  }
  lines.push('', 'export default [', `  ${body},`, ']', '')
  return { text: lines.join('\n') }
}

/** A folder a run writes its rule file in, whose `node_modules` is the tree's: the rule file imports that tree's eess-ts. */
export function rulesDir(work, name, tree) {
  const dir = join(work, name)
  rmSync(dir, { recursive: true, force: true })
  mkdirSync(dir, { recursive: true })
  symlinkSync(join(tree, 'node_modules'), join(dir, 'node_modules'))
  return dir
}

/** Every machine path of an answer written as its token, timings blanked. */
export function normalised(text, { dir, cwd, eess }) {
  return text
    .replaceAll(dir, '<RULES>')
    .replaceAll(relative(cwd, dir), '<RULES>')
    .replaceAll(eess, '<EESS>')
    .replace(/"ms":\{[^}]*\}/g, '"ms":0')
    .replace(/"ms":[0-9.eE+-]+/g, '"ms":0')
}

/**
 * One case judged: its rule file written in `dir`, `eess-ts check` of `cli` (a `bin.js`) run in the
 * case's working directory. `{ exit, stdout, stderr, ms }`, paths as tokens.
 */
export function judge({ cli, dir, eess, c, rulesText, env, timeoutMs = 600_000 }) {
  const cwd = c.cwd.replaceAll('<EESS>', eess)
  const ruleFile = join(dir, 'case.rules.mjs')
  writeFileSync(ruleFile, rulesText.replaceAll('<EESS>', eess))
  const started = performance.now()
  return new Promise((done, fail) => {
    const child = spawn(process.execPath, [cli, 'check', relative(cwd, ruleFile), ...ARGS], { cwd, env: { ...env, ...(c.env ?? {}) } })
    const out = []
    const err = []
    child.stdout.on('data', (d) => out.push(d))
    child.stderr.on('data', (d) => err.push(d))
    const timer = setTimeout(() => child.kill('SIGKILL'), timeoutMs)
    child.on('error', fail)
    child.on('close', (code, signal) => {
      clearTimeout(timer)
      const n = (b) => normalised(Buffer.concat(b).toString('utf8'), { dir, cwd, eess })
      done({ exit: code ?? `signal ${signal}`, stdout: n(out), stderr: n(err), ms: Math.round(performance.now() - started) })
    })
  })
}

/** The environment every run gets: the caller's, without what picks another format or colours, or names the folder a GitHub annotation's file is written from (bug 1091). */
export function runEnv(extra = {}) {
  const env = { ...process.env, ...extra }
  for (const k of ['GITHUB_ACTIONS', 'GITHUB_WORKSPACE', 'CI', 'FORCE_COLOR', 'NO_COLOR', 'EESS_TS_CHECKER']) delete env[k]
  return env
}

/** `items` mapped by `fn(item, worker)`, `width` at a time, in order. */
export async function pool(items, width, fn) {
  const out = new Array(items.length)
  let next = 0
  await Promise.all(
    Array.from({ length: Math.min(width, items.length) }, async (_, worker) => {
      while (next < items.length) {
        const i = next++
        out[i] = await fn(items[i], worker)
      }
    }),
  )
  return out
}

/** The fourteen fields of a finding, as `cases/eess-ts/` records them. */
const FIELDS = ['rule', 'ruleId', 'severity', 'element', 'file', 'line', 'kind', 'message', 'because', 'suggestion', 'docs', 'codeFrame', 'measured', 'relatedFiles']
/**
 * Whether the rule file's answer has the findings the test's own call recorded (a finding about the
 * rule itself named by the rule file where the test's has none): `same`, `different`,
 * or `no report` (stdout is not a report). For reading only: what is compared is the whole answer.
 */
export function againstTest(answer, c) {
  let report
  try {
    report = JSON.parse(answer.stdout)
  } catch {
    return 'no report'
  }
  if (!Array.isArray(report?.violations) || !Array.isArray(c.findings)) return 'no report'
  // A finding about the rule itself has no file in a test's call; the command line names the rule file.
  const pick = (f, test) => JSON.stringify(FIELDS.map((k) => (test?.file === null && f.file === '<RULES>/case.rules.mjs' && (k === 'file' || k === 'line') ? null : (f[k] ?? null))))
  if (report.violations.length !== c.findings.length) return 'different'
  return report.violations.every((v, i) => pick(v, c.findings[i]) === pick(c.findings[i])) ? 'same' : 'different'
}
