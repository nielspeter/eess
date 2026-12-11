// What eess-ts's `doctor` says of a rule file that could not be loaded, by how it imports a test
// runner (finding 6004): stock's `importsTestRunner(file)` (`cli/commands/doctor.ts`) asks
// TypeScript's import string literals of the file's text (`getImportStringLiterals()`, the
// declaration's `isTypeOnly()`), and its answer decides doctor's test-runner sentence. Each scenario
// writes rule files that fail to load into a scratch folder and runs `runDoctor` over them: every
// runner of `TEST_RUNNERS` and a subpath of one, a name that only starts like one, each import and
// export form (static, side-effect, namespace, default, type-only, a `type` specifier, `export *`,
// `import … = require`, `require`, dynamic `import()` with a literal, a template or an expression,
// an import type, an ambient module's import, a name in a comment or a string, an escaped name),
// a file that does not parse, one that is not there and one that is a folder. Each scenario is made
// of a built eess-ts package (`record/ts-host-scenarios.mjs`' `packageAt`): stock eess's answer is
// recorded into `cases/host/eess-ts-doctor.json` (schema `eess-host-cases/1`) and the native
// package's is compared with it by `replay/ts-host-cases.mjs`. The scratch folder is written `<TMP>`.
//
//   node proto/conformance/record/ts-host-doctor.mjs      record (EESS_ROOT, default eess-main/, clean)
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { packageAt } from './ts-host-scenarios.mjs'

export { packageAt }

const FAIL = "throw new Error('the rule file failed')\n"

/** Each rule file by its name: its text (every one fails to load), and its extension. */
const FILES = {
  // Every runner of `TEST_RUNNERS`, imported by name.
  ...Object.fromEntries(
    ['vitest', 'jest', '@jest/globals', 'node:test', 'mocha', 'bun:test', 'ava', 'uvu', 'tap'].map((r) => [
      `named-${r.replace(/[@:/]/g, '_')}`,
      { text: `import { x } from '${r}'\n${FAIL}` },
    ]),
  ),
  'subpath-vitest-config': { text: `import { defineConfig } from 'vitest/config'\n${FAIL}` },
  'subpath-jest-globals-deeper': { text: `import x from '@jest/globals/sub'\n${FAIL}` },
  'subpath-node-test-reporters': { text: `import { spec } from 'node:test/reporters'\n${FAIL}` },
  'prefix-vitest-like': { text: `import x from 'vitest-like'\n${FAIL}` },
  'prefix-jestx': { text: `import x from 'jestx'\n${FAIL}` },
  'prefix-node-testing': { text: `import x from 'node:testing'\n${FAIL}` },
  'prefix-at-vitest': { text: `import x from '@vitest/expect'\n${FAIL}` },
  'double-quoted': { text: `import { it } from "vitest"\n${FAIL}` },
  'side-effect': { text: `import 'vitest'\n${FAIL}` },
  namespace: { text: `import * as v from 'vitest'\n${FAIL}` },
  default: { text: `import v from 'mocha'\n${FAIL}` },
  'with-attributes': { text: `import v from 'vitest' with { type: 'json' }\n${FAIL}` },
  'type-only-named': { text: `import type { TestAPI } from 'vitest'\n${FAIL}` },
  'type-only-default': { text: `import type V from 'vitest'\n${FAIL}` },
  'type-only-namespace': { text: `import type * as V from 'vitest'\n${FAIL}` },
  'type-specifier-only': { text: `import { type TestAPI } from 'vitest'\n${FAIL}` },
  'type-only-and-a-value-import': { text: `import type { TestAPI } from 'vitest'\nimport 'jest'\n${FAIL}` },
  'type-only-and-an-unrelated-import': { text: `import type { TestAPI } from 'vitest'\nimport path from 'node:path'\n${FAIL}` },
  'export-star': { text: `export * from 'vitest'\n${FAIL}` },
  'export-star-as': { text: `export * as v from 'vitest'\n${FAIL}` },
  'export-named': { text: `export { it } from 'vitest'\n${FAIL}` },
  'export-type-named': { text: `export type { TestAPI } from 'vitest'\n${FAIL}` },
  'export-type-star': { text: `export type * from 'vitest'\n${FAIL}` },
  'export-type-specifier-only': { text: `export { type TestAPI } from 'vitest'\n${FAIL}` },
  'import-equals-require': { text: `import v = require('vitest')\n${FAIL}` },
  'import-type-equals-require': { text: `import type v = require('vitest')\n${FAIL}` },
  'export-import-equals-require': { text: `export import v = require('vitest')\n${FAIL}` },
  'require-call': { text: `const v = require('vitest')\n${FAIL}` },
  'require-call-mjs': { text: `const v = require('vitest')\n${FAIL}`, ext: 'mjs' },
  'require-call-cjs': { text: `const v = require('vitest')\n${FAIL}`, ext: 'cjs' },
  'created-require': { text: `import { createRequire } from 'node:module'\nconst v = createRequire(import.meta.url)('vitest')\n${FAIL}` },
  'dynamic-import': { text: `await import('vitest')\n${FAIL}` },
  'dynamic-import-mjs': { text: `await import('vitest')\n${FAIL}`, ext: 'mjs' },
  'dynamic-import-template': { text: `await import(\`vitest\`)\n${FAIL}` },
  'dynamic-import-substitution': { text: `const n = 'vitest'\nawait import(\`\${n}\`)\n${FAIL}` },
  'dynamic-import-expression': { text: `await import('vit' + 'est')\n${FAIL}` },
  'dynamic-import-options': { text: `await import('vitest', { with: { type: 'json' } })\n${FAIL}` },
  'dynamic-import-in-a-function': { text: `export function later() {\n  return import('jest')\n}\n${FAIL}` },
  'dynamic-import-spaced': { text: `await import /* now */ (\n  'vitest'\n)\n${FAIL}` },
  'dynamic-import-in-a-namespace': { text: `namespace N {\n  export const v = import('vitest')\n}\n${FAIL}` },
  'import-type-typeof': { text: `type V = typeof import('vitest')\n${FAIL}` },
  'import-type-member': { text: `let api: import('vitest').TestAPI | undefined\n${FAIL}` },
  'import-type-in-an-export': { text: `export type V = import('vitest').TestAPI\n${FAIL}` },
  'ambient-module-import-script': { text: `declare module 'shim' {\n  import 'vitest'\n}\n${FAIL}` },
  'ambient-module-type-import-script': { text: `declare module 'shim' {\n  import type { TestAPI } from 'vitest'\n}\n${FAIL}` },
  'ambient-module-export-script': { text: `declare module 'shim' {\n  export * from 'vitest'\n}\n${FAIL}` },
  'ambient-module-import-module': { text: `declare module 'shim' {\n  import 'vitest'\n}\nexport {}\n${FAIL}` },
  'ambient-module-import-meta': { text: `declare module 'shim' {\n  import 'vitest'\n}\nconsole.log(import.meta.url)\n${FAIL}` },
  'ambient-module-not-declared': { text: `module 'shim' {\n  import 'vitest'\n}\n${FAIL}` },
  'global-augmentation-import-script': { text: `declare global {\n  import 'vitest'\n}\n${FAIL}` },
  'namespace-import-equals': { text: `namespace N {\n  import v = require('vitest')\n}\n${FAIL}` },
  'in-a-comment': { text: `// import { it } from 'vitest'\n/* await import('jest') */\n${FAIL}` },
  'in-a-string': { text: `const s = "import { it } from 'vitest'"\nconst t = \`await import('jest')\`\n${FAIL}` },
  'in-a-message': { text: "throw new TypeError('vitest runner not available')\n" },
  'escaped-name': { text: `import x from '\\u0076itest'\n${FAIL}` },
  'escaped-dynamic': { text: `await import('\\x6aest')\n${FAIL}` },
  'byte-order-mark': { text: `\uFEFFimport 'vitest'\n${FAIL}` },
  'not-utf8': { text: Buffer.concat([Buffer.from("const s = '"), Buffer.from([0xff, 0xfe]), Buffer.from(`'\nimport 'vitest'\n${FAIL}`)]) },
  'syntax-error-after': { text: `import { it } from 'vitest'\nconst = ;\n${FAIL}` },
  'syntax-error-unclosed': { text: `import { it } from 'vitest'\nexport default [\n` },
  'syntax-error-no-runner': { text: `import path from 'node:path'\nconst = ;\n` },
  'jsx-in-ts': { text: `import 'vitest'\nconst e = <div />\n${FAIL}`, ext: 'tsx' },
  'no-import': { text: FAIL },
  'empty-file-error': { text: "import x from './missing.js'\n" },
}

/**
 * A rule file whose syntax error comes before its runner's import: TypeScript's recovery parses
 * the import, which the native engine does not mirror (it declines, finding 6049); a scenario of
 * its own, so the difference is held apart from the forms it answers.
 */
const RECOVERED = {
  'syntax-error-before': { text: `const = ;\nimport { it } from 'vitest'\n${FAIL}` },
}

/**
 * `fn()`'s value, its writes, what it threw and the exit code it set, as data: `base` written
 * `<TMP>`, the package's folder `dir` (which Node's error for a file not there names) written
 * `<EESS>/packages/ts`, where it lies in the clone the case was recorded of.
 */
async function ran(base, dir, fn) {
  const tmp = (s) => (typeof s === 'string' ? s.split(base).join('<TMP>').split(dir).join('<EESS>/packages/ts') : s)
  const out = []
  const err = []
  const [ow, ew] = [process.stdout.write, process.stderr.write]
  process.stdout.write = (c) => (out.push(String(c)), true)
  process.stderr.write = (c) => (err.push(String(c)), true)
  process.exitCode = undefined
  let value
  let threw
  try {
    value = await fn()
  } catch (e) {
    threw = { name: e?.name, message: tmp(e?.message), code: e?.code }
  } finally {
    process.stdout.write = ow
    process.stderr.write = ew
  }
  const exitCode = process.exitCode
  process.exitCode = undefined
  return { value: value ?? null, threw: threw ?? null, exitCode: exitCode ?? null, stdout: tmp(out.join('')), stderr: tmp(err.join('')) }
}

/** Every rule file of `files` written into a scratch folder: its base, and each file's path. */
async function written(files) {
  const fs = await import('node:fs')
  const { tmpdir } = await import('node:os')
  const base = fs.realpathSync(fs.mkdtempSync(path.join(tmpdir(), 'eess-host-doctor-')))
  const paths = {}
  for (const [name, { text, ext = 'ts' }] of Object.entries(files)) {
    const file = path.join(base, 'rules', `${name}.${ext}`)
    fs.mkdirSync(path.dirname(file), { recursive: true })
    fs.writeFileSync(file, text)
    paths[name] = file
  }
  return { fs, base, paths }
}

/**
 * `doctor` in the terminal format over each rule file of `files` alone (its stderr, with or without
 * the test-runner sentence), named by its path relative to the scratch folder as an adopter passes
 * it; with `together`, also over every one of them in one run, in the JSON format and by absolute
 * paths. `texts`: each rule file's text, for the engine's own tests of what it reads (a text that is
 * not UTF-8 as its bytes).
 */
async function doctored({ load, dir }, files, together) {
  const { runDoctor } = await load('cli/commands/doctor.js')
  const { fs, base, paths } = await written(files)
  if (together) {
    paths['not-there'] = path.join(base, 'rules', 'not-there.ts')
    fs.mkdirSync(path.join(base, 'rules', 'a-folder.ts'))
    paths['a-folder'] = path.join(base, 'rules', 'a-folder.ts')
  }
  const cwd = process.cwd()
  const out = {}
  process.chdir(base)
  try {
    const rel = (name) => path.relative(base, paths[name])
    for (const name of Object.keys(paths)) out[name] = await ran(base, dir, () => runDoctor({ ruleFiles: [rel(name)], format: 'terminal' }))
    if (together) {
      out['every-one-json'] = await ran(base, dir, () => runDoctor({ ruleFiles: Object.keys(paths).map(rel), format: 'json' }))
      out['every-one-absolute'] = await ran(base, dir, () => runDoctor({ ruleFiles: Object.values(paths), format: 'terminal' }))
    }
    out.texts = Object.fromEntries(Object.entries(files).map(([name, { text, ext = 'ts' }]) => [name, Buffer.isBuffer(text) ? { ext, bytes: [...text] } : { ext, text }]))
  } finally {
    process.chdir(cwd)
    fs.rmSync(base, { recursive: true, force: true })
  }
  return out
}

export const scenarios = {
  /** Every form of {@link FILES}, a rule file that is not there and one that is a folder. */
  'doctor-a-rule-file-that-imports-a-test-runner': (pkg) => doctored(pkg, FILES, true),
  /** {@link RECOVERED}'s rule file. */
  'doctor-a-rule-file-whose-syntax-error-comes-before-its-runner-import': (pkg) => doctored(pkg, RECOVERED, false),
}

/** Every scenario's answer, in the order of `scenarios`, with the clone's folder written `<EESS>`. */
export async function answersOf(pkg) {
  const out = {}
  const cwd = process.cwd()
  process.chdir(path.join(pkg.eess, 'packages', 'ts'))
  try {
    for (const [name, scenario] of Object.entries(scenarios)) {
      out[name] = JSON.parse(JSON.stringify(await scenario(pkg)).replaceAll(pkg.eess, '<EESS>'))
    }
  } finally {
    process.chdir(cwd)
  }
  return out
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { EESS_ROOT, eessPin } = await import('../eess-root.mjs')
  const pin = eessPin()
  const answers = await answersOf(await packageAt(path.join(EESS_ROOT, 'packages', 'ts'), EESS_ROOT))
  const out = path.resolve(import.meta.dirname, '../cases/host')
  mkdirSync(out, { recursive: true })
  const cases = Object.keys(scenarios).map((name) => ({ key: name, answer: answers[name] }))
  writeFileSync(
    path.join(out, 'eess-ts-doctor.json'),
    `${JSON.stringify({ schema: 'eess-host-cases/1', package: 'eess-ts', commit: pin.commit, scenarios: 'record/ts-host-doctor.mjs', cases }, null, 2)}\n`,
  )
  console.log(`recorded ${cases.length} host cases of eess-ts's doctor at ${pin.commit}`)
}
