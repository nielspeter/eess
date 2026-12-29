// The instrumented executables that are not this build's, removed before a report (finding 4075).
//   cargo … --message-format=json | node code-coverage/stale.mjs <target>/<profile> [<list>]
// `cargo llvm-cov report` reads every instrumented executable of the workspace's crates under the profile
// folder. In Cargo's build-dir layout a unit rebuilt under a new hash (a dependency, a feature or a flag
// changed) gets a new folder, <profile>/build/<package>/<hash>/out/, and the old executable stays beside
// it: it maps the same source files with their old lines and no counts, so the report counts those lines
// as missed and drops the functions whose hashes differ ("functions have mismatched data").
// Kept: the files Cargo lists for the builds piped in (an uplifted binary and its original are one file).
// Removed: every other executable at the top of the profile folder, in examples/ (no step here builds
// one), and under build/<workspace package>/. Exit 1 when a listed unit was not fresh: the profiles came
// from the build before it.
// With <list>, the paths of the kept ones are written there, for the part of a divided run that hands them
// over (run.sh part). The `fingerprint` folder beside a unit's `out` goes with it: without one,
// `cargo llvm-cov report` takes `out` for a build script's, and reads no executable in it.
import { existsSync, readFileSync, readdirSync, statSync, rmSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'

const [dir, list] = process.argv.slice(2)
const messages = readFileSync(0, 'utf8').split('\n').filter((l) => l.startsWith('{')).map((l) => JSON.parse(l))
const ours = messages.filter((m) => m.reason === 'compiler-artifact' && !m.manifest_path.includes('/vendor/'))
const rebuilt = ours.filter((m) => !m.fresh).map((m) => m.target.name)
if (rebuilt.length) {
  console.error(`stale.mjs: rebuilt now, so not the build the profiles came from: ${[...new Set(rebuilt)].join(', ')} (run: code-coverage/run.sh all)`)
  process.exit(1)
}
const keep = new Set(ours.flatMap((m) => m.filenames).map((f) => statSync(f).ino))
const packages = new Set(ours.map((m) => m.manifest_path.split('/').at(-2)))
const executables = (d) => {
  let names
  try { names = readdirSync(d) } catch { return [] }
  return names.map((n) => join(d, n)).filter((p) => { const s = statSync(p); return s.isFile() && (s.mode & 0o100) !== 0 })
}
const candidates = [...executables(dir), ...executables(join(dir, 'examples'))]
for (const p of packages) {
  for (const unit of (() => { try { return readdirSync(join(dir, 'build', p)) } catch { return [] } })())
    candidates.push(...executables(join(dir, 'build', p, unit, 'out')))
}
const stale = candidates.filter((f) => !keep.has(statSync(f).ino))
if (list) {
  const kept = candidates.filter((f) => !stale.includes(f))
  const marks = kept.map((f) => join(f, '../../fingerprint')).filter((d) => existsSync(d))
  writeFileSync(list, [...kept, ...new Set(marks)].map((f) => `${relative(dir, f)}\n`).join(''))
}
for (const f of stale) rmSync(f)
console.log(`stale instrumented executables removed: ${stale.length}${stale.length ? ` (${stale.map((f) => f.slice(dir.length + 1)).join(', ')})` : ''}`)
