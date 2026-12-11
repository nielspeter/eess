// An exploratory differential (findings 4955, 4956, 5471): generated shapes around braces, dot
// files, extglobs left open and trailing backslashes, each with and without `dot`, against every
// generated path, picomatch (eess-main's) against the kernel's `examples/glob_probe.rs`. Prints the
// count, then each case where they differ with the paths and picomatch's answer, then (ERRORS=1) the
// globs the kernel refuses. What it finds is not a test: a shape decided is recorded by `record.mjs`.
//   cargo build --offline --profile quick -p eess-kernel-native --example glob_probe
//   node explore.mjs <eess-main> <target>/quick/examples/glob_probe
import { createRequire } from 'node:module'
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'

const [eess, probe] = process.argv.slice(2)
const require = createRequire(join(eess, 'package.json'))
const picomatch = require('picomatch')

const heads = ['', 'x/', '**/', 'x/**/', 'x', 'x/a']
const opts = ['*a', '?a', '*', '?', '**a', '***', '.*', '*.spec', 'a*', '[.]a', '@(a)', '!(a)', '?(a)', '*(a)', '+(a)', 'a', 'b/*a', '.a', '*/a', '**/a']
const globs = new Set()
for (const h of heads) {
  for (const o of opts) {
    for (const tail of ['', '.ts', '/c', '*']) {
      globs.add(`${h}{${o},b}${tail}`)
      globs.add(`${h}{b,${o}}${tail}`)
      globs.add(`${h}{${o}}${tail}`)
      globs.add(`${h}{c,{${o},b}}${tail}`)
    }
  }
}
// open extglobs and trailing backslashes
for (const h of ['', 'x/', 'x/b', '**/', 'x/*']) {
  for (const k of ['@', '?', '*', '+', '!']) {
    for (const rest of ['a', 'a.ts', 'a/b', '', 'a-b', 'a,b', 'a|b', 'a*', 'a/c/d', ':a']) {
      globs.add(`${h}${k}(${rest}`)
    }
  }
  for (const t of ['x\\', 'a\\\\', 'a\\\\\\', '\\', 'a*\\', '{a,b}\\', '*\\']) globs.add(`${h}${t}`)
}

const names = ['a', 'b', '.a', 'xa', '.xa', '', '.', '..', 'x.spec.ts', '.x.spec.ts', 'a.ts', '.a.ts', 'b.ts', '(a', '@(a', '(:a', ':a', '(a.ts', ':a.ts', 'a\\', 'x\\', 'a/b', '(a/b', ':a/b', 'c', 'a,b', '(a,b', 'b/c', 'a/c', '.a/c', 'xa/c', '{a,b}', '(a|b', 'b\\', '.ts', 'x']
const paths = new Set()
for (const n of names) {
  paths.add(n)
  for (const h of ['x/', 'src/', 'x/y/', 'x/.y/', 'x/b', 'x', '/']) paths.add(h + n)
}
const pathList = [...paths].filter((p) => p !== '')
const cases = []
for (const glob of globs) {
  for (const dot of [false, true]) {
    cases.push({ glob, dot, negatable: false, paths: pathList })
  }
}
const pm = cases.map((c) => {
  const m = picomatch(c.glob, { dot: c.dot })
  return c.paths.map((p) => m(p))
})
const errors = []
const ok = []
const okPm = []
for (let i = 0; i < cases.length; i++) {
  try {
    const out = execFileSync(probe, { input: JSON.stringify([cases[i]]), stdio: ['pipe', 'pipe', 'pipe'] })
    ok.push(JSON.parse(out)[0])
    okPm.push([cases[i], pm[i]])
  } catch (e) {
    errors.push(`${cases[i].glob} dot ${cases[i].dot}: ${String(e.stderr).trim()}`)
  }
}
let n = 0
const byGlob = new Map()
for (let i = 0; i < ok.length; i++) {
  const [c, answers] = okPm[i]
  for (let j = 0; j < c.paths.length; j++) {
    if (ok[i][j] !== answers[j]) {
      n++
      const k = `${c.glob} (dot ${c.dot})`
      if (!byGlob.has(k)) byGlob.set(k, [])
      byGlob.get(k).push(`${c.paths[j]}:pm=${answers[j]}`)
    }
  }
}
console.log(`${cases.length} cases x ${pathList.length} paths; ${errors.length} refused; ${n} answers differ in ${byGlob.size} cases`)
for (const [k, v] of byGlob) console.log(k, v.join(' '))
if (process.env.ERRORS) for (const e of errors) console.log('refused', e)
