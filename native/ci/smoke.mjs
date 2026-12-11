// ADR-025 clause 11's load-and-judge check for the Node artifact (findings 4150, 4161): the library loads
// on this platform through eess's loader, reads the plan format eess writes, unwinds on a panic, and
// answers each smoke request exactly.
//   node smoke.mjs <expected.json>   (expected.json: the answers recorded on linux-x64; exit 1 on any difference)
//   NODE_LOADER: the loader to require (default: the binding package's src/load.cjs, which loads the index.js and
//   the .node beside it, or EESS_BINDING_PATH)
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
const b = createRequire(import.meta.url)(process.env.NODE_LOADER ?? '../../packages/binding/src/load.cjs')
if (!b.available) { console.error(`no library loaded: ${b.why}`); process.exit(1) }
const version = JSON.parse(b.version())
if (version.planted) { console.error('a library with the planted panics is never published'); process.exit(1) }
if (version.unwinds !== true) { console.error('a library that aborts on a panic would end its host'); process.exit(1) }
// What a request carries of an environment: the variables the engines read, but those the caller gives
// itself (`known`, finding 5991), read from no other.
const carried = JSON.stringify(b.environment({ LANG: 'da_DK.UTF-8', CI: 'true', PATH: '/bin' }, new Set(['LANG'])))
if (carried !== '{"CI":"true"}') { console.error(`environment() carried ${carried}`); process.exit(1) }
// Timings blanked, also inside a judged answer's stdout, where the quotes are escaped.
const blank = (s) => s.replace(/(\\?"ms\\?":)[0-9.eE+-]+/g, '$10')
const { cases } = JSON.parse(readFileSync(new URL('./smoke-requests.json', import.meta.url), 'utf8'))
const got = cases.map((c) => { const e = new b.Engine(); let a; for (const r of c.requests) a = e.judge(JSON.stringify(r)); return blank(a) })
if (process.argv[2] === '--record') { console.log(JSON.stringify(got, null, 1)); process.exit(0) }
const expected = JSON.parse(readFileSync(process.argv[2], 'utf8'))
let failed = 0
cases.forEach((c, i) => { const ok = got[i] === expected[i]; if (!ok) failed++; console.log(`${ok ? 'same' : 'DIFFERENT'}  ${c.name}${ok ? '' : `\n  got      ${got[i]}\n  expected ${expected[i]}`}`) })
console.log(JSON.stringify({ version, platform: `${process.platform}-${process.arch}`, node: process.version, failed }))
process.exit(failed === 0 ? 0 : 1)
