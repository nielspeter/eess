#!/usr/bin/env node
/**
 * The extractor of ADR-027 clause 3, phase 1 (plan 0686, task 75): each dialect's rule-writing API,
 * read from its TypeScript builders by TypeScript's checker, written as `native/api/<dialect>.json`
 * (format `eess-api/1`, `native/api/README.md`).
 *
 *   node scripts/api/extract.mjs [--check]
 *
 * What it reads, per package (`core` as the kernel, `ts`, `md`, `gherkin`, `mermaid`, `crossvalidate`):
 * - **step classes**: each class the package declares with `nativeSteps(Class)` (the recorder wraps
 *   its own methods as steps of a plan, `native-seam.ts`), and each of its own public methods;
 * - **entries** and **recorded functions**: each function a package entry point exports (its
 *   `exports`, less `./internal` and `./cli`) whose call the recorder writes as a step of a plan: an
 *   **entry** where what it returns is a step class's instance (whose constructor records it), a
 *   **recorded function** where its body records what it makes (`nativeCalled`, `recordMade`,
 *   `nativeRecipes.set`, or it is made by `recordedEntry`/`nativeRecorded`/`recorded`);
 * - **option shapes**: each object type a parameter of these takes whose name ends in `Options`.
 * Each with its name, its parameters (name, TypeScript type as the checker prints it, optional,
 * rest), what it returns, and its doc comment. The types stay TypeScript's text: the type vocabulary
 * is tasks 77 and 78's. `--check` writes nothing and exits 1 where a file would change (task 76).
 */
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const PACKAGES = [
  ['core', 'kernel'],
  ['ts', 'eess-ts'],
  ['md', 'eess-md'],
  ['gherkin', 'eess-gherkin'],
  ['mermaid', 'eess-mermaid'],
  ['crossvalidate', 'eess-crossvalidate'],
]
const STEP_DECLARERS = new Set(['nativeSteps', 'steps'])
const RECORDERS = new Set(['recordedEntry', 'nativeRecorded', 'recorded'])
/** What a recorded function's body calls to record what it makes (`native-seam.ts`, and each dialect's `native.ts`). */
const MARKS = new Set([
  'nativeCalled',
  'called',
  'recordMade',
  'recordBuilder',
  'recordHead',
  'nativeRecordHead',
  'nativeReceipt',
])
/** The step classes of every package read so far: the kernel's first, which the dialects' builders extend. */
const STEP_CLASSES = new Set()

function programOf(pkg) {
  const file = join(ROOT, 'packages', pkg, 'tsconfig.json')
  const read = ts.readConfigFile(file, ts.sys.readFile)
  const parsed = ts.parseJsonConfigFileContent(read.config, ts.sys, dirname(file))
  const rootNames = parsed.fileNames.filter((f) => f.includes(`/packages/${pkg}/src/`))
  return ts.createProgram({ rootNames, options: parsed.options })
}

function entryFiles(pkg) {
  const manifest = JSON.parse(readFileSync(join(ROOT, 'packages', pkg, 'package.json'), 'utf8'))
  return Object.entries(manifest.exports ?? {})
    .filter(([key]) => key !== './internal' && key !== './cli')
    .map(([key, v]) => {
      const target = typeof v === 'string' ? v : (v.import ?? v.default)
      return [
        key,
        join(ROOT, 'packages', pkg, target.replace(/^\.\/dist\//, 'src/').replace(/\.js$/, '.ts')),
      ]
    })
    .filter(([, f]) => existsSync(f))
}

const doc = (checker, symbol) =>
  ts.displayPartsToString(symbol?.getDocumentationComment(checker) ?? []).trim()
const text = (checker, type, at) =>
  checker
    .typeToString(
      type,
      at,
      ts.TypeFormatFlags.NoTruncation | ts.TypeFormatFlags.UseFullyQualifiedType,
    )
    .replace(/import\("[^"]*"\)\./g, '')

function paramsOf(checker, signature, at) {
  return signature.getParameters().map((p) => {
    const decl = p.valueDeclaration
    const param = decl && ts.isParameter(decl) ? decl : undefined
    return {
      name: p.getName(),
      type: { ts: text(checker, checker.getTypeOfSymbolAtLocation(p, at), at) },
      ...(param && (param.questionToken || param.initializer) ? { optional: true } : {}),
      ...(param?.dotDotDotToken ? { rest: true } : {}),
    }
  })
}

function signaturesOf(checker, symbol, at) {
  const type = checker.getTypeOfSymbolAtLocation(symbol, at)
  return type.getCallSignatures().map((s) => ({
    params: paramsOf(checker, s, at),
    returns: { ts: text(checker, s.getReturnType(), at) },
    ...(ts.displayPartsToString(s.getDocumentationComment(checker)).trim()
      ? { doc: ts.displayPartsToString(s.getDocumentationComment(checker)).trim() }
      : {}),
  }))
}

/** One callable, as the description writes it: its one signature, or its overloads. */
function callable(name, d, sigs) {
  const shared = { name, ...(d ? { doc: d } : {}) }
  if (sigs.length === 1) {
    const [{ doc: own, ...rest }] = sigs
    return { ...shared, ...rest, ...(own && !d ? { doc: own } : {}) }
  }
  return { ...shared, overloads: sigs }
}

function isPrivateLike(member) {
  const mods = ts.getCombinedModifierFlags(member)
  return (
    (mods & (ts.ModifierFlags.Private | ts.ModifierFlags.Protected | ts.ModifierFlags.Static)) !==
      0 ||
    (member.name && ts.isPrivateIdentifier(member.name))
  )
}

function extract(pkg, dialect) {
  const program = programOf(pkg)
  const checker = program.getTypeChecker()
  const src = join(ROOT, 'packages', pkg, 'src')
  const files = program.getSourceFiles().filter((f) => f.fileName.startsWith(src))
  // Step classes: `nativeSteps(Class)` where the package declares them.
  const classes = new Map()
  for (const file of files) {
    const visit = (node) => {
      if (
        ts.isCallExpression(node) &&
        ts.isIdentifier(node.expression) &&
        STEP_DECLARERS.has(node.expression.text) &&
        node.arguments.length === 1 &&
        ts.isIdentifier(node.arguments[0]) &&
        !(
          ts.isFunctionDeclaration(node.parent?.parent) && node.parent.parent.name?.text === 'steps'
        )
      ) {
        let s = checker.getSymbolAtLocation(node.arguments[0])
        if (s && s.flags & ts.SymbolFlags.Alias) s = checker.getAliasedSymbol(s)
        const decl = s?.valueDeclaration
        if (decl && ts.isClassDeclaration(decl)) classes.set(s.getName(), { symbol: s, decl })
      }
      ts.forEachChild(node, visit)
    }
    visit(file)
  }
  for (const name of classes.keys()) STEP_CLASSES.add(name)
  /** Whether a value of `type` is a step class's instance: its class, or a base of it, is one (the kernel's among them). */
  const isStepInstance = (type) => {
    const queue = [type]
    const seen = new Set()
    while (queue.length) {
      const t = queue.pop()
      if (!t || seen.has(t)) continue
      seen.add(t)
      if (t.isUnionOrIntersection()) {
        queue.push(...t.types)
        continue
      }
      const name = (t.target ?? t).getSymbol()?.getName()
      if (name && STEP_CLASSES.has(name)) return true
      const target = t.target ?? t
      if (
        target.flags & ts.TypeFlags.Object &&
        target.objectFlags & ts.ObjectFlags.ClassOrInterface
      ) {
        queue.push(...checker.getBaseTypes(target))
      }
    }
    return false
  }
  const described = [...classes.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([name, { symbol, decl }]) => {
      const methods = []
      let hidden = 0
      for (const member of decl.members) {
        if (!ts.isMethodDeclaration(member) || !member.name || member.body === undefined) continue
        if (isPrivateLike(member)) {
          hidden++
          continue
        }
        const ms = checker.getSymbolAtLocation(member.name)
        if (!ms || methods.some((m) => m.name === ms.getName())) continue
        methods.push(callable(ms.getName(), doc(checker, ms), signaturesOf(checker, ms, member)))
      }
      const base =
        decl.heritageClauses?.flatMap((h) => h.types.map((t) => t.expression.getText())) ?? []
      return {
        name,
        file: relative(ROOT, decl.getSourceFile().fileName),
        ...(base.length ? { extends: base } : {}),
        ...(doc(checker, symbol) ? { doc: doc(checker, symbol) } : {}),
        methods,
        ...(hidden ? { privateMethods: hidden } : {}),
      }
    })
  // Exported functions whose call the recorder writes.
  const entries = []
  const recorded = []
  const options = new Map()
  const seen = new Set()
  for (const [key, file] of entryFiles(pkg)) {
    const sf = program.getSourceFile(file)
    const ms = sf && checker.getSymbolAtLocation(sf)
    if (!ms) continue
    for (const exp of checker.getExportsOfModule(ms)) {
      const s = exp.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(exp) : exp
      const decl = s.valueDeclaration
      if (!decl) continue
      const body = ts.isFunctionDeclaration(decl)
        ? decl.body
        : ts.isVariableDeclaration(decl)
          ? decl.initializer
          : undefined
      if (!body) continue
      const marks = (node) => {
        let found = false
        const walk = (n) => {
          if (found) return
          if (ts.isCallExpression(n) && ts.isIdentifier(n.expression)) {
            const callee = n.expression.text
            if (MARKS.has(callee) || (RECORDERS.has(callee) && n === node)) found = callee
          }
          if (
            ts.isCallExpression(n) &&
            ts.isPropertyAccessExpression(n.expression) &&
            n.expression.name.text === 'set' &&
            ts.isIdentifier(n.expression.expression) &&
            n.expression.expression.text === 'nativeRecipes'
          )
            found = 'nativeRecipes.set'
          if (!ts.isFunctionLike(n) || n === body || n === decl) ts.forEachChild(n, walk)
        }
        walk(node)
        return found
      }
      const isRecorded =
        (ts.isFunctionDeclaration(decl) && marks(decl.body)) ||
        (ts.isVariableDeclaration(decl) &&
          decl.initializer &&
          ts.isCallExpression(decl.initializer) &&
          ts.isIdentifier(decl.initializer.expression) &&
          RECORDERS.has(decl.initializer.expression.text) &&
          decl.initializer.expression.text)
      const sigsOf = checker.getTypeOfSymbolAtLocation(s, decl).getCallSignatures()
      const returnsStep = sigsOf.some((sig) => isStepInstance(sig.getReturnType()))
      // An entry records itself as its builder is made (`recordBuilder(this, …)` in the constructor).
      if (!isRecorded && !returnsStep) continue
      const id = `${exp.getName()} ${relative(ROOT, decl.getSourceFile().fileName)}`
      if (seen.has(id)) continue
      seen.add(id)
      const sigs = signaturesOf(checker, s, decl)
      if (sigs.length === 0) continue
      const item = {
        ...callable(exp.getName(), doc(checker, s), sigs),
        from: key,
        recordedBy: isRecorded || 'its builder',
      }
      ;(returnsStep ? entries : recorded).push(item)
      for (const sig of checker.getTypeOfSymbolAtLocation(s, decl).getCallSignatures()) {
        for (const p of sig.getParameters()) {
          const pt = checker.getTypeOfSymbolAtLocation(p, decl)
          for (const t of pt.isUnion() ? pt.types : [pt]) {
            const named = t.aliasSymbol ?? t.getSymbol()
            const n = named?.getName()
            if (!n || !/Options$/.test(n) || options.has(n)) continue
            options.set(n, {
              name: n,
              ...(doc(checker, named) ? { doc: doc(checker, named) } : {}),
              fields: checker.getPropertiesOfType(t).map((f) => {
                const fd = f.valueDeclaration
                return {
                  name: f.getName(),
                  type: { ts: text(checker, checker.getTypeOfSymbolAtLocation(f, decl), decl) },
                  ...(f.flags & ts.SymbolFlags.Optional ? { optional: true } : {}),
                  ...(doc(checker, f) ? { doc: doc(checker, f) } : {}),
                  ...(fd ? {} : {}),
                }
              }),
            })
          }
        }
      }
    }
  }
  const byName = (a, b) => a.name.localeCompare(b.name) || a.from.localeCompare(b.from)
  return {
    format: 'eess-api/1',
    dialect,
    package: JSON.parse(readFileSync(join(ROOT, 'packages', pkg, 'package.json'), 'utf8')).name,
    source:
      "extracted from the TypeScript builders by TypeScript's checker (scripts/api/extract.mjs; ADR-027 clause 3, phase 1)",
    classes: described,
    entries: entries.sort(byName),
    recorded: recorded.sort(byName),
    options: [...options.values()].sort((a, b) => a.name.localeCompare(b.name)),
  }
}

const check = process.argv.includes('--check')
const started = Date.now()
let changed = 0
const totals = { classes: 0, methods: 0, entries: 0, recorded: 0, options: 0 }
for (const [pkg, dialect] of PACKAGES) {
  const t = Date.now()
  const api = extract(pkg, dialect)
  const out = join(ROOT, 'native/api', `${dialect}.json`)
  const json = JSON.stringify(api, null, 1) + '\n'
  const before = existsSync(out) ? readFileSync(out, 'utf8') : ''
  if (before !== json) {
    changed++
    if (!check) writeFileSync(out, json)
  }
  const methods = api.classes.reduce((n, c) => n + c.methods.length, 0)
  totals.classes += api.classes.length
  totals.methods += methods
  totals.entries += api.entries.length
  totals.recorded += api.recorded.length
  totals.options += api.options.length
  console.log(
    `extract: ${dialect}: ${api.classes.length} classes, ${methods} methods, ${api.entries.length} entries, ${api.recorded.length} recorded functions, ${api.options.length} option shapes (${((Date.now() - t) / 1000).toFixed(1)} s)${before !== json ? (check ? ' DIFFERS' : ' written') : ''}`,
  )
}
console.log(
  `extract: ${totals.classes} classes, ${totals.methods} methods, ${totals.entries} entries, ${totals.recorded} recorded functions, ${totals.options} option shapes in ${((Date.now() - started) / 1000).toFixed(1)} s`,
)
if (check && changed) {
  console.error(
    `extract: ${changed} description(s) differ from what the TypeScript builders say: run node scripts/api/extract.mjs`,
  )
  process.exit(1)
}
