#!/usr/bin/env node
/**
 * BENCH — the README's speed rows: `eess-ts check <rule file> --format json` over ky, hono and zod.
 *
 * Not a gate, and never run in CI: it needs the network (git fetches the three projects, npm may
 * install a published eess) and minutes of a quiet machine. `README.md` beside it says how to run it.
 *
 * For each eess named by `--eess` (default: the checkout this script is in), it stages the two rule
 * files beside a `node_modules` link to that eess, so the rule file's `@nielspeter/eess-ts` is the
 * one whose command line runs it, and times every case: a warm-up round, then `--rounds` rounds; in
 * each round the eess sides run one case back to back, which goes first turning by round and by case.
 * Wall time and the peak resident memory of the largest process come from GNU time (`%e %M`) when
 * `/usr/bin/time` is GNU's, otherwise from the clock and each Node process's own
 * `process.resourceUsage().maxRSS`. It prints the medians and ranges as a Markdown table and writes
 * every run to `results-<time>.json` in the cache folder.
 */
import { spawnSync } from 'node:child_process'
import {
  cpSync,
  existsSync,
  mkdirSync,
  openSync,
  closeSync,
  readFileSync,
  readSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs'
import { homedir, cpus, loadavg, totalmem } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'

const here = dirname(fileURLToPath(import.meta.url))
const repoRoot = resolve(here, '..', '..')

// The projects at the commits the README names. Only what git checks out is used: their own
// dependencies are not installed, as when the README's numbers were taken.
const PROJECTS = {
  zod: {
    url: 'https://github.com/colinhacks/zod.git',
    commit: 'd40c329910436e528d3c26cb1b9179e05abebf05',
    tag: '4.6.7',
  },
  hono: {
    url: 'https://github.com/honojs/hono.git',
    commit: '717dc17cb80bff270ddc557614fe3c3e1b916a1f',
    tag: 'v4.13.23',
  },
  ky: {
    url: 'https://github.com/sindresorhus/ky.git',
    commit: '3541888878c4d303a8bc2ad61815f4e048f55a5d',
    tag: 'v2.2.0',
  },
}

// Each case: a rule file over one project's tsconfig (hono's two rule files read two of its tsconfigs).
const CASES = [
  { name: 'rest-zod', rules: 'rest.rules.ts', project: 'zod', tsconfig: 'tsconfig.json' },
  { name: 'rest-hono', rules: 'rest.rules.ts', project: 'hono', tsconfig: 'tsconfig.build.json' },
  { name: 'rest-ky', rules: 'rest.rules.ts', project: 'ky', tsconfig: 'tsconfig.json' },
  { name: 'functions-zod', rules: 'functions.rules.ts', project: 'zod', tsconfig: 'tsconfig.json' },
  {
    name: 'functions-hono',
    rules: 'functions.rules.ts',
    project: 'hono',
    tsconfig: 'tsconfig.spec.json',
  },
  { name: 'functions-ky', rules: 'functions.rules.ts', project: 'ky', tsconfig: 'tsconfig.json' },
]

const USAGE = `usage: node scripts/bench/run.mjs [options]

  --eess <label>=<where>  an eess to time, repeatable; <where> is a built eess checkout
                          (npm ci && npm run build) or npm:<version> of the published packages,
                          installed into the cache. Default: this=<the checkout holding this script>
  --cases <a,b,...>       the cases to run (default: all): ${CASES.map((c) => c.name).join(', ')}
  --rounds <n>            measured rounds after the warm-up (default 5)
  --cache <dir>           where the projects, the staged rule files and the results go
                          (default: $XDG_CACHE_HOME/eess-bench, or ~/.cache/eess-bench)

example: node scripts/bench/run.mjs --eess 0.22=npm:0.22.0 --eess 1.0=.`

const { values } = parseArgs({
  options: {
    eess: { type: 'string', multiple: true },
    cases: { type: 'string' },
    rounds: { type: 'string', default: '5' },
    cache: { type: 'string' },
    help: { type: 'boolean', short: 'h' },
  },
})
if (values.help) {
  console.log(USAGE)
  process.exit(0)
}
const fail = (message) => {
  console.error(`bench: ${message}`)
  process.exit(2)
}

const rounds = Number(values.rounds)
if (!Number.isInteger(rounds) || rounds < 1) fail(`--rounds must be a whole number above 0`)
const cases = values.cases
  ? values.cases.split(',').map((n) => CASES.find((c) => c.name === n) ?? fail(`no case ${n}`))
  : CASES
const cache = resolve(
  values.cache ?? join(process.env.XDG_CACHE_HOME || join(homedir(), '.cache'), 'eess-bench'),
)
if (cache === repoRoot || cache.startsWith(repoRoot + '/'))
  fail(`the cache must be outside the checkout (check:corpus indexes every file in it)`)
mkdirSync(cache, { recursive: true })

const run = (cmd, args, options = {}) => {
  const r = spawnSync(cmd, args, { encoding: 'utf8', ...options })
  if (r.error) fail(`${cmd}: ${r.error.message}`)
  if (r.status !== 0) fail(`${cmd} ${args.join(' ')} exited ${r.status}\n${r.stderr ?? ''}`)
  return (r.stdout ?? '').trim()
}

// --- the projects ---------------------------------------------------------------------------------

function fetchProject(name) {
  const { url, commit } = PROJECTS[name]
  const dir = join(cache, 'projects', name)
  const git = (...args) => run('git', ['-C', dir, ...args])
  if (existsSync(join(dir, '.git'))) {
    const head = spawnSync('git', ['-C', dir, 'rev-parse', 'HEAD'], { encoding: 'utf8' })
    const dirty = git('status', '--porcelain', '--untracked-files=all')
    if (head.stdout?.trim() === commit && dirty === '') return dir
    rmSync(dir, { recursive: true, force: true })
  }
  console.log(`fetching ${name} ${commit} from ${url}`)
  mkdirSync(dir, { recursive: true })
  git('init', '--quiet')
  git('fetch', '--quiet', '--depth', '1', url, commit)
  git('checkout', '--quiet', '--detach', 'FETCH_HEAD')
  if (git('rev-parse', 'HEAD') !== commit) fail(`${name}: not at ${commit} after the fetch`)
  return dir
}

// --- the eess sides -------------------------------------------------------------------------------

function side(spec) {
  const at = spec.indexOf('=')
  if (at < 1) fail(`--eess wants <label>=<where>, got ${spec}`)
  const label = spec.slice(0, at)
  const where = spec.slice(at + 1)
  if (where.startsWith('npm:')) {
    const version = where.slice(4)
    const dir = join(cache, 'eess', `npm-${version}`)
    const pkg = join(dir, 'node_modules', '@nielspeter', 'eess-ts', 'package.json')
    if (!existsSync(pkg) || JSON.parse(readFileSync(pkg, 'utf8')).version !== version) {
      console.log(`installing @nielspeter/eess-ts@${version} into ${dir}`)
      mkdirSync(dir, { recursive: true })
      writeFileSync(join(dir, 'package.json'), '{ "private": true }\n')
      run('npm', ['install', '--no-audit', '--no-fund', `@nielspeter/eess-ts@${version}`], {
        cwd: dir,
        stdio: ['ignore', 'inherit', 'inherit'],
      })
    }
    const bin = JSON.parse(readFileSync(pkg, 'utf8')).bin['eess-ts']
    return { label, where, nodeModules: join(dir, 'node_modules'), cli: join(dirname(pkg), bin) }
  }
  const root = resolve(where)
  const cli = join(root, 'packages', 'ts', 'dist', 'cli', 'bin.js')
  if (!existsSync(cli)) fail(`${root} has no built eess-ts (${cli}): npm ci && npm run build there`)
  const version = JSON.parse(
    readFileSync(join(root, 'packages', 'ts', 'package.json'), 'utf8'),
  ).version
  const commit = spawnSync('git', ['-C', root, 'rev-parse', '--short', 'HEAD'], {
    encoding: 'utf8',
  })
  return {
    label,
    where: `${root} (${commit.stdout?.trim() || 'no git'}, eess-ts ${version})`,
    nodeModules: join(root, 'node_modules'),
    cli,
  }
}

// Each side's rule files sit beside a link to its node_modules, so the rule file imports the eess
// whose command line runs it. The case's folder is the working folder of its run.
function stage(s, c) {
  const dir = join(cache, 'stage', s.label, c.name)
  rmSync(dir, { recursive: true, force: true })
  mkdirSync(dir, { recursive: true })
  symlinkSync(s.nodeModules, join(dir, 'node_modules'))
  cpSync(join(here, c.rules), join(dir, c.rules))
  return dir
}

// --- one timed run --------------------------------------------------------------------------------

// GNU time prints its version on stdout, older releases on stderr; BSD's has no --version.
const timeVersion = existsSync('/usr/bin/time')
  ? spawnSync('/usr/bin/time', ['--version'], { encoding: 'utf8' })
  : null
const gnuTime = /GNU/.test(`${timeVersion?.stdout ?? ''}${timeVersion?.stderr ?? ''}`)

// Without GNU time, every Node process of the run (NODE_OPTIONS reaches its children) appends its
// own peak to a file as it exits; the run's peak is the largest.
const peakHook = join(cache, 'peak-rss.cjs')
writeFileSync(
  peakHook,
  `process.on('exit', () => require('node:fs').appendFileSync(process.env.EESS_BENCH_PEAK_FILE, process.resourceUsage().maxRSS + '\\n'))\n`,
)

function timed(s, c, dir, tsconfig) {
  const out = join(cache, 'out', s.label)
  mkdirSync(out, { recursive: true })
  const base = join(out, c.name)
  const stdout = openSync(`${base}.json`, 'w')
  const stderr = openSync(`${base}.stderr`, 'w')
  const env = { ...process.env, EESS_BENCH_TSCONFIG: tsconfig }
  const command = [s.cli, 'check', c.rules, '--format', 'json']
  const load = loadavg()[0]
  let wall
  let peakKb
  let r
  if (gnuTime) {
    const usage = `${base}.time`
    r = spawnSync('/usr/bin/time', ['-f', '%e %M', '-o', usage, process.execPath, ...command], {
      cwd: dir,
      env,
      stdio: ['ignore', stdout, stderr],
    })
    const [e, m] = readFileSync(usage, 'utf8').trim().split('\n').at(-1).split(' ')
    wall = Number(e)
    peakKb = Number(m)
  } else {
    const peakFile = `${base}.peak`
    writeFileSync(peakFile, '')
    env.EESS_BENCH_PEAK_FILE = peakFile
    env.NODE_OPTIONS = `${env.NODE_OPTIONS ?? ''} --require ${peakHook}`.trim()
    const t0 = process.hrtime.bigint()
    r = spawnSync(process.execPath, command, { cwd: dir, env, stdio: ['ignore', stdout, stderr] })
    wall = Number(process.hrtime.bigint() - t0) / 1e9
    peakKb = Math.max(0, ...readFileSync(peakFile, 'utf8').split('\n').filter(Boolean).map(Number))
  }
  closeSync(stdout)
  closeSync(stderr)
  if (r.error) fail(`${s.label} ${c.name}: ${r.error.message}`)
  // The summary opens the JSON: its first bytes hold the finding count, without reading the rest.
  const head = Buffer.alloc(4096)
  const fd = openSync(`${base}.json`, 'r')
  const n = readSync(fd, head, 0, head.length, 0)
  closeSync(fd)
  const total = /"total":\s*(\d+)/.exec(head.subarray(0, n).toString('utf8'))
  return {
    wall,
    peakMb: Math.floor(peakKb / 1024),
    exit: r.status,
    findings: total ? Number(total[1]) : null,
    load,
  }
}

// --- the rounds -----------------------------------------------------------------------------------

const sides = (values.eess?.length ? values.eess : [`this=${repoRoot}`]).map(side)
if (new Set(sides.map((s) => s.label)).size !== sides.length)
  fail('each --eess needs its own label')
for (const s of sides)
  if (!/^[A-Za-z0-9._-]+$/.test(s.label)) fail(`a label is letters, digits, . _ -: ${s.label}`)
const projectDirs = Object.fromEntries(
  [...new Set(cases.map((c) => c.project))].map((p) => [p, fetchProject(p)]),
)
const staged = new Map()
for (const s of sides) for (const c of cases) staged.set(`${s.label}/${c.name}`, stage(s, c))

const cpu = cpus()
console.log(
  `machine: ${cpu[0]?.model ?? 'unknown CPU'}, ${cpu.length} threads, ${Math.round(totalmem() / 2 ** 30)} GB, ` +
    `Node ${process.version}, ${gnuTime ? 'GNU time' : 'Node resource usage'}`,
)
for (const s of sides) console.log(`eess ${s.label}: ${s.where}`)
for (const [p, dir] of Object.entries(projectDirs))
  console.log(`project ${p}: ${PROJECTS[p].tag} (${PROJECTS[p].commit.slice(0, 7)}) at ${dir}`)

const runs = []
const log = join(cache, `results-${new Date().toISOString().replace(/[:.]/g, '-')}.json`)
for (let round = 0; round <= rounds; round++) {
  cases.forEach((c, k) => {
    const turn = (round + k) % sides.length
    for (const s of [...sides.slice(turn), ...sides.slice(0, turn)]) {
      const tsconfig = join(projectDirs[c.project], c.tsconfig)
      const r = timed(s, c, staged.get(`${s.label}/${c.name}`), tsconfig)
      runs.push({ round, warmUp: round === 0, side: s.label, case: c.name, ...r })
      writeFileSync(log, JSON.stringify({ sides, cases, runs }, null, 1))
      console.log(
        `${round === 0 ? 'warm-up' : `round ${round}`} ${c.name} ${s.label}: ${r.wall.toFixed(2)} s, ` +
          `${r.peakMb} MB, exit ${r.exit}, ${r.findings ?? '?'} findings, load ${r.load.toFixed(2)}`,
      )
    }
  })
}

// --- the table ------------------------------------------------------------------------------------

const median = (xs) => {
  const v = [...xs].sort((a, b) => a - b)
  const m = v.length >> 1
  return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2
}
const cell = (xs, digits, unit) => {
  const f = (x) => x.toFixed(digits)
  return `${f(median(xs))} ${unit} (${f(Math.min(...xs))}–${f(Math.max(...xs))})`
}
console.log(`\nmedians of ${rounds} rounds after a warm-up (range); results: ${log}\n`)
console.log(`| case | eess | wall | peak memory | exit | findings |`)
console.log(`| --- | --- | --- | --- | --- | --- |`)
for (const c of cases)
  for (const s of sides) {
    const mine = runs.filter((r) => !r.warmUp && r.case === c.name && r.side === s.label)
    const exits = [...new Set(mine.map((r) => r.exit))].join(', ')
    const findings = [...new Set(mine.map((r) => r.findings))].join(', ')
    console.log(
      `| ${c.name} | ${s.label} | ${cell(
        mine.map((r) => r.wall),
        2,
        's',
      )} | ${cell(
        mine.map((r) => r.peakMb),
        0,
        'MB',
      )} | ${exits} | ${findings} |`,
    )
  }
