/**
 * What the recorder writes, read from the source (plan 0686, task 75; `extract.mjs` says how it is
 * used): the packages as one TypeScript program, the calls that record a step or a value of a plan,
 * and the name and `from` each records.
 *
 * The recorders are found, not listed. The seam's own are named here (`SEAM_RECORDERS`,
 * `recipes.set`, `askWithHost`'s `call`, a step written out as `{ name, from, args }`); every function
 * that passes its own parameter on as a recorder's name is one too, to a fixpoint.
 */
import { readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
export const PACKAGES = [
  ['core', 'kernel'],
  ['ts', 'eess-ts'],
  ['md', 'eess-md'],
  ['gherkin', 'eess-gherkin'],
  ['mermaid', 'eess-mermaid'],
  ['crossvalidate', 'eess-crossvalidate'],
]
export const DIALECT_OF = new Map(PACKAGES)
const SEAM = 'core:native-seam'

/** The order of a description's lists: by code unit, never by the machine's locale. */
export const byText = (a, b) => (a < b ? -1 : a > b ? 1 : 0)

/** `packages/<pkg>/src/<module>.ts` → `<pkg>:<module>`. */
export function moduleKey(fileName) {
  const m = /\/packages\/([^/]+)\/src\/(.+?)\.(?:ts|mts)$/.exec(fileName)
  return m ? `${m[1]}:${m[2]}` : undefined
}

export const manifestOf = (pkg) =>
  JSON.parse(readFileSync(join(ROOT, 'packages', pkg, 'package.json'), 'utf8'))

/** Each entry point of a package, `[its export key, its source file]`. */
export function entryPoints(pkg) {
  return Object.entries(manifestOf(pkg).exports ?? {}).map(([key, v]) => {
    const target = typeof v === 'string' ? v : (v.import ?? v.default)
    const source = target.replace(/^\.\/dist\//, 'src/').replace(/\.js$/, '.ts')
    return [key, join(ROOT, 'packages', pkg, source)]
  })
}

/**
 * The packages' sources as one program. Each package's name and entry points resolve to its `src`, so
 * no build is read. `overlay` maps a file's path to the text to read in its place (the gate's
 * non-vacuity fixtures plant a builder method so, with no file of the tree touched).
 */
export function programOf(overlay = new Map()) {
  const files = []
  const paths = {}
  let options
  for (const [pkg] of PACKAGES) {
    const file = join(ROOT, 'packages', pkg, 'tsconfig.json')
    const read = ts.readConfigFile(file, ts.sys.readFile)
    const parsed = ts.parseJsonConfigFileContent(read.config, ts.sys, dirname(file))
    options ??= parsed.options
    files.push(...parsed.fileNames.filter((f) => f.includes(`/packages/${pkg}/src/`)))
    const { name } = manifestOf(pkg)
    for (const [key, source] of entryPoints(pkg)) paths[`${name}${key.slice(1)}`] = [source]
  }
  const all = { ...options, paths, noEmit: true, rootDir: ROOT }
  const host = ts.createCompilerHost(all)
  const { readFile } = host
  host.readFile = (f) => overlay.get(f) ?? readFile(f)
  const { getSourceFile } = host
  host.getSourceFile = (f, language, ...rest) =>
    overlay.has(f)
      ? ts.createSourceFile(f, overlay.get(f), language)
      : getSourceFile(f, language, ...rest)
  return ts.createProgram({ rootNames: files, options: all, host })
}

/** The recorder's terminals, read from the seam (`const TERMINALS = new Set([...])`). */
export function terminals(program) {
  const file = program.getSourceFile(join(ROOT, 'packages/core/src/native-seam.ts'))
  const m = /const TERMINALS = new Set\(\[([^\]]*)\]\)/.exec(file?.text ?? '')
  if (!m) throw new Error("extract: native-seam.ts's TERMINALS is not where the extractor reads it")
  return new Set([...m[1].matchAll(/'([^']+)'/g)].map((x) => x[1]))
}

export const isFunctionLikeWithBody = (n) =>
  (ts.isFunctionDeclaration(n) ||
    ts.isMethodDeclaration(n) ||
    ts.isConstructorDeclaration(n) ||
    ts.isArrowFunction(n) ||
    ts.isFunctionExpression(n) ||
    ts.isGetAccessorDeclaration(n)) &&
  n.body !== undefined

/** The declaration a symbol names, through an import's alias. */
export function resolved(checker, symbol) {
  let s = symbol
  while (s && s.flags & ts.SymbolFlags.Alias) s = checker.getAliasedSymbol(s)
  return s
}

/** Every call expression under `node`. */
export function callsUnder(node, out = []) {
  const walk = (n) => {
    if (ts.isCallExpression(n)) out.push(n)
    ts.forEachChild(n, walk)
  }
  walk(node)
  return out
}

/** The symbol of the value an expression reads: a shorthand property's is the variable it names. */
function valueSymbol(checker, expr) {
  if (ts.isShorthandPropertyAssignment(expr.parent) && expr.parent.name === expr)
    return checker.getShorthandAssignmentValueSymbol(expr.parent)
  return checker.getSymbolAtLocation(expr)
}

/**
 * The texts an expression can be, as literals of the source: a string literal (or a constant of
 * one), a union of them, or the variable of a `for (const x of ['a', 'b'])`.
 */
function literals(checker, expr) {
  if (!expr) return undefined
  const type = checker.getTypeAtLocation(expr)
  const parts = type.isUnion() ? type.types : [type]
  if (parts.every((t) => t.isStringLiteral())) return parts.map((t) => t.value)
  if (ts.isIdentifier(expr)) {
    const decl = resolved(checker, valueSymbol(checker, expr))?.valueDeclaration
    const loop = decl?.parent?.parent
    if (
      decl &&
      ts.isVariableDeclaration(decl) &&
      loop &&
      ts.isForOfStatement(loop) &&
      ts.isArrayLiteralExpression(loop.expression) &&
      loop.expression.elements.every(ts.isStringLiteral)
    )
      return loop.expression.elements.map((e) => e.text)
  }
  return undefined
}

/** The nearest function with a body around `node`. */
function enclosing(node) {
  for (let n = node.parent; n; n = n.parent) if (isFunctionLikeWithBody(n)) return n
  return undefined
}

/** The parameter an expression is, `{ fn, index }`, where it is one of a function around it. */
function parameterOf(checker, expr) {
  if (!expr || !ts.isIdentifier(expr)) return undefined
  const decl = valueSymbol(checker, expr)?.valueDeclaration
  if (!decl || !ts.isParameter(decl) || !isFunctionLikeWithBody(decl.parent)) return undefined
  return { fn: decl.parent, index: decl.parent.parameters.indexOf(decl) }
}

/** A function's key: its module, and its name (`Class.method` for a method). */
function functionKey(fn) {
  const file = moduleKey(fn.getSourceFile().fileName)
  if (!file) return undefined
  let name
  if (ts.isFunctionDeclaration(fn) && fn.name) name = fn.name.text
  else if (ts.isMethodDeclaration(fn) && ts.isIdentifier(fn.name)) {
    const cls = fn.parent
    name = `${ts.isClassLike(cls) && cls.name ? cls.name.text : '?'}.${fn.name.text}`
  } else if (
    (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn)) &&
    ts.isVariableDeclaration(fn.parent) &&
    ts.isIdentifier(fn.parent.name)
  )
    name = fn.parent.name.text
  return name ? `${file}#${name}` : undefined
}

/** The key of what a call calls: its declaration's module and name, through an alias. */
function calleeKey(checker, call) {
  const callee = call.expression
  if (ts.isPropertyAccessExpression(callee)) {
    const obj = resolved(checker, checker.getSymbolAtLocation(callee.expression))
    const decl = obj?.valueDeclaration ?? obj?.declarations?.[0]
    const file = decl && moduleKey(decl.getSourceFile().fileName)
    return file && obj ? `${file}#${obj.getName()}.${callee.name.text}` : undefined
  }
  const s = resolved(checker, checker.getSymbolAtLocation(callee))
  const decl = s?.declarations?.find((d) => isFunctionLikeWithBody(d)) ?? s?.declarations?.[0]
  const file = decl && moduleKey(decl.getSourceFile().fileName)
  return file ? `${file}#${s.getName()}` : undefined
}

/**
 * The seam's own recorders, by function key: where in a call of each the name, and the `from`, of what
 * it records is (an argument's index, or a `from` the recorder fixes), and what it records: a plan
 * `value`, a `preset`, or a call the engine `judge`s, which its `request` says (its argument's index).
 */
const SEAM_RECORDERS = [
  [`${SEAM}#called`, { name: 0, from: 1, records: 'value' }],
  [`${SEAM}#recorded`, { name: 0, from: 1, records: 'value' }],
  [`${SEAM}#named`, { name: 0, from: 1, records: 'value', constant: true }],
  [`${SEAM}#registerNativePreset`, { name: 1, from: 0, records: 'preset' }],
  [`${SEAM}#registerPresetRules`, { name: 1, from: 0, records: 'preset' }],
  [`${SEAM}#askWithHost`, { request: 2 }],
]

/** The expression an object literal gives a property, written out or as a shorthand (`{ name }`). */
function property(object, name) {
  for (const p of object.properties) {
    if (ts.isPropertyAssignment(p) && p.name.getText() === name) return p.initializer
    if (ts.isShorthandPropertyAssignment(p) && p.name.text === name) return p.name
  }
  return undefined
}

/**
 * A plan's step written out as an object, `{ name, from, args }` (eess-ts's `nativeTsStep`, which
 * makes a builder's head, writes `from` as `...(from !== undefined ? { from } : {})`).
 */
function stepLiteral(node) {
  if (!ts.isObjectLiteralExpression(node)) return undefined
  const nameExpr = property(node, 'name')
  if (!nameExpr || !property(node, 'args')) return undefined
  // `{ name: s.name, … }`: a step already recorded, written again.
  if (ts.isPropertyAccessExpression(nameExpr) && nameExpr.name.text === 'name') return undefined
  const unwrapped = (e) => (ts.isParenthesizedExpression(e) ? unwrapped(e.expression) : e)
  const given = node.properties
    .filter(ts.isSpreadAssignment)
    .map((p) => unwrapped(p.expression))
    .find((e) => ts.isConditionalExpression(e) && ts.isObjectLiteralExpression(e.whenTrue))
  const fromExpr = property(node, 'from') ?? (given ? property(given.whenTrue, 'from') : undefined)
  return fromExpr ? { nameExpr, fromExpr, records: 'value' } : undefined
}

/**
 * What a request to the engine records, `{ op: 'call', function: fn, … }`: a function judged at the call. One
 * a function was itself given is its callers'; one written in neither place may be a call's, so its name is
 * none that can be read, and it is refused.
 */
function judgedCall(checker, recorders, request) {
  const passed = parameterOf(checker, request)
  if (passed && recorders.has(functionKey(passed.fn) ?? '')) return undefined
  const op = request && ts.isObjectLiteralExpression(request) ? property(request, 'op') : undefined
  if (!op || !ts.isStringLiteral(op)) return { nameExpr: undefined, records: 'judge' }
  return op.text === 'call'
    ? { nameExpr: property(request, 'function'), fromExpr: undefined, records: 'judge' }
    : undefined
}

/** What a call records, where it is a recorder's: where its name and `from` are, and what it records. */
function recorderCall(checker, recorders, call) {
  const key = calleeKey(checker, call)
  if (!key) return undefined
  // `recipes.set(made, [{ name, from, args }])`: the step written out.
  if (key === `${SEAM}#recipes.set`) {
    const steps = call.arguments[1]
    const first = steps && ts.isArrayLiteralExpression(steps) ? steps.elements[0] : undefined
    return first ? stepLiteral(first) : undefined
  }
  const r = recorders.get(key)
  if (!r) return undefined
  if (r.request !== undefined) return judgedCall(checker, recorders, call.arguments[r.request])
  const fromExpr = typeof r.from === 'number' ? call.arguments[r.from] : undefined
  return {
    nameExpr: call.arguments[r.name],
    fromExpr,
    from: typeof r.from === 'string' ? r.from : fromExpr ? undefined : r.fromDefault,
    records: r.records,
    constant: r.constant,
  }
}

/**
 * Every site of the program that records a literal name: `{ call, name, from, records, constant }`,
 * and the recorder calls whose name could not be read (`unread`).
 */
export function recordingSites(checker, files) {
  const recorders = new Map(SEAM_RECORDERS)
  const nodes = files.flatMap((f) => {
    const out = []
    const walk = (n) => {
      if (ts.isCallExpression(n) || stepLiteral(n)) out.push(n)
      ts.forEachChild(n, walk)
    }
    walk(f)
    return out
  })
  const read = (node) =>
    ts.isCallExpression(node) ? recorderCall(checker, recorders, node) : stepLiteral(node)
  for (let added = 1; added > 0; ) {
    added = 0
    for (const node of nodes) {
      const { request } = recorders.get(ts.isCallExpression(node) && calleeKey(checker, node)) ?? {}
      const passed = request !== undefined && parameterOf(checker, node.arguments[request])
      const by = passed && functionKey(passed.fn)
      if (by && !recorders.has(by)) {
        recorders.set(by, { request: passed.index })
        added++
      }
      const r = read(node)
      const name = r && parameterOf(checker, r.nameExpr)
      const key = name && functionKey(name.fn)
      if (!key || recorders.has(key)) continue
      const from = parameterOf(checker, r.fromExpr)
      const fromParam = from?.fn === name.fn ? from.fn.parameters[from.index] : undefined
      recorders.set(key, {
        name: name.index,
        from: fromParam ? from.index : (r.from ?? literals(checker, r.fromExpr)?.[0]),
        fromDefault: fromParam?.initializer
          ? literals(checker, fromParam.initializer)?.[0]
          : undefined,
        records: r.records,
        constant: r.constant,
      })
      added++
    }
  }
  const sites = []
  const unread = []
  for (const call of nodes) {
    const r = read(call)
    if (!r) continue
    const names = literals(checker, r.nameExpr)
    if (!names) {
      const passes = parameterOf(checker, r.nameExpr)
      if (!passes || !recorders.has(functionKey(passes.fn) ?? '')) unread.push(call)
      continue
    }
    const from = r.from ?? literals(checker, r.fromExpr)?.[0]
    for (const name of names)
      sites.push({ call, name, from, records: r.records, constant: r.constant })
  }
  return { sites, unread, recorders }
}

/** The step classes the program declares (`steps(Class)`), by symbol: `{ pkg, name, decl }`. */
export function stepClassesOf(checker, files) {
  const found = new Map()
  const unread = []
  for (const call of files.flatMap((f) => callsUnder(f))) {
    if (calleeKey(checker, call) !== `${SEAM}#steps`) continue
    const arg = call.arguments[0]
    const symbol = arg && resolved(checker, checker.getSymbolAtLocation(arg))
    const decl = symbol?.declarations?.find(ts.isClassDeclaration)
    if (!symbol || !decl) unread.push(call)
    else
      found.set(symbol, {
        pkg: moduleKey(decl.getSourceFile().fileName)?.split(':')[0],
        name: symbol.getName(),
        decl,
      })
  }
  return { found, unread }
}

/** Where a node is, as a refusal names it: `packages/ts/src/x.ts:12`. */
export function at(node) {
  const file = node.getSourceFile()
  const { line } = file.getLineAndCharacterOfPosition(node.getStart())
  return `${file.fileName.slice(ROOT.length + 1)}:${line + 1}`
}
