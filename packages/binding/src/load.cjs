// How eess loads its native engines (finding 4150). Never throws: where no library loads, or the
// one that loads does not read eess's plan format or would abort on a panic, every request is
// answered `{"declined": "no-binary-for-this-platform", …}` (ADR-025 clause 5's list), and eess's
// seam fails the rule by that reason: no JavaScript engine answers in its place.
//
// `why` says what the user can act on (finding 6109): the platform found (with its libc on Linux),
// and whether the release ships no library for it or ships one that is not installed or did not
// load. napi's own message for a missing library blames an npm bug and asks for a reinstall, which
// cannot help on a platform the release does not ship.
//
// `index.js` picks the library for this platform, libc and architecture (the file `npm run
// build:native` writes into this package, or the `@nielspeter/eess-binding-<platform>` package npm
// installed from `optionalDependencies`, which the publish job writes), and throws when none loads.
//
// Requests and answers are `eess-plan/1` (native/conformance/eess-plan-1.schema.json). A judged
// answer is `{"stdout", "stderr", "exit"}`: `answered()` writes its stderr where the command line
// would have, on this process's stderr, and gives the rest back (finding 4178). A request that names
// `framed: true` has its judged answer framed (finding 4546): `parse()` and `answered()` read both
// forms, so a host that has them asks for it. `environment()` is what of an environment a request
// carries: the variables the library's engines read (finding 4545).
'use strict'

const READS = ['eess-plan/1']
let loaded
let why
/** The environment variables the library's engines read, as its version() names them. */
let reads

try {
  loaded = process.env.EESS_BINDING_PATH
    ? require(process.env.EESS_BINDING_PATH)
    : require('./index.js')
  const v = JSON.parse(loaded.version())
  if (!READS.every((r) => v.reads.includes(r))) {
    why = `the library reads ${v.reads.join(', ')}, not ${READS.join(', ')}`
    loaded = undefined
  } else if (v.unwinds !== true) {
    why =
      'the library was built to abort on a panic, which would end this process (build it with --profile binding)'
    loaded = undefined
  }
  if (loaded !== undefined && Array.isArray(v.env)) reads = v.env
} catch (error) {
  why = notLoaded(error)
  loaded = undefined
}

/**
 * This platform as the release's platform packages name it (`linux-x64-gnu`, `darwin-arm64`,
 * `win32-x64-msvc`), as napi's loader picks one: on Linux, glibc or musl by the runtime's report.
 */
function platform() {
  const at = `${process.platform}-${process.arch}`
  if (process.platform === 'linux') {
    const glibc = process.report?.getReport?.()?.header?.glibcVersionRuntime
    return `${at}-${glibc ? 'gnu' : 'musl'}`
  }
  return process.platform === 'win32' ? `${at}-msvc` : at
}

/** Why no library loaded, from the error the load threw. */
function notLoaded(error) {
  const first = (e) => String(e && e.message).split('\n')[0]
  if (process.env.EESS_BINDING_PATH) return `EESS_BINDING_PATH: ${first(error)}`
  const here = platform()
  const prefix = '@nielspeter/eess-binding-'
  let shipped = []
  try {
    shipped = Object.keys(require('../package.json').optionalDependencies ?? {})
      .filter((name) => name.startsWith(prefix))
      .map((name) => name.slice(prefix.length))
  } catch {
    // No package.json beside the loader (a copy made by hand): the platforms are not known.
  }
  if (shipped.length > 0 && !shipped.includes(here)) {
    return `${here}: the release ships no library for this platform, only for ${shipped.join(', ')}`
  }
  // napi's loader throws one error for every way it tried, each attempt's error the cause of the
  // next (a file beside it, the platform's package, then a WebAssembly package eess does not ship):
  // the platform package's attempt is the one that says why.
  const tried = []
  for (let e = error; e instanceof Error && tried.length < 32; e = e.cause) tried.push(e)
  const said =
    tried.find((e) => first(e).includes(`${prefix}${here}`)) ?? tried[tried.length - 1] ?? error
  return `${here}: the library's package ${prefix}${here} is not installed or did not load (${first(said)})`
}

const declined = JSON.stringify({ declined: 'no-binary-for-this-platform', detail: why })

/**
 * An answer's text, read, nothing written. A framed judged answer is its head (`stderr`, `exit`),
 * and `stdout` the text after the first line break, as the command wrote it: no JSON text in one
 * line has a line break in it, so one that has is framed.
 */
function parse(text) {
  const at = text.indexOf('\n')
  if (at < 0) return JSON.parse(text)
  const answer = JSON.parse(text.slice(0, at))
  answer.stdout = text.slice(at + 1)
  return answer
}

/** An answer's text, read: a judged answer's stderr is written on this process's stderr. */
function answered(text) {
  const answer = parse(text)
  if (typeof answer.stderr === 'string' && answer.stderr !== '') process.stderr.write(answer.stderr)
  return answer
}

/**
 * What of `env` (by default this process's environment) a request carries: the variables the
 * library's engines read, each that is set; all of it for a library that names none. A variable
 * `known` has (a `Map` or `Set` of names) is not read: the caller gives its value itself (finding
 * 5991: core's seam gives the five it reads once, as stock does, and each read of `process.env`
 * costs about a microsecond, on every request).
 */
function environment(env = process.env, known = undefined) {
  const carried = {}
  for (const name of reads ?? Object.keys(env)) {
    if (known !== undefined && known.has(name)) continue
    const value = env[name]
    if (typeof value === 'string') carried[name] = value
  }
  return carried
}

module.exports = {
  /** Whether a library loaded, and if not, why. */
  available: loaded !== undefined,
  why,
  /** `judge(request: string): string` on a fresh engine. */
  judge: loaded ? loaded.judge : () => declined,
  /** `judgeAsync(request: string): Promise<string>`: judged off the event loop (finding 4162). */
  judgeAsync: loaded ? loaded.judgeAsync : async () => declined,
  version: loaded
    ? loaded.version
    : () =>
        JSON.stringify({ binding: null, reads: [], dialects: [], unwinds: false, planted: false }),
  parse,
  answered,
  environment,
  /**
   * `predicatesSource(program, door, matcher): string`: a caller's combination compiled by the
   * kernel for a door, as JavaScript (ADR-025 amendment 3); absent where no library loaded.
   */
  predicatesSource: loaded ? loaded.predicatesSource : undefined,
  /**
   * `count(kind, what)` and `countDeclined(dialect, reason, detail)`: the denominator a proof reads,
   * written to `node_modules/.eess-native/<pid>-<thread>.json` (finding 5956 step 14); core calls
   * them only when `EESS_NATIVE_COUNTS=1`. Absent where no library loaded.
   */
  count: loaded ? loaded.count : undefined,
  countDeclined: loaded ? loaded.countDeclined : undefined,
  /** A handle that keeps loaded projects and corpora between requests. */
  Engine: loaded
    ? loaded.Engine
    : class Engine {
        /** `options.threads`: how many threads the library's handle would judge on. */
        constructor(options) {
          this.threads = options?.threads ?? 0
        }
        judge() {
          return declined
        }
        async judgeAsync() {
          return declined
        }
        clear() {}
      },
}
