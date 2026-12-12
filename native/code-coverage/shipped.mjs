// Shipped code only (finding 5995): an lcov file without the code of the crates' #[cfg(test)] modules.
//   node code-coverage/shipped.mjs <in.lcov> <out.lcov>
// A test module is `#[cfg(test)]` (other attributes may follow it) on a `mod`: inline, its lines from the
// attribute to the module's closing brace; out of line (`mod tests;`), its whole file and every file in
// the folder of its submodules. Each is found in the source the lcov names (comments, strings and
// character literals are blanked before the braces are counted). Of an inline module, the line records
// (DA) and the functions that start in it (FN, FNDA) are dropped, and the totals (LF, LH, FNF, FNH) are
// counted again; an out-of-line module's record is dropped whole. Other #[cfg(test)] items (a helper
// function, a counter) stay counted. Prints what was dropped, per crate, on stderr. Refuses (exit 2) a
// source it cannot read or a test module whose closing brace it cannot find.
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'

const [input, output] = process.argv.slice(2)
const refuse = (why) => { console.error(`shipped.mjs: REFUSED: ${why}`); process.exit(2) }
if (!input || !output) refuse('usage: shipped.mjs <in.lcov> <out.lcov>')

// The text with every comment, string and character literal replaced by spaces (newlines kept), so a
// brace or an attribute inside one is not read as code.
function blank(src) {
  const out = src.split('')
  const wipe = (from, to) => { for (let k = from; k < to; k++) if (out[k] !== '\n') out[k] = ' ' }
  let i = 0
  while (i < src.length) {
    const c = src[i]
    const d = src[i + 1]
    if (c === '/' && d === '/') {
      const end = src.indexOf('\n', i)
      const stop = end < 0 ? src.length : end
      wipe(i, stop); i = stop
    } else if (c === '/' && d === '*') {
      let depth = 1, k = i + 2
      while (k < src.length && depth > 0) {
        if (src[k] === '/' && src[k + 1] === '*') { depth++; k += 2 } else if (src[k] === '*' && src[k + 1] === '/') { depth--; k += 2 } else k++
      }
      wipe(i, k); i = k
    } else if (/[rb]/.test(c) && !/[\w]/.test(src[i - 1] ?? ' ') && /^(br|r)#*"/.test(src.slice(i, i + 260))) {
      const m = src.slice(i).match(/^(br|r)(#*)"/)
      const close = `"${m[2]}`
      const end = src.indexOf(close, i + m[0].length)
      const stop = end < 0 ? src.length : end + close.length
      wipe(i, stop); i = stop
    } else if (c === '"' || (c === 'b' && d === '"' && !/[\w]/.test(src[i - 1] ?? ' '))) {
      let k = src.indexOf('"', i) + 1
      while (k < src.length && src[k] !== '"') k += src[k] === '\\' ? 2 : 1
      wipe(i, k + 1); i = k + 1
    } else if (c === "'") {
      // A character literal ('x', '\n', '\u{..}'), or a lifetime or label ('a), which is code.
      const cp = src.codePointAt(i + 1)
      const width = cp > 0xffff ? 2 : 1
      if (d === '\\') {
        let k = i + 1
        while (k < src.length && src[k] !== "'") k += src[k] === '\\' ? 2 : 1
        wipe(i, k + 1); i = k + 1
      } else if (src[i + 1 + width] === "'") {
        wipe(i, i + 2 + width); i += 2 + width
      } else i++
    } else i++
  }
  return out.join('')
}

const lineOf = (text, at) => { let n = 1; for (let k = 0; k < at; k++) if (text.charCodeAt(k) === 10) n++; return n }

// The test modules of one source: inline ones as [first, last] line ranges, out-of-line ones by name.
function testModules(src) {
  const code = blank(src)
  const inline = []
  const outOfLine = []
  const attr = /#\[cfg\(test\)\](?:\s*#\[[^\]]*\])*\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*([{;])/g
  for (const m of code.matchAll(attr)) {
    if (m[2] === ';') { outOfLine.push(m[1]); continue }
    let depth = 0, k = m.index + m[0].length - 1
    for (; k < code.length; k++) {
      if (code[k] === '{') depth++
      else if (code[k] === '}' && --depth === 0) break
    }
    if (depth !== 0) return { error: `no closing brace for the test module \`${m[1]}\` at line ${lineOf(code, m.index)}` }
    inline.push([lineOf(code, m.index), lineOf(code, k)])
  }
  return { inline, outOfLine }
}

// The folder a file's submodules live in: beside lib.rs, main.rs and mod.rs, else in a folder of its name.
const childDir = (file) => (/^(lib|main|mod)\.rs$/.test(basename(file)) ? dirname(file) : join(dirname(file), basename(file, '.rs')))

const records = readFileSync(input, 'utf8').split(/^end_of_record\n?/m).filter((r) => r.trim())
const sourceOf = (r) => r.match(/^SF:(.*)$/m)?.[1]
const crateOf = (f) => f.match(/crates\/([^/]+)\//)?.[1] ?? '(other)'
const modules = new Map()
for (const r of records) {
  const file = sourceOf(r)
  if (!file) refuse(`a record of ${input} names no source (SF)`)
  let src
  try { src = readFileSync(file, 'utf8') } catch (e) { refuse(`cannot read the source ${file}: ${e.message}`) }
  const found = testModules(src)
  if (found.error) refuse(`${file}: ${found.error}`)
  modules.set(file, found)
}
// Out-of-line test modules: their files, and the folders of their own submodules.
const testFiles = new Set()
const testDirs = []
for (const [file, { outOfLine }] of modules) {
  for (const name of outOfLine) {
    const dir = childDir(file)
    for (const f of [join(dir, `${name}.rs`), join(dir, name, 'mod.rs')]) if (existsSync(f)) testFiles.add(f)
    testDirs.push(join(dir, name) + '/')
  }
}
const isTestFile = (f) => testFiles.has(f) || testDirs.some((d) => f.startsWith(d))

const dropped = {}
const kept = []
for (const r of records) {
  const file = sourceOf(r)
  const d = (dropped[crateOf(file)] ??= { modules: 0, files: 0, lines: 0, functions: 0 })
  if (isTestFile(file)) {
    d.files++
    d.lines += [...r.matchAll(/^DA:/gm)].length
    d.functions += new Set([...r.matchAll(/^FN:(\d+),/gm)].map((m) => m[1])).size
    continue
  }
  const ranges = modules.get(file).inline
  d.modules += ranges.length
  const inTest = (line) => ranges.some(([a, b]) => line >= a && line <= b)
  const gone = new Set()
  const body = []
  for (const l of r.split('\n')) {
    if (!l) continue
    const fn = l.match(/^FN:(\d+),(.*)$/)
    if (fn && inTest(+fn[1])) { gone.add(fn[2]); continue }
    const da = l.match(/^(?:DA|BRDA):(\d+),/)
    if (da && inTest(+da[1])) { if (l.startsWith('DA:')) d.lines++; continue }
    if (/^(LF|LH|FNF|FNH|BRF|BRH):/.test(l)) continue
    if (l.startsWith('FNDA:') && gone.has(l.slice(l.indexOf(',') + 1))) continue
    body.push(l)
  }
  d.functions += new Set([...r.matchAll(/^FN:(\d+),(.*)$/gm)].filter((m) => gone.has(m[2])).map((m) => m[1])).size
  const da = body.filter((l) => l.startsWith('DA:'))
  const fns = body.filter((l) => l.startsWith('FN:'))
  const hits = new Set(body.filter((l) => /^FNDA:[1-9]/.test(l)).map((l) => l.slice(l.indexOf(',') + 1)))
  const brda = body.filter((l) => l.startsWith('BRDA:'))
  const totals = [`FNF:${fns.length}`, `FNH:${fns.filter((l) => hits.has(l.slice(l.indexOf(',') + 1))).length}`]
  if (brda.length) totals.push(`BRF:${brda.length}`, `BRH:${brda.filter((l) => !/,(-|0)$/.test(l)).length}`)
  totals.push(`LF:${da.length}`, `LH:${da.filter((l) => !l.endsWith(',0')).length}`)
  kept.push([...body, ...totals, 'end_of_record'].join('\n'))
}
writeFileSync(output, kept.map((r) => r + '\n').join(''))
for (const [crate, d] of Object.entries(dropped).sort())
  if (d.modules || d.files)
    console.error(`test code left out: ${crate}: ${d.modules} inline modules and ${d.files} module files, ${d.lines} lines, ${d.functions} functions`)
