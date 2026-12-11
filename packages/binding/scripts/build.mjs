#!/usr/bin/env node
// `npm run build:native`: the library of eess's native engines (native/crates/eess-seam-node), built
// with Cargo and written into this package as `eess-binding.<platform>.node`, where `src/index.js`
// loads it. Rust is part of eess's toolchain (ADR-001): every gate and suite judges through this
// library, so `npm run build` builds it first.
//
//   node packages/binding/scripts/build.mjs [--profile <p>] [--target <rust target>]
//
// --profile: `binding-quick` by default (unwinds, no whole-program pass: a pull request's library);
//   `binding` (fat LTO) for the library a release publishes. EESS_BINDING_PROFILE sets it too.
// --target: a Rust target, for a library of another platform than this one (it is then not loaded).
// EESS_BINDING_PREBUILT=1: build nothing; the library of this platform must already be in the
//   package (a CI job that downloaded the one its `library` job built), and it is checked as a
//   built one is.
//
// The library reports the package's version (`version()`'s `binding`): it is built with
// EESS_BINDING_VERSION set to this package.json's version, so a `changeset version` that moves the
// package moves the library with it. A built library that reports another version, does not unwind,
// or does not load is refused.
import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const pkgDir = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const repo = resolve(pkgDir, '../..')
const version = JSON.parse(readFileSync(join(pkgDir, 'package.json'), 'utf8')).version

const arg = (name) => {
  const at = process.argv.indexOf(name)
  return at < 0 ? undefined : process.argv[at + 1]
}
const profile = arg('--profile') ?? process.env.EESS_BINDING_PROFILE ?? 'binding-quick'
const target = arg('--target')

function die(message) {
  console.error(`build:native: ${message}`)
  process.exit(1)
}

/** A Rust target as napi names its platform package (`x86_64-unknown-linux-gnu` is `linux-x64-gnu`). */
function platformOf(rustTarget) {
  const [arch = '', , os = '', abi] = rustTarget.split('-')
  const cpu = arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'arm64' : arch
  return os === 'darwin' ? `darwin-${cpu}` : `${os}-${cpu}${abi === undefined ? '' : `-${abi}`}`
}

/** This platform as `src/index.js` names it. */
function hostPlatform() {
  const at = `${process.platform}-${process.arch}`
  if (process.platform === 'linux') {
    const glibc = process.report?.getReport?.()?.header?.glibcVersionRuntime
    return `${at}-${glibc ? 'gnu' : 'musl'}`
  }
  return process.platform === 'win32' ? `${at}-msvc` : at
}

const platform = target === undefined ? hostPlatform() : platformOf(target)
const out = join(pkgDir, `eess-binding.${platform}.node`)
const started = Date.now()

if (process.env.EESS_BINDING_PREBUILT === '1') {
  if (!existsSync(out)) die(`EESS_BINDING_PREBUILT=1, and there is no ${out}`)
} else {
  const args = ['build', '--locked', '--manifest-path', join(repo, 'native/Cargo.toml')]
  args.push('-p', 'eess-seam-node', '--profile', profile)
  if (target !== undefined) args.push('--target', target)
  const built = spawnSync('cargo', [...args, '--message-format', 'json-render-diagnostics'], {
    // In native/, so rustup reads its rust-toolchain.toml.
    cwd: join(repo, 'native'),
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
    env: { ...process.env, EESS_BINDING_VERSION: version },
  })
  if (built.error)
    die(`cargo does not run (${built.error.message}): install Rust (native/rust-toolchain.toml)`)
  if (built.status !== 0) die(`cargo ${args.join(' ')}: exit ${built.status}`)
  const library = built.stdout
    .split('\n')
    .flatMap((line) => {
      try {
        const m = JSON.parse(line)
        return m.reason === 'compiler-artifact' && m.target?.name === 'eess_seam_node'
          ? m.filenames
          : []
      } catch {
        return []
      }
    })
    .find((f) => /\.(so|dylib|dll)$/.test(f))
  if (library === undefined) die(`cargo ${args.join(' ')} named no library it built`)
  copyFileSync(library, out)
}

if (platform === hostPlatform()) {
  const said = spawnSync(
    process.execPath,
    ['-e', 'process.stdout.write(require(process.argv[1]).version())', out],
    {
      encoding: 'utf8',
    },
  )
  let v
  try {
    v = JSON.parse(said.stdout)
  } catch {
    die(`${out} does not load: ${(said.stderr || said.stdout).trim().split('\n')[0]}`)
  }
  if (v.binding !== version) {
    die(
      `${out} reports version ${v.binding}, not this package's ${version}: build it again (EESS_BINDING_PREBUILT unset)`,
    )
  }
  if (v.unwinds !== true)
    die(`${out} aborts on a panic, which would end the host's process: build a binding profile`)
}
const how = process.env.EESS_BINDING_PREBUILT === '1' ? 'prebuilt' : `profile ${profile}`
console.log(
  `build:native: ${out} (${platform}, ${how}, ${version}) in ${((Date.now() - started) / 1000).toFixed(1)} s`,
)
