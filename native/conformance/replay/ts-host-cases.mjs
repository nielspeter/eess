// The recorded eess-ts cases that only the host can complete, replayed through the host (findings
// 5273 and 5272): each call made again of the native eess-ts package as an adopter makes it (its
// built `dist`, the engine its `@nielspeter/eess-binding` loads, `EESS_BINDING_PATH` to name one),
// and its answer compared with the recorded one, which is stock eess's and never edited.
//
//   node native/conformance/replay/ts-host-cases.mjs <eess-ts package dir> [<eess clone>]
//
// - `eess-ts-elements/` cases whose recipe reads a type (`haveParameterOfType`, `haveReturnType`,
//   `acceptParameterOfType`, `notAcceptParameterOfType`, `haveReturnTypeMatching`, …, and the reads
//   of a class or a type, finding 4682: `haveOnlyReadonlyProperties`, `havePropertyType`,
//   `extendType`, …): the Rust runner declines them (`needs the type checker`); here the host's
//   TypeScript checker answers the engine's type reads (`core/recorded.ts`, `typeReadsOf`), as in an
//   adopter's process. The elements are the test's own: `collectFunctions()` of a ts-morph project
//   the test built by hand from the case's tsconfig, each found by its name and line; a class or a
//   type, the node of its kind and span.
// - `queries/eess-ts/` `diagnose()` cases whose rule reads a type (`resolveFieldReturning`):
//   `diagnose([rule], project)` of the rule rebuilt from its recorded chain.
// - `host/eess-ts.json` (schema `eess-host-cases/1`, recorded by `record/ts-host-cases.mjs`):
//   calls whose inputs are the caller's own functions or objects, recorded with what eess wrote on
//   stderr and what it threw; `host/eess-ts-unreached.json` (`record/ts-host-unreached.mjs`): the same,
//   for the kernel's paths eess's own tests do not reach (finding 5954); `host/eess-ts-doctor.json`
//   (`record/ts-host-doctor.mjs`): `doctor` over a rule file that could not be loaded, in every form
//   of importing a test runner (finding 6004).
//
// Every case is identical, or the replay fails (exit 1); a case it cannot make again is counted
// apart by its reason and fails the replay too, so nothing is skipped silently. A host case
// `cases/host/known-differences.json` lists is counted apart, and so is an intended change
// `cases/host/decided.json` pins under `replay/ts-host-cases.mjs` (finding 6127), whose answer must
// be the pinned one.
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { createRequire } from 'node:module'
import { eessRoot } from '../eess-root.mjs'
import { decided } from './decided.mjs'

// Stock's answers were recorded with no workspace named. A GitHub annotation names its file from
// `GITHUB_WORKSPACE` where that holds the file (bug 1091), and CI's clone of stock stands inside its
// workspace: with the variable left in, an answer in the github format would turn on where the
// runner put the clone.
// What a run with the variable set answers is held by `packages/ts/tests/cli/what-a-run-
// says.test.ts` (the command and `checkAll`).
delete process.env.GITHUB_WORKSPACE

const [pkgArg, eessArg] = process.argv.slice(2)
if (pkgArg === undefined) {
  console.error('usage: ts-host-cases.mjs <eess-ts package dir> [<eess clone>]')
  process.exit(2)
}
const PKG = resolve(pkgArg)
const EESS = eessRoot(eessArg)
const CASES = resolve(import.meta.dirname, '../cases')
const started = performance.now()

const load = (rel) => import(pathToFileURL(join(PKG, 'dist', rel)).href)
const entries = {
  '@nielspeter/eess-ts': await load('index.js'),
  '@nielspeter/eess-ts/graphql': await load('graphql/index.js'),
}
const { collectFunctions } = await load('models/arch-function.js')
// The package's own ts-morph, as its `dist` resolves it.
const { Project } = await import(pathToFileURL(createRequire(join(PKG, 'package.json')).resolve('ts-morph')).href)

/** `<EESS>` in a recorded value, where this run has the clone. */
const here = (v) => JSON.parse(JSON.stringify(v).replaceAll('<EESS>', EESS))

/** The module a recorded step's function is exported from. */
async function moduleOf(from) {
  if (entries[from] !== undefined) return entries[from]
  const internal = /^internal:(.+)\.ts$/.exec(from)
  if (internal !== null) return load(`${internal[1]}.js`)
  throw new Error(`a step from ${from}, which this replay does not load`)
}

/** A recorded argument as the caller passed it: a regex, a token or builder made of its chain, data. */
async function argOf(a) {
  if (Array.isArray(a)) return Promise.all(a.map(argOf))
  if (a !== null && typeof a === 'object') {
    if (typeof a.regex === 'string' && Object.keys(a).every((k) => k === 'regex' || k === 'flags')) return new RegExp(a.regex, a.flags ?? '')
    if (Array.isArray(a.chain)) return built(a.chain)
    const out = {}
    for (const [k, v] of Object.entries(a)) out[k] = await argOf(v)
    return out
  }
  return a
}

/**
 * A recorded chain made again: its first step a function of its entry, each next one a method.
 * The recorder names a function by its own name: one the entry exports under another name too
 * (`members.ts`' `havePropertyNamed`, exported as `conditionHavePropertyNamed` beside the class
 * predicate of that name) is the export of that name that answers `method`.
 */
async function built(chain, method) {
  const [head, ...rest] = chain
  const entry = await moduleOf(head.from)
  let fn = entry[head.name]
  if (method !== undefined && rest.length === 0 && typeof fn === 'function' && typeof fn(...(await Promise.all((head.args ?? []).map(argOf))))?.[method] !== 'function') {
    const other = Object.values(entry).filter((f) => typeof f === 'function' && f !== fn && f.name === head.name)
    if (other.length === 1) fn = other[0]
  }
  if (typeof fn !== 'function') throw new Error(`${head.name} is not exported by ${head.from}`)
  let value = fn(...(await Promise.all((head.args ?? []).map(argOf))))
  for (const step of rest) {
    const method = value?.[step.name]
    if (typeof method !== 'function') throw new Error(`.${step.name}() is not a method of what ${head.name}() made`)
    value = method.apply(value, await Promise.all((step.args ?? []).map(argOf)))
  }
  return value
}

/** A violation as the element recorder writes what `condition.evaluate` returned (`record/elements-setup.mjs`). */
const recordedShape = (v) => ({
  rule: v.rule ?? null, ruleId: v.ruleId ?? null,
  element: v.element ?? null, file: v.file === '' ? null : (v.file ?? null), line: v.file === '' ? null : (v.line ?? null),
  kind: v.bypassFilters === true ? 'configuration' : 'violation', message: v.message ?? null,
  because: v.because ?? null, suggestion: v.suggestion ?? null, docs: v.docs ?? null,
  codeFrame: v.codeFrame ?? null, measured: v.measured ?? null, relatedFiles: v.relatedFiles ?? null,
})
const FIELDS = Object.keys(recordedShape({}))
const whole = (v) => JSON.stringify(FIELDS.map((k) => v[k] ?? null))

/** Each recorded type read: the recipes that read a type of the elements they are asked of. */
const READS_TYPES = new Set(['haveParameterOfType', 'haveReturnType', 'acceptParameterOfType', 'notAcceptParameterOfType', 'haveReturnTypeMatching', 'resolveFieldReturning'])
// The reads of a `classes()` or `types()` element (finding 4682): eess-ts reads them through the checker.
const ELEMENT_KINDS = new Set(['ClassDeclaration', 'InterfaceDeclaration', 'TypeAliasDeclaration'])
for (const name of ['havePropertyNamed', 'notHavePropertyNamed', 'havePropertyMatching', 'notHavePropertyMatching', 'haveOnlyReadonlyProperties', 'maxProperties', 'havePropertyType', 'haveProperty', 'havePropertyOfType', 'extendType', 'classAcceptParameterOfType', 'classNotAcceptParameterOfType', 'shouldHavePropertyNamed', 'shouldNotHavePropertyNamed', 'conditionHavePropertyNamed', 'conditionNotHavePropertyNamed', 'conditionHavePropertyMatching', 'conditionNotHavePropertyMatching']) READS_TYPES.add(name)
const readsTypes = (v) => (Array.isArray(v) ? v.some(readsTypes) : v !== null && typeof v === 'object' ? (READS_TYPES.has(v.name) && Array.isArray(v.args)) || Object.values(v).some(readsTypes) : false)

const projects = new Map()
/** The ts-morph project a test built by hand from a tsconfig, once per tsconfig. */
function handBuilt(tsconfig) {
  let p = projects.get(tsconfig)
  if (p === undefined) projects.set(tsconfig, (p = new Project({ tsConfigFilePath: tsconfig })))
  return p
}

/** A recorded element as the test held it: an `ArchFunction` of `collectFunctions()`, by name and line; a class or a type, the ts-morph node of its kind and span. */
function elementOf(el, project) {
  if (el.wrapper === undefined && ELEMENT_KINDS.has(el.node?.kind)) {
    const sf = project.getSourceFile(el.node.file)
    if (sf === undefined) throw new Error(`no source file ${el.node.file}`)
    const found = sf.getDescendants().filter((n) => n.getKindName() === el.node.kind && n.getStart() === el.node.start && n.getEnd() === el.node.end)
    if (found.length !== 1) throw new Error(`${found.length} ${el.node.kind} at ${el.node.start}-${el.node.end}`)
    return found[0]
  }
  if (el.wrapper !== 'function') throw new Error(`an element of wrapper ${String(el.wrapper)}`)
  const sf = project.getSourceFile(el.node.file)
  if (sf === undefined) throw new Error(`no source file ${el.node.file}`)
  const found = collectFunctions(sf).filter((f) => f.getName() === el.name && f.getStartLineNumber() === el.line)
  if (found.length !== 1) throw new Error(`${found.length} functions named ${el.name} at line ${el.line}`)
  return found[0]
}

const out = { identical: 0, decided: 0, different: [], unreplayed: [], known: [], stale: [] }
// The host cases' decided answers, judged across the three files (finding 6127). A pin may name the
// folder of the `typescript` this tree's eess-ts resolves, its own, as `<EESS-TS-TYPESCRIPT>` (bug
// 0725: a project that resolves no `typescript` is checked with it, its lib files read from there).
const OWN_TYPESCRIPT = dirname(createRequire(join(PKG, 'package.json')).resolve('typescript/package.json'))
const pinned = decided(join(CASES, 'host'), ['replay/ts-host-cases.mjs'], (answer) =>
  JSON.parse(JSON.stringify(answer).replaceAll('<EESS-TS-TYPESCRIPT>', OWN_TYPESCRIPT)),
)
const same = (key, a, b) => (a === b ? out.identical++ : out.different.push({ key, recorded: a, replayed: b }))

async function elementCase(file, c) {
  const p = c.projects?.[0]
  if (c.projects?.length !== 1 || p.kind !== 'disk' || p.handBuilt !== true || p.how !== 'project') throw new Error('not one project the test built by hand from a tsconfig')
  const project = handBuilt(here(p.tsconfig[0]))
  process.chdir(here(c.cwd))
  const token = await built(here(c.plan.chain), c.method)
  const elements = here(c.elements).map((el) => elementOf(el, project))
  const answer = here(c.answer)
  if (c.method === 'test') {
    same(`${file}#${c.key}`, JSON.stringify(answer.value), JSON.stringify(token.test(elements[0])))
  } else if (c.method === 'evaluate') {
    const found = token.evaluate(elements, c.context)
    same(`${file}#${c.key}`, JSON.stringify(answer.violations.map(whole)), JSON.stringify(found.map(recordedShape).map(whole)))
  } else throw new Error(`method ${c.method}`)
}

async function diagnoseCase(file, c) {
  if (c.function !== 'diagnose') throw new Error(`function ${c.function}`)
  process.chdir(here(c.cwd))
  const [rules, project] = here(c.args)
  const made = await Promise.all(rules.map((r) => built(r.chain)))
  const target = project === undefined || project === null ? undefined : await built(project.chain)
  const findings = entries['@nielspeter/eess-ts'].diagnose(made, target)
  same(`${file}#${c.key}`, JSON.stringify(here(c.output)), JSON.stringify(findings))
}

async function each(dir, pick, replay) {
  for (const file of readdirSync(dir).filter((f) => f.endsWith('.json') && f !== 'known-differences.json' && f !== 'decided.json').sort()) {
    const data = JSON.parse(readFileSync(join(dir, file), 'utf8'))
    for (const c of (data.cases ?? []).filter(pick)) {
      try {
        await replay(file, c)
      } catch (error) {
        out.unreplayed.push({ key: `${file}#${c.key}`, why: String(error?.message ?? error).split('\n')[0] })
      }
    }
  }
}

/**
 * Each scenario's answer as `record/ts-host-scenarios.mjs`' `answersOf` makes it (in
 * `<eess>/packages/ts`, the clone's folder written `<EESS>`), one scenario at a time (finding 6002):
 * after each, eess-ts's caches are dropped (`resetProjectCache()`, eess's own way to isolate its
 * tests, which drops the native handle and what it keeps, ADR-025 clause 12) and the event loop runs
 * once, so V8 lets go of what the scenario's `WeakRef`s kept for the job (ECMA-262's
 * `AddToKeptObjects`). Made in one job with nothing dropped, as `answersOf` makes them, every project
 * a scenario built by hand stays to the end, with the TypeScript checker the native handle built for
 * it (finding 6014): past Node's default 4 GB heap at 195e6b3.
 */
async function apart(scenarios, pkg) {
  const answers = {}
  const cwd = process.cwd()
  process.chdir(join(pkg.eess, 'packages', 'ts'))
  try {
    for (const [name, scenario] of Object.entries(scenarios)) {
      answers[name] = JSON.parse(JSON.stringify(await scenario(pkg)).replaceAll(pkg.eess, '<EESS>'))
      pkg.ts.resetProjectCache()
      await new Promise((resolve) => setImmediate(resolve))
    }
  } finally {
    process.chdir(cwd)
  }
  return answers
}

/**
 * `cases/host/<file>`: each scenario of `module` made again of this package, its answer compared
 * whole: `eess-ts.json` (`record/ts-host-scenarios.mjs`, made {@link apart}), `eess-ts-unreached.json`
 * (the kernel's paths eess's own tests do not reach, `record/ts-host-unreached.mjs`, finding 5954),
 * `eess-ts-doctor.json` (`doctor`'s test-runner sentence, `record/ts-host-doctor.mjs`, finding 6004).
 */
async function hostCases(file, module, oneByOne = false) {
  const { answersOf, packageAt, scenarios } = await import(module)
  const recorded = JSON.parse(readFileSync(join(CASES, 'host', file), 'utf8'))
  const known = new Set(Object.keys(scenarios))
  for (const c of recorded.cases) if (!known.has(c.key)) out.unreplayed.push({ key: `host/${file}#${c.key}`, why: 'no scenario of that name' })
  let answers
  try {
    const pkg = await packageAt(PKG, EESS)
    answers = oneByOne ? await apart(scenarios, pkg) : await answersOf(pkg)
  } catch (error) {
    out.unreplayed.push({ key: `host/${file}`, why: String(error?.message ?? error).split('\n')[0] })
    return
  }
  // A difference this repository knows, by its record: counted apart, never as identical.
  const knownPath = join(CASES, 'host', 'known-differences.json')
  const listed = existsSync(knownPath) ? JSON.parse(readFileSync(knownPath, 'utf8')) : {}
  for (const c of recorded.cases.filter((c) => known.has(c.key))) {
    const key = `host/${file}#${c.key}`
    const [a, b] = [JSON.stringify(c.answer), JSON.stringify(answers[c.key])]
    pinned.judge(`${file}#${c.key}`, a !== b, listed[`${file}#${c.key}`] !== undefined, () => answers[c.key])
    if (a !== b && listed[`${file}#${c.key}`] !== undefined) out.known.push({ key, why: listed[`${file}#${c.key}`].cause })
    else if (a !== b && pinned.has(`${file}#${c.key}`)) out.decided++
    else same(key, a, b)
  }
  // An entry that hides no difference fails the replay (finding 0014): its case identical now, or no
  // case of the file named so.
  for (const id of Object.keys(listed).filter((k) => k.startsWith(`${file}#`))) {
    const c = recorded.cases.find((x) => `${file}#${x.key}` === id)
    if (pinned.has(id)) out.stale.push(`${id}: listed, and decided too: an intended change is pinned in decided.json, never known`)
    else if (c === undefined || !known.has(c.key)) out.stale.push(`${id}: listed, but names no case replayed here`)
    else if (JSON.stringify(c.answer) === JSON.stringify(answers[c.key])) out.stale.push(`${id}: listed, but identical now`)
  }
}

await each(join(CASES, 'eess-ts-elements'), (c) => readsTypes(c.plan) && c.elements.every((e) => e.wrapper === 'function'), elementCase)
await each(join(CASES, 'eess-ts-elements'), (c) => readsTypes(c.plan) && c.elements.length > 0 && c.elements.every((e) => e.wrapper === undefined && ELEMENT_KINDS.has(e.node?.kind)), elementCase)
await each(join(CASES, 'queries', 'eess-ts'), (c) => c.function === 'diagnose' && readsTypes(c.args), diagnoseCase)
await hostCases('eess-ts.json', '../record/ts-host-scenarios.mjs', true)
await hostCases('eess-ts-unreached.json', '../record/ts-host-unreached.mjs')
await hostCases('eess-ts-doctor.json', '../record/ts-host-doctor.mjs')

process.chdir(resolve(import.meta.dirname))
// A pin no case of the three files is keyed by is no longer used (each file was replayed whole).
out.stale.push(...pinned.finish(out.unreplayed.length === 0))
const summary = { identical: out.identical, decided: out.decided, decidedByRecord: pinned.summary().byRecord, different: out.different.length, known: out.known.length, stale: out.stale.length, unreplayed: out.unreplayed.length, seconds: Number(((performance.now() - started) / 1000).toFixed(2)) }
console.log(JSON.stringify(summary))
for (const d of out.different) console.log(`DIFFERENT ${d.key}\n  recorded ${d.recorded}\n  replayed ${d.replayed}`)
for (const u of out.unreplayed) console.log(`UNREPLAYED ${u.key}: ${u.why}`)
for (const k of out.known) console.log(`KNOWN ${k.key}: ${k.why}`)
for (const s of out.stale) console.log(`STALE ${s}`)
process.exit(out.different.length + out.unreplayed.length + out.stale.length === 0 ? 0 : 1)
