#!/usr/bin/env node
// The platform packages a release publishes (`npm/<platform>`, made by `napi create-npm-dirs` and
// filled by `napi artifacts` in publish.yml), made whole, and the binding naming them:
//
// - each platform package ships the compiled library, so it carries what the binding carries for
//   it: eess's licence (`LICENSE`) and the third-party notices of every crate compiled into the
//   library (`THIRD-PARTY-NOTICES.md`, written by scripts/notices.mjs from native/Cargo.lock and
//   checked against it in CI), copied in and added to its `files`;
// - the binding's `optionalDependencies` name each platform package at the binding's version. The
//   committed package.json names none, so `npm ci` never asks npm for an unpublished package.
//
//   node packages/binding/scripts/platform-packages.mjs
//
// Refuses (exit 1) when there is no npm/ folder, a platform package is not at the binding's
// version, or a file it copies is missing.
import { copyFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const pkgDir = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const npmDir = join(pkgDir, 'npm')
const SHIPPED = ['LICENSE', 'THIRD-PARTY-NOTICES.md']

function die(message) {
  console.error(`platform-packages: ${message}`)
  process.exit(1)
}
const readJson = (file) => JSON.parse(readFileSync(file, 'utf8'))
const writeJson = (file, value) => writeFileSync(file, JSON.stringify(value, null, 2) + '\n')

if (!existsSync(npmDir)) die('no npm/ folder: run `napi create-npm-dirs --npm-dir npm` first')
for (const name of SHIPPED) if (!existsSync(join(pkgDir, name))) die(`no ${name} in ${pkgDir}`)
const binding = readJson(join(pkgDir, 'package.json'))
const platforms = readdirSync(npmDir).sort()
if (platforms.length === 0) die('npm/ holds no platform package')

const optional = {}
for (const dir of platforms) {
  const file = join(npmDir, dir, 'package.json')
  const pkg = readJson(file)
  if (pkg.version !== binding.version)
    die(`${pkg.name} is at ${pkg.version}, the binding at ${binding.version}`)
  for (const name of SHIPPED) copyFileSync(join(pkgDir, name), join(npmDir, dir, name))
  pkg.files = [...new Set([...(pkg.files ?? []), ...SHIPPED])]
  writeJson(file, pkg)
  optional[pkg.name] = binding.version
  console.log(`platform-packages: ${pkg.name}@${pkg.version}: files ${pkg.files.join(', ')}`)
}
binding.optionalDependencies = optional
writeJson(join(pkgDir, 'package.json'), binding)
console.log(`platform-packages: the binding's optionalDependencies: ${JSON.stringify(optional)}`)
