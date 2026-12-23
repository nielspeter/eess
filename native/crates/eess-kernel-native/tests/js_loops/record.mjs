// Records Node's `RegExp` answers for loops in loops (bug 0905): patterns of optional groups, empty
// alternatives, counted, greedy and lazy loops, captures, lookarounds and back-references, generated
// from a seed, each over short texts, with the whole match and every capture. `tests/js_loops.rs`
// asks the engine the same. The answers are Node's, never the engine's and never a hand's.
//
//   node record.mjs                              writes answers.json beside this script
//   node record.mjs <patterns> <seed> <file>     another set, which the test reads when
//                                                EESS_JS_LOOPS names that file
//
// Left out: a pattern Node itself takes more than 4 ms for (exponential in JavaScript too; a loaded
// machine leaves out a few more, so another run can write another set), and a back-reference inside
// the group it names (`(a|a\1)c`), which the engine answers wrongly (bug 0908).
import { writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

const here = dirname(fileURLToPath(import.meta.url))
const count = Number(process.argv[2] ?? 400)
let state = Number(process.argv[3] ?? 905)
const out = resolve(process.argv[4] ?? join(here, 'answers.json'))

/** The patterns bug 0905 names, each with the texts it was measured on, those that never ended last. */
const NAMED = [
  // Matched a text it does not match.
  ['^(?:(?:aa|a)?){2}$', '', ['aaaaa', 'aaaa', 'aaa', '']],
  ['^(?:(?:(?:a|c)?b|abb)?b){2}$', '', ['abbbbbb', 'abbabb']],
  ['^(?:a(?:a|aab){0,2}?){2}$', '', ['aaaabaaaa', 'aabaab']],
  // Missed a text it matches.
  ['^(()(?:a(?:|ab??|bab){1,3})+){2}\\w{0,1}', 'm', ['aab']],
  // Never ended.
  ['(?:(a|)?)*b', '', ['aaaac', 'ac', 'aab']],
  ['(?:(?:a|)*)*b', '', ['aac', 'aab']],
  ['^((app|lib|)?/?)*\\.txt$', '', ['app.models', 'app/lib/.txt']],
  // Right before the repair too: a lazy loop resumed at the round it was at. Red where it is resumed
  // with what the loop held before (`EnterNonGreedyLoop`'s `data` in the vendored matcher).
  ['^(?:(?:ab){0,2}?c)+$', '', ['ababcababc', 'abcabc', 'cababc']],
]

// mulberry32: the same draws from a seed on every machine.
const below = (n) => {
  state = (state + 0x6d2b79f5) >>> 0
  let t = Math.imul(state ^ (state >>> 15), state | 1)
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
  return ((t ^ (t >>> 14)) >>> 0) % n
}
const pick = (list) => list[below(list.length)]
const several = (n, make) => Array.from({ length: n }, make)

const BOUNDS = ['?', '*', '+', '{0,1}', '{0,2}', '{2}', '{1,2}', '{1,3}', '{2,}', '{0}', '{0,3}', '{3}']
const loop = (atom) => atom + pick(BOUNDS) + (below(3) === 0 ? '?' : '')

/** The groups of the pattern being made: how many, and which are open where the next atom goes. */
let groups = 0
let open = []
/** A back-reference is written `\<places it may not name>#` and given its number once all are known. */
const reference = () => `\\<${open.join(',')}>#`

/** An atom, and whether a loop may be put on it. */
function atom(depth) {
  const kind = below(depth > 0 ? 16 : 7)
  if (kind < 3) return [pick(['a', 'b', 'c', '(?:ab)', '(?:aa)', '(?:ba)']), true]
  if (kind === 3) return [pick(['[ab]', '.', '[^a]', '\\w']), true]
  if (kind === 4) return below(3) === 0 ? [pick(['^', '$', '\\b', '\\B']), false] : ['a', true]
  if (kind === 5) return below(2) === 0 ? [reference(), true] : ['b', true]
  if (kind === 6) return ['', false]
  if (kind < 11) return [`(?:${alternatives(depth - 1)})`, true]
  if (kind === 15) return [`(?${pick(['=', '!', '<=', '<!'])}${alternatives(depth - 1)})`, false]
  const group = ++groups
  open.push(group)
  const inside = alternatives(depth - 1)
  open.pop()
  return [`(${inside})`, true]
}
const sequence = (depth) =>
  several(below(4) === 0 ? 0 : 1 + below(2), () => {
    const [text, loops] = atom(depth)
    return loops && below(2) === 0 ? loop(text) : text
  }).join('')
const alternatives = (depth) => several(1 + below(3), () => sequence(depth)).join('|')

function pattern() {
  groups = 0
  open = []
  const made = pick(['', '^', '']) + sequence(3) + sequence(3) + pick(['', '$', 'b', 'c$', 'x'])
  // A digit after a back-reference would be read as part of its number.
  return made.replace(/\\<([\d,]*)>#/g, (_, inside) => {
    const may = several(groups, (_, i) => i + 1).filter((g) => !inside.split(',').includes(String(g)))
    return may.length === 0 ? 'a' : `(?:\\${pick(may)})`
  })
}

const asked = new vm.Script('globalThis.answer = globalThis.ask()')
/** Each text's match as `[start, end]` per group, the whole match first, `null` for a group that took
 * no part and for no match; `undefined` where Node takes more than 4 ms. */
function nodeSays(source, flags, texts) {
  const re = new RegExp(source, `${flags}d`)
  globalThis.ask = () =>
    texts.map((t) => {
      const found = re.exec(t)
      return found === null ? null : Array.from(found.indices, (at) => at ?? null)
    })
  try {
    asked.runInThisContext({ timeout: 4 })
    return globalThis.answer
  } catch (error) {
    if (error.code !== 'ERR_SCRIPT_EXECUTION_TIMEOUT') throw error
    return undefined
  }
}

const cases = []
const keep = (source, flags, texts) => {
  const answers = nodeSays(source, flags, texts)
  if (answers !== undefined) cases.push([source, flags, texts.map((t, i) => [t, answers[i]])])
}
for (const [source, flags, texts] of NAMED) keep(source, flags, texts)
while (cases.length < NAMED.length + count) {
  const source = pattern()
  if (!source.includes('(')) continue
  const text = () => several(below(9), () => pick(['a', 'a', 'b', 'b', 'c'])).join('')
  keep(source, pick(['', '', '', '', 'i', 'u', 'm', 's']), several(6, text))
}
writeFileSync(
  out,
  `{\n "recordedBy": "crates/eess-kernel-native/tests/js_loops/record.mjs",\n "node": ${JSON.stringify(process.version)},\n "cases": [\n${cases.map((c) => `  ${JSON.stringify(c)}`).join(',\n')}\n ]\n}\n`,
)
console.log(`${cases.length} patterns -> ${out}`)
