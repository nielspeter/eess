// A source differential (finding 5595): for generated and random globs, with and without `dot`, the
// regex source picomatch (eess-main's) writes, character for character, against the one the
// kernel's port writes (`examples/picomatch_source.rs`), and whether each compiles (V8's `RegExp`,
// regress). A glob picomatch never returns on (four or more backslashes ending a glob outside its
// fast branch) is not given to picomatch; the port must refuse exactly those. Prints the counts, then
// each glob where they differ.
//   cargo build --offline --profile quick -p eess-kernel-native --example picomatch_source
//   node sources.mjs <eess-main> <target>/quick/examples/picomatch_source [random count] [seed]
import { createRequire } from 'node:module'
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'

const [eess, probe, randomCount = '20000', seedArg = '5595'] = process.argv.slice(2)
const require = createRequire(join(eess, 'package.json'))
// `picomatch`'s entry wraps `lib/picomatch.js`; the source is captured where that module compiles it.
const picomatch = require('picomatch/lib/picomatch')

let captured
const toRegex = picomatch.toRegex
picomatch.toRegex = (source, options) => {
  captured = source
  return toRegex(source, options)
}

const globs = new Set()
// The shapes the kernel's reader does not translate itself.
const heads = ['', 'x/', '**/', 'x/**/', 'x', '!', './', 'docs/']
const extglobs = ['@', '?', '*', '+', '!']
const bodies = ['a/b|c', 'a/**|c', '**/x', 'a/|b', 'b|a/c/d', '*/a', 'a/*', '**', 'a|b/', 'x/@(a|b)', 'a/b', '/a', 'a/', '.a/b|c']
const tails = ['', '/*.md', '.md', '/c', '*', '/**', '.ts', '/']
for (const h of heads) for (const k of extglobs) for (const b of bodies) for (const t of tails) globs.add(`${h}${k}(${b})${t}`)
for (const h of heads) for (const k of extglobs) for (const r of ['a', 'a|b', 'a*', 'a/b', '{a,b}', '[ab]', 'a\\', '?']) globs.add(`${h}${k}(${r}`)
for (const h of ['**/', 'x/**/', '**/x/', 'a/**/b/']) for (const o of ['*', '***', '****', '*,*', '?']) for (const t of ['', '.ts', '/c', '*']) {
  globs.add(`${h}{${o},b}${t}`)
  globs.add(`${h}{b,${o}}${t}`)
}
for (const h of ['', 'x', 'x/', 'x/a', '*', '{a,b}', 'x/*', '[ab]', '@(a)']) for (let n = 1; n <= 7; n++) for (const t of ['', 'b', '/b', '*']) globs.add(`${h}${'\\'.repeat(n)}${t}`)
for (const g of ['[[:alpha:]]', 'x/[[:digit:]]*', '[[:foo:]]', '"a*"/b', 'x/"{a,b}"', '{a..c}', 'x/{1..3}.md', '{a..c,d}', '(a|b)', 'x/(a)/*', ')', 'a)b', '((a)', '[!a]/b', '[^a]', 'x/[a-]', '[]a]', '$a/^b', 'x/a+b', '+(a)', 'x/+', '(?:a)', '?(?a)', '!(?a)', 'a/!b', '!!a/b', '!!!a', '\\!a', 'x/./a', '../a', '.*', '.*/a', '*.md', '**/*.md', '*.*', '**/.*', '*/*', 'a/**/**/b', '**/**', '***', 'x/***/y']) globs.add(g)

// Random globs over the characters picomatch reads.
// mulberry32: a 32-bit generator in integer arithmetic, so a seed gives the same globs every run.
let seed = Number(seedArg) >>> 0
const rand = (n) => {
  seed = (seed + 0x6d2b79f5) >>> 0
  let t = seed
  t = Math.imul(t ^ (t >>> 15), t | 1)
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
  return ((t ^ (t >>> 14)) >>> 0) % n
}
const alphabet = ['a', 'b', '/', '/', '*', '*', '?', '!', '@', '+', '(', ')', '[', ']', '{', '}', ',', '.', '\\', '\\', '|', '"', ':', '^', '$', '-', ' ', 'B', 'c', 'd', 'k', 'u', 'x', '0', '1', '2', 'w', '<', '=', '#', '\n']
for (let i = 0; i < Number(randomCount); i++) {
  const len = 1 + rand(14)
  let g = ''
  for (let j = 0; j < len; j++) g += alphabet[rand(alphabet.length)]
  globs.add(g)
}

const fast = (g) => {
  const input = g.startsWith('./') ? g.slice(2) : g
  return !/(^[*!]|[/()[\]{}"])/.test(input)
}
const hangs = (g) => {
  const input = g.startsWith('./') ? g.slice(2) : g
  return !fast(g) && /\\{4,}$/.test(input)
}

const cases = []
for (const glob of globs) for (const dot of [false, true]) cases.push({ glob, dot })
const ported = JSON.parse(execFileSync(probe, { input: JSON.stringify(cases), maxBuffer: 1 << 30 }))
let same = 0
let hung = 0
const differ = []
for (let i = 0; i < cases.length; i++) {
  const { glob, dot } = cases[i]
  const mine = ported[i]
  if (hangs(glob)) {
    hung++
    if (mine.error === undefined || !mine.error.includes('never returns')) differ.push(`${JSON.stringify(glob)} dot ${dot}: picomatch never returns; port ${JSON.stringify(mine)}`)
    continue
  }
  captured = undefined
  let threw
  try {
    picomatch.makeRe(glob, { dot })
  } catch (e) {
    threw = String(e)
  }
  if (threw !== undefined) {
    differ.push(`${JSON.stringify(glob)} dot ${dot}: picomatch threw ${threw}; port ${JSON.stringify(mine)}`)
    continue
  }
  let compiles = true
  try {
    new RegExp(captured)
  } catch {
    compiles = false
  }
  if (mine.source === captured && mine.compiles === compiles) same++
  else differ.push(`${JSON.stringify(glob)} dot ${dot}: picomatch ${JSON.stringify(captured)} ${compiles}; port ${JSON.stringify(mine)}`)
}
console.log(`${cases.length} cases (${globs.size} globs); ${same} the same source; ${hung} picomatch never returns on, refused; ${differ.length} differ`)
for (const d of differ) console.log(d)
process.exit(differ.length === 0 ? 0 : 1)
