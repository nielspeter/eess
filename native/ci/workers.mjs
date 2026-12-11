// The Node library in worker threads, as a test runner's thread pool loads it (vitest's default,
// `threads`): worker after worker loads the library, judges every smoke request on a fresh handle,
// and ends, a few at a time. With mimalloc as the library's allocator, Node ended with SIGSEGV when
// the second worker loaded the library, every run (finding 4276); a crash ends this check with it.
//   node workers.mjs <expected.json>   (as smoke.mjs; exit 1 on any difference, 139 on that crash)
//   NODE_LOADER: the loader to require (default: the binding package's src/load.cjs)
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads'
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'

const LOADER = process.env.NODE_LOADER ?? new URL('../../packages/binding/src/load.cjs', import.meta.url).pathname
// Timings blanked, also inside a judged answer's stdout, where the quotes are escaped.
const blank = (s) => s.replace(/(\\?"ms\\?":)[0-9.eE+-]+/g, '$10')

if (!isMainThread) {
  const b = createRequire(import.meta.url)(LOADER)
  if (!b.available) throw new Error(`no library loaded: ${b.why}`)
  parentPort.postMessage(workerData.cases.map((c) => {
    const e = new b.Engine()
    let a
    for (const r of c.requests) a = e.judge(JSON.stringify(r))
    return blank(a)
  }))
} else {
  const { cases } = JSON.parse(readFileSync(new URL('./smoke-requests.json', import.meta.url), 'utf8'))
  const expected = JSON.parse(readFileSync(process.argv[2], 'utf8'))
  const ROUNDS = 6, AT_ONCE = 3
  let workers = 0, failed = 0
  const one = () => new Promise((resolve, reject) => {
    const w = new Worker(new URL(import.meta.url), { workerData: { cases } })
    w.on('message', (got) => {
      workers++
      got.forEach((g, i) => { if (g !== expected[i]) { failed++; console.log(`DIFFERENT in a worker  ${cases[i].name}\n  got      ${g}\n  expected ${expected[i]}`) } })
    })
    w.on('error', reject)
    w.on('exit', resolve)
  })
  // One worker at a time first (the crash needed no more than two in a row), then a few at once.
  for (let r = 0; r < ROUNDS; r++) await one()
  for (let r = 0; r < ROUNDS; r++) await Promise.all(Array.from({ length: AT_ONCE }, one))
  const expectedWorkers = ROUNDS + ROUNDS * AT_ONCE
  if (workers !== expectedWorkers) failed++
  console.log(JSON.stringify({ platform: `${process.platform}-${process.arch}`, node: process.version, workers, expectedWorkers, failed }))
  process.exit(failed === 0 ? 0 : 1)
}
