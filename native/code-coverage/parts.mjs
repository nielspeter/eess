// The parts CI divides `run.sh tests` into, and the proof that together they ran every test target once.
//   cargo metadata … | node code-coverage/parts.mjs filter <part> [crates left out…]   Cargo's target flags
//   node code-coverage/parts.mjs ran <part> <profiles> <build s> <tests s> < <cargo's output>   the record
//   cargo metadata … | node code-coverage/parts.mjs check <folder> [crates left out…]   the proof, in the merge
// A part is the integration tests it names here, in whichever crate they are; `rest` is every target no
// part names, so a new test runs there without a word here. It selects targets and never crates (`-p`):
// Cargo gives a crate's dependencies other features when it is selected alone, so its objects would be
// other ones than an undivided run's, and the report reads its lines and functions from the objects.
// `check` trusts none of this: it reads which targets each part says Cargo ran, and compares them with
// Cargo's own list of the workspace in this checkout. Exits: 1 a target or a part is missing, or ran twice;
// 2 an input it cannot read. Tests: `node --test code-coverage/parts.test.mjs` (in the job `coverage`).
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { pathToFileURL } from 'node:url'

export const REST = 'rest'
// Even by time: the job `coverage` prints what each part took. Move a name when one part is far dearer.
const NAMED = {
  'gate-mutations': ['gate_mutations'],
  'py-rules': ['rule_laws', 'rule_runs'],
  'ts-and-seam': ['conformance', 'query_cases', 'rule_cases', 'seam'],
}
export const PARTS = [...Object.keys(NAMED), REST]

// Cargo's own list: every target `cargo test --lib --bins --tests` runs, of every crate not left out.
export function targetsOf(metadata, leftOut = []) {
  const members = metadata.packages.filter((p) => metadata.workspace_members.includes(p.id))
  const unknown = leftOut.filter((name) => !members.some((p) => p.name === name))
  if (unknown.length) throw new Error(`left out, but not in the workspace: ${unknown.join(', ')}`)
  return members
    .filter((p) => !leftOut.includes(p.name))
    .flatMap((p) =>
      p.targets
        .filter((t) => t.test)
        .map((t) => ({
          key: `${p.name} ${relative(join(p.manifest_path, '..'), t.src_path)}`,
          kind: t.kind.includes('test') ? 'test' : t.kind[0],
          name: t.name,
        })),
    )
}

// The flags that make Cargo run one part's targets. A name that is no integration test is refused: a test
// renamed would otherwise move to `rest` unseen, and the parts would no longer be even.
export function filterOf(part, targets, named = NAMED) {
  const tests = [...new Set(targets.filter((t) => t.kind === 'test').map((t) => t.name))]
  const taken = Object.values(named).flat()
  const gone = taken.filter((name) => !tests.includes(name))
  if (gone.length) throw new Error(`named in parts.mjs, but no integration test: ${gone.join(', ')}`)
  const flags = (names) => names.flatMap((name) => ['--test', name])
  if (part === REST) return ['--lib', '--bins', ...flags(tests.filter((name) => !taken.includes(name)))]
  if (!Object.hasOwn(named, part)) throw new Error(`no part "${part}": ${[...Object.keys(named), REST].join(', ')}`)
  return flags(named[part])
}

// The targets Cargo says it runs: `Running [unittests] <source> (<target>/build/<crate>/<hash>/out/<file>)`.
// Another shape of line gives no target, and the check then finds them all missing. `file` is the target's
// executable from the profile's folder, as run.sh packs it.
export function ranIn(output) {
  const plain = output.replace(/\x1b\[[0-9;]*m/g, '')
  return [...plain.matchAll(/^\s+Running (?:unittests )?(\S+) \(\S*?\b(build\/([^/\s]+)\/[0-9a-f]+\/out\/\S+)\)$/gm)].map(
    (m) => ({ key: `${m[3]} ${m[1]}`, file: m[2] }),
  )
}

// What is wrong with the parts' records, against Cargo's list: nothing, when every part handed over its
// profiles and the executable of each target it ran, and every target ran in exactly one part. The report
// counts a line only where an executable names it, so one that is missing could raise a figure.
export function problemsOf(targets, records, parts = PARTS) {
  const problems = []
  const ranBy = new Map()
  for (const part of parts) {
    const of = records.filter((r) => r.part === part)
    if (of.length === 0)
      problems.push(
        `the part "${part}" handed over no record: it failed or was cancelled, or it ran more than a day ago ` +
          '(what a part hands over is kept for one day: rerun all jobs then, not the failed ones)',
      )
    if (of.length > 1) problems.push(`the part "${part}" handed over ${of.length} records`)
  }
  for (const r of records) {
    if (!parts.includes(r.part)) problems.push(`a record of "${r.part}", which is no part`)
    if (!(r.profiles > 0)) problems.push(`the part "${r.part}" collected no profiles`)
    if (!(r.profileBytes > 0)) problems.push(`the part "${r.part}" handed over no profile`)
    const packed = r.ran.filter(({ file }) => r.objects.includes(file)).length
    if (packed < r.ran.length)
      problems.push(`the part "${r.part}" handed over ${packed} of the ${r.ran.length} test executables it ran`)
    for (const { key } of r.ran) ranBy.set(key, [...(ranBy.get(key) ?? []), r.part])
  }
  for (const { key } of targets) if (!ranBy.has(key)) problems.push(`${key}: ran in no part`)
  for (const [key, by] of ranBy) {
    if (by.length > 1) problems.push(`${key}: ran ${by.length} times (${by.join(', ')})`)
    if (!targets.some((t) => t.key === key)) problems.push(`${key}: ran in ${by[0]}, and Cargo lists no such target`)
  }
  if (targets.length === 0) problems.push('Cargo lists no test target')
  return problems
}

const bytes = (file) => statSync(file, { throwIfNoEntry: false })?.size ?? 0
const inArchive = (file) =>
  existsSync(file) ? execFileSync('tar', ['--zstd', '-tf', file], { encoding: 'utf8' }).split('\n') : []
export function readRecords(folder) {
  return readdirSync(folder)
    .filter((f) => f.endsWith('.json'))
    .map((f) => {
      const r = JSON.parse(readFileSync(join(folder, f), 'utf8'))
      if (typeof r?.part !== 'string' || !Array.isArray(r.ran)) throw new Error(`${f} is no part's record`)
      const file = join(folder, r.part)
      return { ...r, profileBytes: bytes(`${file}.profraw`), objectBytes: bytes(`${file}.tar.zst`), objects: inArchive(`${file}.tar.zst`) }
    })
}

function main([command, first, ...others]) {
  const input = readFileSync(0, 'utf8')
  if (command === 'filter') {
    console.log(filterOf(first, targetsOf(JSON.parse(input), others)).join(' '))
  } else if (command === 'ran') {
    const [profiles, build, tests] = others.map(Number)
    console.log(JSON.stringify({ part: first, profiles, build, tests, ran: ranIn(input) }, null, 2))
  } else if (command === 'check') {
    const targets = targetsOf(JSON.parse(input), others)
    const records = readRecords(first)
    const mb = (n) => `${Math.round(n / 1e6)} MB`
    for (const r of records)
      console.log(`${r.part}: ${r.ran.length} targets; built in ${r.build} s, ran in ${r.tests} s; ${r.profiles} profiles in ${mb(r.profileBytes)}, objects in ${mb(r.objectBytes)}`)
    const problems = problemsOf(targets, records)
    for (const p of problems) console.error(`COVERAGE PARTS: ${p}`)
    if (problems.length) process.exit(1)
    const crates = new Set(targets.map((t) => t.key.split(' ')[0]))
    console.log(`coverage parts: OK — ${targets.length} test targets of ${crates.size} crates, each run in one of ${records.length} parts`)
  } else throw new Error('usage: parts.mjs filter|ran|check (see its head)')
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  try { main(process.argv.slice(2)) } catch (e) { console.error(`parts.mjs: REFUSED: ${e.message}`); process.exit(2) }
}
