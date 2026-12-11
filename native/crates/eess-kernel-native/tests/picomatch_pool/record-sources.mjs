// Records the regex source picomatch (eess-main's) writes for each glob of `sources.json`, with and
// without `dot` as the case says, and whether V8's `RegExp` compiles it, or what picomatch throws;
// `glob_picomatch.rs` (`the_port_writes_picomatchs_source_for_the_recorded_globs`) holds the kernel's
// port (`eess_kernel::picomatch`) to them character for character. The globs are the ones
// `sources.mjs`'s differential (46,628 cases) and 212 globs written for the branches it never reached
// (POSIX classes, nested and repeated extglobs, ranges, lookbehinds, a NUL, `./` twice) reach the
// lines of `src/picomatch.rs` by: each kept only where it reached a line the ones before it did not
// (findings 5954, 5978). A case `{ "repeat": [text, times] }` stands for its text repeated (a glob
// longer than picomatch reads).
// Then, appended (finding 6160), for each mutant of `src/picomatch.rs` the mutation run left unseen,
// the shortest glob a differential found the mutated port writing otherwise (or panicking on).
//   node record-sources.mjs [<eess root>] [<globs.json>]   (default: eess-main/, the globs of sources.json)
import { createRequire } from 'node:module'
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const eess = resolve(process.argv[2] ?? join(here, '../../../../../native/eess-stock'))
const require = createRequire(join(eess, 'package.json'))
const picomatch = require('picomatch/lib/picomatch')
const version = require('picomatch/package.json').version
const out = join(here, 'sources.json')
const list = JSON.parse(readFileSync(process.argv[3] ?? out, 'utf8'))
const globs = (Array.isArray(list) ? list : list.cases).map(({ glob, repeat, dot }) => ({ glob, repeat, dot }))

// The source picomatch compiles is captured where `lib/picomatch.js` compiles it.
let captured
const toRegex = picomatch.toRegex
picomatch.toRegex = (source, options) => {
  captured = source
  return toRegex(source, options)
}

const cases = globs.map(({ glob, repeat, dot }) => {
  const text = repeat ? repeat[0].repeat(repeat[1]) : glob
  const key = repeat ? { repeat } : { glob }
  captured = undefined
  try {
    picomatch.makeRe(text, { dot })
  } catch (e) {
    return { ...key, dot, threw: String(e) }
  }
  let compiles = true
  try {
    new RegExp(captured)
  } catch {
    compiles = false
  }
  return { ...key, dot, source: captured, compiles }
})
writeFileSync(
  out,
  JSON.stringify(
    {
      schema: 'eess-picomatch-sources/1',
      recordedBy: 'crates/eess-kernel-native/tests/picomatch_pool/record-sources.mjs',
      picomatch: version,
      cases,
    },
    null,
    1,
  ) + '\n',
)
console.log(`${cases.length} cases from picomatch ${version} -> ${out}`)
