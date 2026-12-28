// The recorded `membership` and `partition` cases (`cases/kernel/membership.json`,
// `partition.json`, schema `eess-kernel-cases/1`, recorded from stock eess 8595143 by
// `trace/scenarios/kernel-reading.test.ts`), replayed through the JavaScript the kernel writes for
// them (`predicatesSource`, `undecided::javascript`, ADR-025 amendment 3 clause 17), run in Node
// (finding 6164). The Rust runner (`kernel_cases`, `predicates.rs`) replays the same cases through
// the kernel's own `run` of the instruction list; this replay holds the other back end, the text
// Node runs, to the same answers.
//
//   node native/conformance/replay/kernel-predicates.mjs <eess core package dir>
//
// The package is a built `packages/core` of the native tree; its `predicatesSource` is called, so the
// library is the one the package loads (`EESS_BINDING_PATH` to name another). Each case's
// predicates are built again as the scenario wrote them, from the data each carries (a predicate's
// `answers` by element or `turns` by call, a combination's `tree`, a growing selection's `grows`),
// and the whole tree is compiled as one program, as the kernel's `undecided::Program` reads it: a
// combination is a node, not a leaf, so a `kleene` that `membership` judges is a subroutine called
// from two places, which the text writes as a function of the element (`function sN(e)`), and the
// `kleene` a `kleene.test` or `kleene.undecided` case asks is one called once, a block in the main
// routine. (The core package compiles each combination apart, finding 5710, so its own calls never
// send a nested program.) The text is loaded as the package loads it
// (`new Function('L', 'S', 'refuse', 'walks', source)`), given the leaves, a memo slot per
// `kleene`, the package's own `refuseUndecided(causes, 'test()')`, and the package's two walks
// (`undecided.ts`'s `walks`, written out here as they are there: the package does not export them).
// Its answer, or what it threw, is compared with the recorded one, which is stock's and never edited.
//
// Every case is identical, or the replay fails (exit 1): a case it cannot build again is counted
// apart and fails it too. A difference `cases/kernel/known-differences.json` lists is counted apart,
// and an intended change `cases/kernel/decided.json` pins under `cases` must answer the pinned one.
// The replay also counts the shapes of the text it ran (subroutines written as functions, blocks
// written in the main routine) and fails when the cases no longer reach one, so the proof keeps
// proving what it is for. A block written inside a function is counted and not required: only a
// two-valued combination over an input that can be undecided writes one, and stock's combinators
// never make that (finding 6171).
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { decided } from './decided.mjs'

// Stock's answers were recorded with no workspace named. A GitHub annotation names its file from
// `GITHUB_WORKSPACE` where that holds the file (bug 1091), and CI's clone of stock stands inside its
// workspace: with the variable left in, an answer in the github format would turn on where the
// runner put the clone.
// What a run with the variable set answers is held by the kernel's
// `an_annotation_names_its_file_from_the_repository_s_folder`; no case here writes a report.
delete process.env.GITHUB_WORKSPACE

const [pkgArg] = process.argv.slice(2)
if (pkgArg === undefined) {
  console.error('usage: kernel-predicates.mjs <eess core package dir>')
  process.exit(2)
}
const started = performance.now()
const PKG = resolve(pkgArg)
const CASES = resolve(import.meta.dirname, '../cases/kernel')
const load = (rel) => import(pathToFileURL(join(PKG, 'dist', rel)).href)
const { predicatesSource } = await load('native-seam.js')
const { refuseUndecided } = await load('internal.js')

/** `undecided.ts`'s doors (`undecided::list::Asked`) that these cases ask. */
const DOOR = { partition: 0, all: 1, any: 2, test: 3, undecided: 4 }

/** `undecided.ts`'s `walks`, as the package writes them (finding 5720). */
const walks = {
  each(elements, step) {
    const places = []
    const kept = []
    const causes = []
    for (let i = 0; i < elements.length; i++) step(elements[i], i, places, kept, causes)
    return [places, kept, causes]
  },
  filter(elements, step) {
    const places = []
    const kept = []
    const causes = []
    const length = elements.length
    for (let i = 0; i < length; i++) if (i in elements) step(elements[i], i, places, kept, causes)
    return [places, kept, causes]
  },
}
const refuse = (causes) => {
  refuseUndecided(causes, 'test()')
}

const isFunction = (v) => v !== null && typeof v === 'object' && v.$notData === 'function'

/** A recorded answer read as the scenario's `read(e)` reads it: `{ throws }` throws. */
function answered(a) {
  if (a !== null && typeof a === 'object' && !Array.isArray(a) && typeof a.throws === 'string') throw new Error(a.throws)
  return a
}

/**
 * The predicates of a case built again, and their tree as the kernel reads it: `leaves` the
 * functions the program's leaves number, `code` the program (`undecided::Program::read`'s numbers),
 * `slots` how many memo slots its `kleene` nodes name. `state.elements` is the array a `grows`
 * predicate pushes onto; `state.turn` the case's turn, which every call of a predicate by turns takes.
 */
function build(predicates, state, kleeneOp) {
  const leaves = []
  const ids = new Map()
  let slots = 0
  /** A leaf: the predicate as the scenario wrote it, answering by element or by turn. */
  const leaf = (data, three, grows, description) => {
    const read =
      data.answers !== undefined
        ? (e) => answered(Object.hasOwn(data.answers, String(e)) ? data.answers[String(e)] : false)
        : () => answered(data.turns[state.turn++] ?? false)
    const value = (e) => {
      const a = read(e)
      return a !== null && typeof a === 'object' && !Array.isArray(a) && 'value' in a ? a.value : a === true
    }
    const left = [...(grows ?? [])]
    const test = grows === undefined
      ? value
      : (e) => {
          const answer = value(e)
          const next = left.shift()
          if (next !== undefined) state.elements.push(next)
          return answer
        }
    const p = { description, test }
    if (three) p.undecided = (e) => { const a = read(e); return Array.isArray(a) ? [...a] : [] }
    leaves.push(p)
    return { leaf: leaves.length - 1, three }
  }
  const threeValued = (n) => (n.leaf !== undefined ? n.three : n.kind === 'kleene' || n.kind === 'negated')
  /** A tree, each combination of the kind stock makes of its inputs: three-valued when one of them is. */
  const spec = (t) => {
    if (t.leaf !== undefined) return leaf({ answers: t.leaf }, t.undecided === true)
    if (t.turns !== undefined) return leaf({ turns: t.turns }, t.undecided === true)
    for (const op of ['all', 'any']) {
      if (t[op] === undefined) continue
      const inputs = t[op].map(spec)
      if (!inputs.some(threeValued)) return { kind: 'two', op, inputs }
      let slot = t.id === undefined ? undefined : ids.get(t.id)
      if (slot === undefined) {
        slot = slots++
        if (t.id !== undefined) ids.set(t.id, slot)
      }
      return { kind: 'kleene', op, inputs, slot }
    }
    if (t.not === undefined) throw new Error(`not a tree: ${JSON.stringify(t)}`)
    const input = spec(t.not)
    return { kind: threeValued(input) ? 'negated' : 'not', input }
  }
  const predicate = (p) => {
    if (p.tree !== undefined) return spec(p.tree)
    const data = p.answers !== undefined ? { answers: p.answers } : p.turns !== undefined ? { turns: p.turns } : undefined
    if (data === undefined) throw new Error('a predicate with no answers')
    return leaf(data, isFunction(p.undecided), p.grows, p.description)
  }
  // `kleene(predicates, op)` itself, asked by its own members: one root, a `kleene` whatever its inputs.
  const roots = kleeneOp === undefined ? predicates.map(predicate) : [{ kind: 'kleene', op: kleeneOp, slot: slots++, inputs: predicates.map(predicate) }]
  const code = [roots.length]
  const write = (n) => {
    if (n.leaf !== undefined) code.push(0, n.leaf, n.three ? 3 : 0)
    else if (n.kind === 'two') { code.push(1, n.op === 'all' ? 0 : 1, n.inputs.length); n.inputs.forEach(write) }
    else if (n.kind === 'kleene') { code.push(3, n.op === 'all' ? 0 : 1, n.slot, n.inputs.length); n.inputs.forEach(write) }
    else { code.push(n.kind === 'not' ? 2 : 4); write(n.input) }
  }
  roots.forEach(write)
  return { leaves, code, slots }
}

/** A recorded value made again (`{ $hole }`, `{ $undefined }`), for the elements of a partition. */
function elementsOf(recorded) {
  const out = []
  out.length = recorded.length
  recorded.forEach((v, i) => {
    if (v !== null && typeof v === 'object' && v.$hole === true) return
    out[i] = v !== null && typeof v === 'object' && v.$undefined === true ? undefined : v
  })
  return out
}

/** A value as the recorder writes it (`trace/setup.mjs`'s `encode`, for what these answers hold). */
function encode(value) {
  if (value === undefined) return { $undefined: true }
  if (value === null || typeof value !== 'object') return value
  if (value instanceof Error) {
    const own = {}
    for (const k of Object.keys(value)) own[k] = encode(value[k])
    for (let p = Object.getPrototypeOf(value); p && p !== Error.prototype && p !== Object.prototype; p = Object.getPrototypeOf(p)) {
      for (const k of Object.getOwnPropertyNames(p)) {
        const d = Object.getOwnPropertyDescriptor(p, k)
        if (d?.get && !(k in own)) own[k] = encode(value[k])
      }
    }
    return { $error: value.name, message: value.message, ...(Object.keys(own).length ? { props: own } : {}) }
  }
  if (Array.isArray(value)) {
    const items = []
    for (let i = 0; i < value.length; i++) items.push(i in value ? encode(value[i]) : { $hole: true })
    return items
  }
  return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, encode(v)]))
}

/** JSON with each object's keys in order: key order is not a difference (SCHEMA.md). */
const canonical = (v) => JSON.stringify(v, (_, x) => (x !== null && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) : x))

/** The shapes of a text: its subroutines written as functions, and the blocks written in them and in the main routine. */
const shapes = { texts: 0, functions: 0, blocksInMain: 0, blocksInFunctions: 0 }
const REQUIRED = ['texts', 'functions', 'blocksInMain']
const texts = new Set()
function count(source) {
  if (texts.has(source)) return
  texts.add(source)
  shapes.texts++
  // Each routine starts a line: `function sN(e){`, `function step(…){` or `return function run(…){`.
  const parts = source.split(/^(?=function |return function )/m)
  for (const part of parts) {
    const blocks = (part.match(/^c\d+:\{$/gm) ?? []).length
    if (/^function s\d+\(e\)\{$/m.test(part)) {
      shapes.functions++
      if (blocks > 0) shapes.blocksInFunctions++
    } else shapes.blocksInMain += blocks > 0 ? 1 : 0
  }
}

/**
 * The door asked of the case's predicates through the kernel's text: `{ output }` or `{ threw }`,
 * and the elements after. A member of `kleene` (`kleene.test`, `kleene.undecided`) is asked of the
 * `kleene` its receiver made, as the core package's `kleene` asks its run: `test`'s answer `=== true`,
 * `undecided`'s the causes.
 */
function judged(c) {
  const partition = c.function === 'partition'
  const member = /^kleene\.(test|undecided)$/.exec(c.function)?.[1]
  const state = { turn: 0, elements: partition ? elementsOf(c.input[0]) : undefined }
  const { leaves, code, slots } =
    member !== undefined ? build(c.receiver.input[0], state, c.receiver.input[1]) : build(partition ? c.input[1] : c.input[0], state)
  const door = member !== undefined ? DOOR[member] : partition ? DOOR.partition : DOOR[c.input[1]]
  if (door === undefined) throw new Error(`not a combination: ${JSON.stringify(c.input[1])}`)
  const source = predicatesSource(Int32Array.from(code), door, false)
  count(source)
  // As the core package loads it (`undecided.ts`'s `loadedOf`): the kernel's text, built from numbers only.
  // eslint-disable-next-line no-new-func -- the kernel's text, run as the package runs it
  const make = new Function('L', 'S', 'refuse', 'walks', source)
  const run = make(leaves, Array.from({ length: slots }, () => ({})), refuse, walks)
  let answer
  try {
    if (partition) {
      const [walk, step] = run
      const r = walk(state.elements, step)
      answer = { output: encode({ elements: r[1], undecided: Array.isArray(r[2]) ? r[2] : [] }) }
    } else {
      const e = c.input[member !== undefined ? 0 : 2]
      const value = run(e !== null && typeof e === 'object' && e.$undefined === true ? undefined : e)
      if (member === 'test') answer = { output: value === true }
      else answer = { output: encode(member === undefined && typeof value === 'boolean' ? value : Array.isArray(value) ? value : []) }
    }
  } catch (error) {
    answer = { threw: encode(error) }
  }
  if (c.inputAfter !== undefined) answer.elementsAfter = encode(state.elements)
  return answer
}

/** The recorded answer in the shape {@link judged} gives. */
function recordedOf(c) {
  const out = 'threw' in c ? { threw: c.threw } : { output: c.output }
  if (c.inputAfter !== undefined) out.elementsAfter = c.inputAfter[0]
  return out
}

/** Whether every predicate of the case carries what it answers as data (`predicates.rs`'s `answered_by_data`). */
const byData = (list) => Array.isArray(list) && list.every((p) => p?.answers !== undefined || p?.turns !== undefined || p?.tree !== undefined)

const listed = JSON.parse(readFileSync(join(CASES, 'known-differences.json'), 'utf8'))
const known = listed.cases ?? listed
const pinned = decided(CASES, ['cases'])
const out = { identical: 0, decided: 0, different: [], known: [], unreplayed: [] }
const byFunction = {}
for (const name of ['membership', 'partition', 'written/kleene.test', 'written/kleene.undecided']) {
  const file = JSON.parse(readFileSync(join(CASES, `${name}.json`), 'utf8'))
  byFunction[name] = 0
  for (const c of file.cases) {
    const key = `kernel/${name}.json#${c.key}`
    if (!byData(name === 'partition' ? c.input[1] : name === 'membership' ? c.input[0] : c.receiver?.input?.[0])) {
      out.unreplayed.push({ key, why: 'a predicate that carries no answers as data' })
      continue
    }
    let got
    try {
      got = judged(c)
    } catch (error) {
      out.unreplayed.push({ key, why: `not built again: ${error instanceof Error ? error.message : String(error)}` })
      continue
    }
    byFunction[name]++
    const [a, b] = [canonical(recordedOf(c)), canonical(got)]
    pinned.judge(c.key, a !== b, known[c.key] !== undefined, () => got)
    if (a === b) out.identical++
    else if (known[c.key] !== undefined) out.known.push({ key, why: known[c.key].cause ?? JSON.stringify(known[c.key]) })
    else if (pinned.has(c.key)) out.decided++
    else out.different.push({ key, recorded: a, replayed: b })
  }
}
// Not every pin of `cases/kernel/decided.json` is of these two functions: the run is not complete.
const problems = pinned.finish(false)
const unreached = REQUIRED.filter((k) => shapes[k] === 0)

const summary = { identical: out.identical, decided: out.decided, different: out.different.length, known: out.known.length, unreplayed: out.unreplayed.length, problems: problems.length, cases: byFunction, shapes, seconds: Number(((performance.now() - started) / 1000).toFixed(2)) }
console.log(JSON.stringify(summary))
for (const d of out.different) console.log(`DIFFERENT ${d.key}\n  recorded ${d.recorded}\n  replayed ${d.replayed}`)
for (const u of out.unreplayed) console.log(`UNREPLAYED ${u.key}: ${u.why}`)
for (const k of out.known) console.log(`KNOWN ${k.key}: ${k.why}`)
for (const p of problems) console.log(`DECIDED ${p}`)
for (const s of unreached) console.log(`UNREACHED no case's text has ${s}: the replay no longer proves what it is for (finding 6164)`)
process.exit(out.different.length + out.unreplayed.length + problems.length + unreached.length === 0 ? 0 : 1)
