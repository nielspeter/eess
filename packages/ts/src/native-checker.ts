/**
 * TypeScript's own checker behind the native view's type reads (decision 4344, finding 4415). A
 * hand-written function that asks a view node for `getType()`, `getSymbol()`, `getBaseClass()` or
 * `getReturnType()`, and the engine's `haveReturnTypeMatching`, are answered by the checker of a
 * TypeScript `Program` for the rule's tsconfig: built on the first such read of a handle, never
 * before, kept beside that handle's views and dropped with them (`clearNative()`). No model of types
 * of our own: the language's own tool (ADR-025).
 *
 * The program is one of its own (ADR-025 clause 6, finding 4345): no ts-morph project is
 * made for it, but it is built as stock eess-ts's ts-morph project builds its program, with ts-morph's
 * TypeScript and lib files, so a type is read over the same program (finding 5572). Where the caller already
 * holds the ts-morph project of that tsconfig (it read `project()`'s `_project`, and so holds its
 * own nodes), that project's program answers, with ts-morph's TypeScript, so a process holds one
 * program for a tsconfig, not two (finding 4521: two in one test file held 0.5 GB more than stock
 * eess).
 *
 * A view node is found in the program by its kind and span (UTF-16 units, as both sides count);
 * a node the checker names is mapped back to a view the same way. A file whose text differs from
 * the view's, a node with no counterpart, or a method this module does not answer is refused by
 * name (`EessViewError`), never guessed. A node in a file the engine has not sent this handle is
 * asked for ({@link ViewWanted}): the engine sends that file's view and asks the call again.
 *
 * What a type, a symbol and a base class answer is ts-morph's own code over the same compiler
 * objects (ts-morph 27's `Type`, `Symbol`, `Node.getSymbol()`, `ClassLikeDeclarationBase
 * .getBaseClass()`, `TypeChecker.getTypeText()`'s default format), each recorded from ts-morph as
 * `ts-view` type cases.
 */
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import type { ts as tsm } from 'ts-morph'
import { loadedTsMorph } from './ts-morph-lazy.js'
import {
  EessViewError,
  registerCheckers,
  type NodeCore,
  type NodeView,
  type Views,
} from './native-view.js'
import { tsMorphProjectHeld, tsMorphWorkspaceHeld } from './core/project.js'
import { writeStderr, isRecord, nativeEnvironmentVariable } from '@nielspeter/eess/internal'
import { member, callMethod, list, refusing, InvalidOperationError } from './native-read.js'

type Ts = typeof tsm

/** A file the checker named that the host holds no view of: the engine is asked for it. */
export class ViewWanted extends Error {
  constructor(readonly path: string) {
    super(`the engine is asked for the view of ${path}`)
  }
}

/** The kinds' names as ts-morph's `getKindName()` gives them: no `First…`/`Last…` alias. */
function kindNames(ts: Ts): Map<number, string> {
  const names = new Map<number, string>()
  for (const [name, value] of Object.entries(ts.SyntaxKind)) {
    if (typeof value === 'number' && !/^(First|Last)/.test(name)) names.set(value, name)
  }
  return names
}

/**
 * A checker's program and its reads of nodes ({@link Checker}'s first half, split off so each class
 * stays within eess's class-length rule): the program, its type checker, and the nodes and views of
 * its files.
 */
class CheckerProgram {
  readonly program: tsm.Program
  readonly checker: tsm.TypeChecker
  protected readonly names: Map<number, string>
  protected readonly symbols = new Map<tsm.Symbol, SymbolView>()
  /** ts-morph's `Project.getSourceFiles()` of the project this checker reads: none for a program of its own. */
  protected projectFiles: (() => readonly tsm.SourceFile[]) | undefined

  protected constructor(
    readonly ts: Ts,
    readonly tsconfig: string,
    readonly views: Views,
    shared?: tsm.Program,
  ) {
    const started = performance.now()
    this.program = shared ?? stockProgramOf([tsconfig])
    this.checker = this.program.getTypeChecker()
    this.names = kindNames(ts)
    const ms = performance.now() - started
    if (nativeEnvironmentVariable('EESS_VIEW_CHECKER_LOG') !== undefined) {
      writeStderr(
        `[eess-view] TypeScript ${ts.version} checker for ${tsconfig}: ${this.program.getSourceFiles().length} files, ${ms.toFixed(0)} ms\n`,
      )
    }
  }

  /**
   * ts-morph's `Project.getSourceFiles()` of the call's project (finding 4791): ts-morph's own list,
   * in its order, each as its view; a file this handle holds no view of is asked of the engine now,
   * and those it cannot give as the program reads them are asked together (`wants`). A program of
   * the checker's own has no ts-morph project, and says so.
   */
  sourceFiles(method: string): NodeView[] {
    if (this.projectFiles === undefined)
      throw new EessViewError(
        `${method}() on the project of a native view: ${this.tsconfig} has no ts-morph project in this process`,
      )
    const files = this.projectFiles()
    this.views.fetchAll(files.filter((sf) => this.views.file(sf.fileName) === undefined))
    const missing = files.filter((sf) => this.views.file(sf.fileName) === undefined)
    for (const sf of missing) this.views.wanted.set(sf.fileName, sf.text)
    if (missing[0] !== undefined) throw new ViewWanted(missing[0].fileName)
    return files.map((sf) => this.viewOf(sf, method))
  }

  /** A compiler node's kind name, as ts-morph's `getKindName()` gives it. */
  kindName(node: tsm.Node): string {
    return this.names.get(node.kind) ?? String(node.kind)
  }

  /** The program's node for a view node: the innermost of its kind and span. */
  nodeOf(view: NodeCore, method: string): tsm.Node {
    const path = view._file.data.path
    const sf = this.program.getSourceFile(path)
    const where = `${method}() on a ${view.getKindName()} (${path}:${String(view.getStartLineNumber())})`
    if (sf === undefined)
      throw new EessViewError(`${where}: the file is not in the program of ${this.tsconfig}`)
    if (sf.text !== view._file.data.text)
      throw new EessViewError(`${where}: the file's text in the program differs from the view's`)
    if (view._i === 0) return sf
    const kind = kindNumber(this.ts, view.getKindName())
    const found = innermost(sf, view.getStart(), view.getEnd(), (n) => n.kind === kind)
    if (found === undefined)
      throw new EessViewError(`${where}: the node has no counterpart in TypeScript's program`)
    return found
  }

  /**
   * The program's node the engine names by its span in a file whose view it does not build (finding
   * 4931): the innermost with `getStart()` `at.start`, end `at.end` and a kind among `at.kinds` (any
   * but a syntax list for none), as the host's own project finds it (`spannedNodeOf`).
   */
  nodeAt(
    path: string,
    at: { start: number; end: number; kinds: readonly string[] },
    method: string,
  ): tsm.Node {
    const sf = this.program.getSourceFile(path)
    const where = `${method}() on a node at ${path}:${String(at.start)}-${String(at.end)}`
    if (sf === undefined)
      throw new EessViewError(`${where}: the file is not in the program of ${this.tsconfig}`)
    const list = this.ts.SyntaxKind.SyntaxList
    const ofKind =
      at.kinds.length === 0
        ? (n: tsm.Node): boolean => n.kind !== list
        : (n: tsm.Node): boolean => at.kinds.includes(this.kindName(n))
    const found = innermost(sf, at.start, at.end, ofKind)
    if (found === undefined)
      throw new EessViewError(
        `${where} (${at.kinds.join(', ') || 'any kind'}): the node has no counterpart in TypeScript's program`,
      )
    return found
  }

  /** The view of a node the checker names: its file's, by kind and span; an unsent file is asked for. */
  viewOf(node: tsm.Node, method: string): NodeView {
    const sf = node.getSourceFile()
    const file = this.views.file(sf.fileName) ?? this.views.fetched(sf.fileName, sf.text)
    if (file === undefined) {
      this.views.wanted.set(sf.fileName, sf.text)
      throw new ViewWanted(sf.fileName)
    }
    const name = this.kindName(node)
    if (file.data.text !== sf.text)
      throw new EessViewError(
        `${method}(): ${sf.fileName} in TypeScript's program differs from its view`,
      )
    const i = file.at(name, node.getStart(sf), node.end)
    if (i === undefined)
      throw new EessViewError(
        `${method}(): a ${name} at ${sf.fileName}:${String(sf.getLineAndCharacterOfPosition(node.getStart(sf)).line + 1)} has no node in the native view`,
      )
    return file.node(i)
  }
}

/** A TypeScript program's checker, as the views read it: its program and nodes ({@link CheckerProgram}), and its types and symbols. */
export class Checker extends CheckerProgram {
  private constructor(ts: Ts, tsconfig: string, views: Views, shared?: tsm.Program) {
    super(ts, tsconfig, views, shared)
  }

  /**
   * The checker of `tsconfig`: over a program of its own, built as stock's ts-morph project builds
   * its program (finding 5572), or over the program of the ts-morph project the caller holds for it
   * (`project()`'s `_project`), unless `own` asks for one (a file changed since a program was read).
   */
  static build(tsconfig: string, views: Views, ownProgram = false): Checker {
    const shared = ownProgram ? undefined : tsMorphProjectHeld(tsconfig)
    if (shared !== undefined) {
      // ts-morph's TypeScript (ts-morph 27: 5.9), as ts-morph itself reads the program.
      return Checker.over(
        new Checker(loadedTsMorph().ts, tsconfig, views, shared.getProgram().compilerObject),
        () => shared.getSourceFiles(),
      )
    }
    return new Checker(
      loadedTsMorph().ts,
      tsconfig,
      views,
      ownProgram ? undefined : keptProgram(tsconfig, () => stockProgramOf([tsconfig])),
    )
  }

  /**
   * The checker of a `workspace(tsconfigs)` (finding 4791): over a program of its own, built as
   * stock's `workspace()` project builds its program (its first tsconfig's options, every
   * tsconfig's files; finding 5572); or over the program of the ts-morph project the caller holds
   * for it (`workspace()`'s `_project`), unless `own` asks for one.
   */
  static workspace(tsconfigs: readonly string[], views: Views, ownProgram = false): Checker {
    const name = `workspace(${tsconfigs.join(', ')})`
    const shared = ownProgram ? undefined : tsMorphWorkspaceHeld(tsconfigs)
    if (shared !== undefined)
      return Checker.over(
        new Checker(loadedTsMorph().ts, name, views, shared.getProgram().compilerObject),
        () => shared.getSourceFiles(),
      )
    if (tsconfigs.length === 0) throw new EessViewError(`${name}: a workspace of no tsconfig`)
    const make = (): tsm.Program => stockProgramOf(tsconfigs)
    return new Checker(
      loadedTsMorph().ts,
      name,
      views,
      ownProgram ? make() : keptProgram(name, make),
    )
  }

  /** The checker of a project the caller built by hand (`held`): over that ts-morph project's own program. */
  static held(name: string, views: Views, project: object): Checker {
    const program = member(callMethod(project, 'getProgram'), 'compilerObject')
    if (!isProgram(program))
      throw new EessViewError(
        `the project built by hand that ${name} names has no TypeScript program`,
      )
    return Checker.over(new Checker(loadedTsMorph().ts, name, views, program), () =>
      list(callMethod(project, 'getSourceFiles')),
    )
  }

  /** `c`, reading its project's files with `files` (ts-morph's own `SourceFile`s, read when asked). */
  private static over(c: Checker, files: () => readonly unknown[]): Checker {
    c.projectFiles = () =>
      files()
        .map((f) => member(f, 'compilerNode'))
        .filter(isSourceFile)
    return c
  }

  /** The view of a compiler type (ts-morph's `Type`), refusing what it does not answer. */
  type(t: tsm.Type): TypeView {
    return guarded(new TypeView(this, t), 'Type')
  }

  /** The view of a compiler symbol (ts-morph's `Symbol`), one per symbol. */
  symbol(s: tsm.Symbol): SymbolView {
    let v = this.symbols.get(s)
    if (v === undefined) {
      v = guarded(new SymbolView(this, s), 'Symbol')
      this.symbols.set(s, v)
    }
    return v
  }

  /** ts-morph's `Node.getSymbol()`: the bound symbol, the checker's at the node, or its name's. */
  symbolAt(node: tsm.Node): SymbolView | undefined {
    const bound = member(node, 'symbol')
    if (isSymbol(bound)) return this.symbol(bound)
    const at = this.checker.getSymbolAtLocation(node)
    if (at !== undefined) return this.symbol(at)
    const name = member(node, 'name')
    return isNode(name) ? this.symbolAt(name) : undefined
  }

  /**
   * ts-morph's `getModuleSpecifierSourceFile()` (`ModuleUtils.getReferencedSourceFileFromSymbol`):
   * the specifier's symbol's first declaration, when it is a source file.
   */
  moduleSourceFile(specifier: tsm.Node, method: string): NodeView | undefined {
    const declaration = this.checker.getSymbolAtLocation(specifier)?.getDeclarations()?.[0]
    return declaration !== undefined && this.ts.isSourceFile(declaration)
      ? this.viewOf(declaration, method)
      : undefined
  }

  /** ts-morph's `ClassLikeDeclarationBase.getBaseClass()`. */
  baseClass(node: tsm.Node, method: string): NodeView | undefined {
    const bases = (this.checker.getTypeAtLocation(node).getBaseTypes() ?? []).flatMap((t) =>
      t.isIntersection() ? t.types : [t],
    )
    const declarations = bases
      .map((t) => t.getSymbol())
      .filter((s): s is tsm.Symbol => s !== undefined)
      .flatMap((s) => s.declarations ?? [])
      .filter((d) => d.kind === this.ts.SyntaxKind.ClassDeclaration)
    const only = declarations.length === 1 ? declarations[0] : undefined
    return only === undefined ? undefined : this.viewOf(only, method)
  }

  /**
   * ts-morph's `ExportableNode.isExported()` past the `export` keyword: whether the source file's
   * symbol exports (its `exports` table) the node's symbol, or an alias of it (finding 5551).
   */
  exportedBySymbol(node: tsm.Node): boolean {
    const own = compilerSymbolOf(this, node)
    const file = compilerSymbolOf(this, node.getSourceFile())
    if (own === undefined || file === undefined) return false
    return [...(file.exports?.values() ?? [])].some(
      (e) =>
        e === own ||
        ((e.flags & this.ts.SymbolFlags.Alias) !== 0 && this.checker.getAliasedSymbol(e) === own),
    )
  }

  /** ts-morph's `ReturnTypedNode.getReturnType()`: the return type of the node's signature. */
  returnType(node: tsm.Node): tsm.Type {
    if (node.kind === this.ts.SyntaxKind.CallExpression) return this.checker.getTypeAtLocation(node)
    const signature = this.ts.isFunctionLike(node)
      ? this.checker.getSignatureFromDeclaration(node)
      : undefined
    if (signature === undefined)
      throw new InvalidOperationError('Expected the node to have a signature.')
    return signature.getReturnType()
  }

  /** ts-morph's `TypeChecker.getTypeText()`: its default format when none is given. */
  text(t: tsm.Type, enclosing?: tsm.Node, flags?: number): string {
    const F = this.ts.TypeFormatFlags
    let format = flags
    if (format === undefined) {
      format =
        F.UseTypeOfFunction |
        F.NoTruncation |
        F.UseFullyQualifiedType |
        F.WriteTypeArgumentsOfSignature
      if (enclosing?.kind === this.ts.SyntaxKind.TypeAliasDeclaration) format |= F.InTypeAlias
    }
    return this.checker.typeToString(t, enclosing, format)
  }
}

/**
 * ts-morph's `SourceFile.getExportedDeclarations()` of the module `sf` (finding 4791): each name
 * the checker says the module exports, with its declarations, an import or re-export followed to
 * what it names, as ts-morph's own walk follows it; each as its view.
 */
function exportedDeclarations(c: Checker, sf: tsm.Node, method: string): Map<string, NodeView[]> {
  const out = new Map<string, NodeView[]>()
  const symbol = compilerSymbolOf(c, sf)
  if (symbol === undefined) return out
  for (const exported of c.checker.getExportsOfModule(symbol)) {
    for (const d of exported.getDeclarations() ?? []) {
      const found = [...declarationsOf(c, d)].map((n) => c.viewOf(n, method))
      const kept = out.get(exported.getName())
      // Appended one at a time: a spread is a call with an argument per declaration (bug 0667).
      if (kept === undefined) out.set(exported.getName(), found)
      else for (const n of found) kept.push(n)
    }
  }
  return out
}

/** A node's compiler symbol, as ts-morph's `Node.getSymbol()` finds it: bound, the checker's at it, else its name's. */
function compilerSymbolOf(c: Checker, node: tsm.Node): tsm.Symbol | undefined {
  const bound = member(node, 'symbol')
  if (isSymbol(bound)) return bound
  const at = c.checker.getSymbolAtLocation(node)
  if (at !== undefined) return at
  const name = member(node, 'name')
  return isNode(name) ? compilerSymbolOf(c, name) : undefined
}

/** What an alias names (ts-morph's `getAliasedSymbol() || symbol`), else the symbol itself. */
function aliasedOf(c: Checker, s: tsm.Symbol): tsm.Symbol {
  return (s.flags & c.ts.SymbolFlags.Alias) !== 0 ? c.checker.getAliasedSymbol(s) : s
}

/**
 * The declarations an exported declaration stands for, as ts-morph's `getExportedDeclarations()`
 * walks it (`getDeclarationHandlingImportsAndExports`): an export or import specifier, an import
 * clause, `* as ns` and `export =` followed to what they name; anything else itself.
 */
function* declarationsOf(c: Checker, d: tsm.Node): Generator<tsm.Node> {
  const ts = c.ts
  const ofSymbol = function* (s: tsm.Symbol | undefined): Generator<tsm.Node> {
    for (const x of s?.getDeclarations() ?? []) yield* declarationsOf(c, x)
  }
  if (ts.isExportSpecifier(d)) {
    yield* ofSymbol(c.checker.getExportSpecifierLocalTargetSymbol(d))
  } else if (ts.isExportAssignment(d)) {
    if (!ts.isIdentifier(d.expression)) yield d.expression
    else yield* ofSymbol(compilerSymbolOf(c, d.expression))
  } else if (
    ts.isImportSpecifier(d) ||
    ts.isNamespaceImport(d) ||
    ts.isNamespaceExport(d) ||
    ts.isImportClause(d)
  ) {
    const name = d.name
    const symbol = name === undefined ? undefined : compilerSymbolOf(c, name)
    if (symbol !== undefined) yield* ofSymbol(aliasedOf(c, symbol))
  } else {
    yield d
  }
}

/** A type or a symbol, behind a guard: a method it does not answer is refused by name, never `undefined`. */
function guarded<T extends object>(target: T, what: string): T {
  return refusing(target, (k) => {
    throw new EessViewError(
      `${k}() on a ${what}: the native view's ${what} does not answer this method (decision 4344)`,
    )
  })
}

const has = (flags: number, flag: number): boolean => (flags & flag) === flag

/** An object type's `objectFlags` (0 for a type that has none). */
function objectFlagsOf(t: tsm.Type): number {
  const flags = member(t, 'objectFlags')
  return typeof flags === 'number' ? flags : 0
}

/** Whether `t` is a type reference (`ObjectFlags.Reference`), whose type arguments the checker reads. */
function isTypeReference(c: Checker, t: tsm.Type): t is tsm.TypeReference {
  return has(t.flags, c.ts.TypeFlags.Object) && has(objectFlagsOf(t), c.ts.ObjectFlags.Reference)
}

/** ts-morph's `Type.getTypeArguments()`: a type reference's arguments, none for any other type. */
export function typeArgumentsOf(c: Checker, t: tsm.Type): readonly tsm.Type[] {
  return isTypeReference(c, t) ? c.checker.getTypeArguments(t) : []
}

/**
 * Each program a checker of its own was built over, by its tsconfig, while a checker holds it: the
 * checkers of two records of views (a handle's, for a rule's functions, and `project()`'s outside
 * any rule, finding 4345) read one program, as they read the one ts-morph project before.
 */
const programs = new Map<string, WeakRef<tsm.Program>>()
function keptProgram(key: string, make: () => tsm.Program): tsm.Program {
  const kept = programs.get(key)?.deref()
  if (kept !== undefined) return kept
  const made = make()
  programs.set(key, new WeakRef(made))
  return made
}

let commonLoaded: unknown
/**
 * `@ts-morph/common` as ts-morph loads it (resolved from ts-morph's own folder): the TypeScript, the
 * file system with the lib files in memory, the tsconfig reader and the compiler host stock eess-ts's
 * ts-morph `Project` builds its program with (finding 5572). Loaded on its first read, as ts-morph
 * is (finding 6150).
 */
function common(): unknown {
  commonLoaded ??= createRequire(createRequire(import.meta.url).resolve('ts-morph'))(
    '@ts-morph/common',
  )
  return commonLoaded
}

/** An instance of a class of `@ts-morph/common`, by its name; one it lacks is refused by name. */
function commonNew(name: string, ...args: unknown[]): unknown {
  const made: unknown = Reflect.construct(commonPart(name), args)
  return made
}

/** A function of `@ts-morph/common`, by its name, called with `args`. */
function commonCall(name: string, ...args: unknown[]): unknown {
  const out: unknown = Reflect.apply(commonPart(name), undefined, args)
  return out
}

/** A class or function of `@ts-morph/common`, by its name; one it lacks is refused by name. */
function commonPart(name: string) {
  const part = member(common(), name)
  if (typeof part !== 'function')
    throw new EessViewError(
      `the \`@ts-morph/common\` ts-morph loads has no ${name}, which stock's project reads its program with`,
    )
  return part
}

/** ts-morph's file system over the disk, with the lib files in memory at `/node_modules/typescript/lib`. */
function fileSystemOf(): unknown {
  return commonNew('TransactionalFileSystem', {
    fileSystem: commonNew('RealFileSystemHost'),
    skipLoadingLibFiles: undefined,
    libFolderPath: undefined,
  })
}

/** Tsconfigs as stock's `workspace()` orders them: resolved, in codepoint order; the first's options are the project's. */
function sortedOf(tsconfigs: readonly string[]): string[] {
  return tsconfigs.map((p) => resolve(p)).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))
}

/**
 * The program stock eess-ts's ts-morph `Project` answers its type reads with (finding 5572), built
 * as ts-morph 27 builds it (`Project`, `LanguageService`, `CompilerFactory`, `Program`), without its
 * wrappers: ts-morph's TypeScript (`@ts-morph/common`'s); its file system, which serves the lib files
 * from memory at `/node_modules/typescript/lib` (finding 5573); the tsconfig's options and files as
 * its `TsConfigResolver` reads them; each file read and parsed as its `CompilerFactory` and
 * `DocumentRegistry` do; its compiler host (`createHosts`); and the root files the project held when
 * it made its program. `project(tsconfig)`: the tsconfig's files, the program `new Project()` makes
 * resolving their dependencies, which stock reads to the end. `workspace(tsconfigs)`: that program
 * of the first; each other tsconfig's files then added and, where one is new, a program of every
 * file the project holds, in the order it read them, made over the first, as its next read makes it.
 */
function stockProgramOf(named: readonly string[]): tsm.Program {
  const [primary, ...rest] = sortedOf(named)
  if (primary === undefined) throw new EessViewError('a workspace of no tsconfig')
  if (member(common(), 'ts') !== loadedTsMorph().ts)
    throw new EessViewError("the `@ts-morph/common` ts-morph loads is not ts-morph's TypeScript")
  const fileSystem = fileSystemOf()
  const read = (tsconfig: string): { resolver: unknown; options: tsm.CompilerOptions } => {
    const resolver = commonNew(
      'TsConfigResolver',
      fileSystem,
      callMethod(fileSystem, 'getStandardizedAbsolutePath', tsconfig),
      'utf-8',
    )
    return { resolver, options: optionsRead(resolver, tsconfig) }
  }
  const first = read(primary)
  const container = commonNew('CompilerOptionsContainer')
  callMethod(container, 'set', first.options)
  const settings = (): tsm.CompilerOptions => {
    const options = callMethod(container, 'get')
    if (!isCompilerOptions(options))
      throw new EessViewError(`the compiler options of ${primary} are not an object`)
    return options
  }
  const encoding = String(callMethod(container, 'getEncoding'))
  const registry = commonNew('DocumentRegistry', fileSystem)
  const strings = member(common(), 'StringUtils')
  const dirOf = (p: string): string =>
    String(callMethod(member(common(), 'FileUtils'), 'getDirPath', p))
  // ts-morph's `CompilerFactory`: each file read once, by its standardized path, held in the order read.
  const files = new Map<string, tsm.SourceFile>()
  const dirs = new Set<string>()
  const addOrGet = (path: string): tsm.SourceFile | undefined => {
    const kept = files.get(path)
    if (kept !== undefined) return kept
    const raw = callMethod(fileSystem, 'readFileIfExistsSync', path, encoding)
    if (typeof raw !== 'string') return undefined
    const text =
      callMethod(strings, 'hasBom', raw) === true
        ? String(callMethod(strings, 'stripBom', raw))
        : raw
    const sf = callMethod(
      registry,
      'createOrUpdateSourceFile',
      path,
      settings(),
      loadedTsMorph().ts.ScriptSnapshot.fromString(text),
      undefined,
    )
    if (!isSourceFile(sf))
      throw new EessViewError(`ts-morph's document registry made no source file of ${path}`)
    files.set(sf.fileName, sf)
    dirs.add(dirOf(sf.fileName))
    return sf
  }
  const sourceFileContainer = {
    addOrGetSourceFileFromFilePath: (p: string): Promise<tsm.SourceFile | undefined> =>
      Promise.resolve(addOrGet(p)),
    addOrGetSourceFileFromFilePathSync: (p: string): tsm.SourceFile | undefined => addOrGet(p),
    containsDirectoryAtPath: (d: string): boolean => dirs.has(d),
    containsSourceFileAtPath: (p: string): boolean => files.has(p),
    getSourceFileFromCacheFromFilePath: (p: string): tsm.SourceFile | undefined => files.get(p),
    getSourceFilePaths: (): Iterable<string> => files.keys(),
    getSourceFileVersion: (sf: tsm.SourceFile): unknown =>
      callMethod(registry, 'getSourceFileVersion', sf),
    getChildDirectoriesOfDirectory: (): string[] => [],
  }
  const hosts = commonCall('createHosts', {
    transactionalFileSystem: fileSystem,
    sourceFileContainer,
    compilerOptions: container,
    getNewLine: () => '\n',
    getProjectVersion: () => '0',
    resolutionHost: {},
    libFolderPath: undefined,
    skipLoadingLibFiles: undefined,
  })
  const host = member(hosts, 'compilerHost')
  if (!isCompilerHost(host))
    throw new EessViewError("ts-morph's `createHosts` made no compiler host")
  const errors = list(callMethod(first.resolver, 'getErrors')).filter(isDiagnostic)
  for (const p of pathsOf(first.resolver, first.options)) addOrGet(p)
  const program = loadedTsMorph().ts.createProgram(
    [...files.keys()],
    settings(),
    host,
    undefined,
    errors,
  )
  const held = files.size
  for (const more of rest) {
    const next = read(more)
    for (const p of pathsOf(next.resolver, next.options)) addOrGet(p)
  }
  // A file new to the project resets its program: its next read makes one of every file it holds.
  return files.size > held
    ? loadedTsMorph().ts.createProgram([...files.keys()], settings(), host, program, errors)
    : program
}

/** A `TsConfigResolver`'s compiler options; a tsconfig it cannot read is refused by name. */
function optionsRead(resolver: unknown, tsconfig: string): tsm.CompilerOptions {
  let options: unknown
  try {
    options = callMethod(resolver, 'getCompilerOptions')
  } catch (error) {
    throw new EessViewError(
      `TypeScript could not read ${tsconfig}: ${error instanceof Error ? error.message : String(error)}`,
    )
  }
  if (!isCompilerOptions(options))
    throw new EessViewError(`TypeScript read no compiler options from ${tsconfig}`)
  return options
}

/** A `TsConfigResolver`'s files of the tsconfig, in its order. */
function pathsOf(resolver: unknown, options: tsm.CompilerOptions): string[] {
  return list(member(callMethod(resolver, 'getPaths', options), 'filePaths')).filter(
    (p): p is string => typeof p === 'string',
  )
}

/**
 * Each tsconfig's options by its path and text, read once, as stock's project reads them once when
 * it is made: its resolver walks the tsconfig's folders for its files, which a caller asking for the
 * options at each path would otherwise pay for each time.
 */
const optionsByTsconfig = new Map<string, tsm.CompilerOptions>()

/**
 * ts-morph's `Project.getCompilerOptions()` of a `project(tsconfig)` or a `workspace(tsconfigs)`
 * (its first tsconfig's, in stock's order): the options stock's project holds, read as it reads them
 * (`TsConfigResolver`, finding 5572), once per tsconfig, without a program or a ts-morph project;
 * each call a copy, as ts-morph's is.
 */
export function compilerOptionsOf(tsconfigs: readonly string[]): tsm.CompilerOptions {
  const [primary] = sortedOf(tsconfigs)
  if (primary === undefined)
    throw new EessViewError('the compiler options of a workspace of no tsconfig')
  let text: string
  try {
    text = readFileSync(primary, 'utf8')
  } catch (error) {
    throw new EessViewError(
      `TypeScript could not read ${primary}: ${error instanceof Error ? error.message : String(error)}`,
    )
  }
  const key = `${primary}\0${text}`
  let options = optionsByTsconfig.get(key)
  if (options === undefined) {
    const fileSystem = fileSystemOf()
    options = optionsRead(
      commonNew(
        'TsConfigResolver',
        fileSystem,
        callMethod(fileSystem, 'getStandardizedAbsolutePath', primary),
        'utf-8',
      ),
      primary,
    )
    optionsByTsconfig.set(key, options)
  }
  return { ...options }
}

/** The innermost node of `sf` with this span (`getStart()` to its end) that `wanted` holds for (the last the walk reaches). */
function innermost(
  sf: tsm.SourceFile,
  start: number,
  end: number,
  wanted: (n: tsm.Node) => boolean,
): tsm.Node | undefined {
  let found: tsm.Node | undefined
  const visit = (n: tsm.Node): void => {
    if (n.end === end && n.getStart(sf) === start && wanted(n)) found = n
    for (const c of n.getChildren(sf)) if (c.pos <= start && end <= c.end) visit(c)
  }
  visit(sf)
  return found
}

/** A kind's number by its name, as `ts.SyntaxKind[name]` reads it. */
function kindNumber(ts: Ts, name: string): number | undefined {
  const value: unknown = Reflect.get(ts.SyntaxKind, name)
  return typeof value === 'number' ? value : undefined
}

/** Whether `v` is a compiler symbol (the checker's, as a node's `symbol` holds it). */
function isSymbol(v: unknown): v is tsm.Symbol {
  return typeof member(v, 'getName') === 'function' && typeof member(v, 'flags') === 'number'
}

/** Whether `v` is a compiler node (as a declaration's `name` holds it). */
function isNode(v: unknown): v is tsm.Node {
  return typeof member(v, 'kind') === 'number' && typeof member(v, 'getSourceFile') === 'function'
}

/** Whether `v` is a compiler program (a ts-morph project's `getProgram().compilerObject`). */
/** A compiler source file, read from a ts-morph `SourceFile`'s `compilerNode`. */
function isSourceFile(v: unknown): v is tsm.SourceFile {
  return (
    isNode(v) && typeof member(v, 'fileName') === 'string' && typeof member(v, 'text') === 'string'
  )
}

function isProgram(v: unknown): v is tsm.Program {
  return (
    typeof member(v, 'getTypeChecker') === 'function' &&
    typeof member(v, 'getSourceFile') === 'function'
  )
}

/** Whether `v` is a compiler host (`createHosts`' `compilerHost`). */
function isCompilerHost(v: unknown): v is tsm.CompilerHost {
  return (
    typeof member(v, 'getSourceFile') === 'function' &&
    typeof member(v, 'getDefaultLibFileName') === 'function' &&
    typeof member(v, 'fileExists') === 'function'
  )
}

/** Whether `v` is a set of compiler options (an object of them, as TypeScript reads a tsconfig). */
function isCompilerOptions(v: unknown): v is tsm.CompilerOptions {
  return isRecord(v)
}

/** Whether `v` is a compiler diagnostic (a tsconfig's, as `TsConfigResolver.getErrors()` gives them). */
function isDiagnostic(v: unknown): v is tsm.Diagnostic {
  return isRecord(v) && typeof v['category'] === 'number' && 'messageText' in v
}

/**
 * ts-morph's `Type`, over the checker's: what eess-ts's type matchers and the census read. One class
 * per part of ts-morph's surface (its structure, its members, its kind), each on the one before:
 * `TypeView` is the whole.
 */
class TypeCore {
  constructor(
    protected readonly _c: Checker,
    protected readonly _t: tsm.Type,
  ) {}
  /** The view of another type of the same checker. */
  protected wrap(t: tsm.Type): TypeView {
    return this._c.type(t)
  }
  /** Whether the type has the type flag `f`. */
  protected flag(f: number): boolean {
    return has(this._t.flags, f)
  }
  /** Whether the type has the object flag `f`. */
  protected objectFlag(f: number): boolean {
    return has(this.getObjectFlags(), f)
  }
  /** ts-morph's `Type.getText()`, as the native view answers it. */
  getText(enclosingNode?: NodeView, typeFormatFlags?: number): string {
    const enclosing =
      enclosingNode === undefined ? undefined : this._c.nodeOf(enclosingNode, 'getText')
    return this._c.text(this._t, enclosing, typeFormatFlags)
  }
  /** ts-morph's `Type.getFlags()`, as the native view answers it. */
  getFlags(): number {
    return this._t.flags
  }
  /** ts-morph's `Type.getObjectFlags()`, as the native view answers it. */
  getObjectFlags(): number {
    return this.flag(this._c.ts.TypeFlags.Object) ? objectFlagsOf(this._t) : 0
  }
  /** ts-morph's `Type.isUnion()`, as the native view answers it. */
  isUnion(): boolean {
    return this._t.isUnion()
  }
  /** ts-morph's `Type.isIntersection()`, as the native view answers it. */
  isIntersection(): boolean {
    return this._t.isIntersection()
  }
  /** ts-morph's `Type.isUnionOrIntersection()`, as the native view answers it. */
  isUnionOrIntersection(): boolean {
    return this._t.isUnionOrIntersection()
  }
  /** ts-morph's `Type.getUnionTypes()`, as the native view answers it. */
  getUnionTypes(): TypeView[] {
    return this._t.isUnion() ? this._t.types.map((t) => this.wrap(t)) : []
  }
  /** ts-morph's `Type.getIntersectionTypes()`, as the native view answers it. */
  getIntersectionTypes(): TypeView[] {
    return this._t.isIntersection() ? this._t.types.map((t) => this.wrap(t)) : []
  }
  /** ts-morph's `Type.getNonNullableType()`, as the native view answers it. */
  getNonNullableType(): TypeView {
    return this.wrap(this._t.getNonNullableType())
  }
  /** ts-morph's `Type.getApparentType()`, as the native view answers it. */
  getApparentType(): TypeView {
    return this.wrap(this._c.checker.getApparentType(this._t))
  }
  /** ts-morph's `Type.getBaseTypes()`, as the native view answers it. */
  getBaseTypes(): TypeView[] {
    return (this._t.getBaseTypes() ?? []).map((t) => this.wrap(t))
  }
  /** ts-morph's `Type.getTypeArguments()`, as the native view answers it. */
  getTypeArguments(): TypeView[] {
    return typeArgumentsOf(this._c, this._t).map((t) => this.wrap(t))
  }
  /** ts-morph's `Type.getAliasTypeArguments()`, as the native view answers it. */
  getAliasTypeArguments(): TypeView[] {
    return (this._t.aliasTypeArguments ?? []).map((t) => this.wrap(t))
  }
}

/** A type's properties, symbols, literal value and array element, and its basic kinds. */
class TypeMembers extends TypeCore {
  /** ts-morph's `Type.getProperties()`, as the native view answers it. */
  getProperties(): SymbolView[] {
    return this._t.getProperties().map((s) => this._c.symbol(s))
  }
  /** ts-morph's `Type.getProperty()`, as the native view answers it. */
  getProperty(nameOrFindFunction: string | ((s: SymbolView) => boolean)): SymbolView | undefined {
    const find =
      typeof nameOrFindFunction === 'string'
        ? (s: SymbolView): boolean => s.getName() === nameOrFindFunction
        : nameOrFindFunction
    return this.getProperties().find(find)
  }
  /** ts-morph's `Type.getApparentProperties()`, as the native view answers it. */
  getApparentProperties(): SymbolView[] {
    return this._t.getApparentProperties().map((s) => this._c.symbol(s))
  }
  /** ts-morph's `Type.getApparentProperty()`, as the native view answers it. */
  getApparentProperty(
    nameOrFindFunction: string | ((s: SymbolView) => boolean),
  ): SymbolView | undefined {
    const find =
      typeof nameOrFindFunction === 'string'
        ? (s: SymbolView): boolean => s.getName() === nameOrFindFunction
        : nameOrFindFunction
    return this.getApparentProperties().find(find)
  }
  /** ts-morph's `Type.getSymbol()`, as the native view answers it. */
  getSymbol(): SymbolView | undefined {
    const s = this._t.getSymbol()
    return s === undefined ? undefined : this._c.symbol(s)
  }
  /** ts-morph's `Type.getAliasSymbol()`, as the native view answers it. */
  getAliasSymbol(): SymbolView | undefined {
    const s = this._t.aliasSymbol
    return s === undefined ? undefined : this._c.symbol(s)
  }
  /** ts-morph's `Type.getLiteralValue()`, as the native view answers it. */
  getLiteralValue(): unknown {
    return member(this._t, 'value')
  }
  /** ts-morph's `Type.getArrayElementType()`, as the native view answers it. */
  getArrayElementType(): TypeView | undefined {
    return this.isArray() ? this.getTypeArguments()[0] : undefined
  }
  /** ts-morph's `Type.getArrayElementTypeOrThrow()`, as the native view answers it. */
  getArrayElementTypeOrThrow(message?: string): TypeView {
    const t = this.getArrayElementType()
    if (t === undefined)
      throw new InvalidOperationError(message ?? 'Expected to find an array element type.')
    return t
  }
  /** ts-morph's `Type.isArray()`, as the native view answers it. */
  isArray(): boolean {
    const s = this.getSymbol()
    if (s === undefined) return false
    return (
      (s.getName() === 'Array' || s.getName() === 'ReadonlyArray') &&
      this.getTypeArguments().length === 1
    )
  }
  /** ts-morph's `Type.isReadonlyArray()`, as the native view answers it. */
  isReadonlyArray(): boolean {
    const s = this.getSymbol()
    return (
      s !== undefined && s.getName() === 'ReadonlyArray' && this.getTypeArguments().length === 1
    )
  }
  /** ts-morph's `Type.isAny()`, as the native view answers it. */
  isAny(): boolean {
    return this.flag(this._c.ts.TypeFlags.Any)
  }
  /** ts-morph's `Type.isUnknown()`, as the native view answers it. */
  isUnknown(): boolean {
    return this.flag(this._c.ts.TypeFlags.Unknown)
  }
  /** ts-morph's `Type.isNever()`, as the native view answers it. */
  isNever(): boolean {
    return this.flag(this._c.ts.TypeFlags.Never)
  }
  /** ts-morph's `Type.isNull()`, as the native view answers it. */
  isNull(): boolean {
    return this.flag(this._c.ts.TypeFlags.Null)
  }
  /** ts-morph's `Type.isUndefined()`, as the native view answers it. */
  isUndefined(): boolean {
    return this.flag(this._c.ts.TypeFlags.Undefined)
  }
  /** ts-morph's `Type.isVoid()`, as the native view answers it. */
  isVoid(): boolean {
    return this.flag(this._c.ts.TypeFlags.Void)
  }
}

/** ts-morph's `Type`, over the checker's: what eess-ts's type matchers and the census read. */
export class TypeView extends TypeMembers {
  /** ts-morph's `Type.isString()`, as the native view answers it. */
  isString(): boolean {
    return this.flag(this._c.ts.TypeFlags.String)
  }
  /** ts-morph's `Type.isNumber()`, as the native view answers it. */
  isNumber(): boolean {
    return this.flag(this._c.ts.TypeFlags.Number)
  }
  /** ts-morph's `Type.isBoolean()`, as the native view answers it. */
  isBoolean(): boolean {
    return this.flag(this._c.ts.TypeFlags.Boolean)
  }
  /** ts-morph's `Type.isBigInt()`, as the native view answers it. */
  isBigInt(): boolean {
    return this.flag(this._c.ts.TypeFlags.BigInt)
  }
  /** ts-morph's `Type.isTemplateLiteral()`, as the native view answers it. */
  isTemplateLiteral(): boolean {
    return this.flag(this._c.ts.TypeFlags.TemplateLiteral)
  }
  /** ts-morph's `Type.isLiteral()`, as the native view answers it. */
  isLiteral(): boolean {
    return this._t.isLiteral() || this.isBooleanLiteral()
  }
  /** ts-morph's `Type.isBooleanLiteral()`, as the native view answers it. */
  isBooleanLiteral(): boolean {
    return this.flag(this._c.ts.TypeFlags.BooleanLiteral)
  }
  /** ts-morph's `Type.isNumberLiteral()`, as the native view answers it. */
  isNumberLiteral(): boolean {
    return this.flag(this._c.ts.TypeFlags.NumberLiteral)
  }
  /** ts-morph's `Type.isBigIntLiteral()`, as the native view answers it. */
  isBigIntLiteral(): boolean {
    return this.flag(this._c.ts.TypeFlags.BigIntLiteral)
  }
  /** ts-morph's `Type.isStringLiteral()`, as the native view answers it. */
  isStringLiteral(): boolean {
    return this._t.isStringLiteral()
  }
  /** ts-morph's `Type.isEnumLiteral()`, as the native view answers it. */
  isEnumLiteral(): boolean {
    return this.flag(this._c.ts.TypeFlags.EnumLiteral) && !this.isUnion()
  }
  /** ts-morph's `Type.isClass()`, as the native view answers it. */
  isClass(): boolean {
    return this._t.isClass()
  }
  /** ts-morph's `Type.isClassOrInterface()`, as the native view answers it. */
  isClassOrInterface(): boolean {
    return this._t.isClassOrInterface()
  }
  /** ts-morph's `Type.isInterface()`, as the native view answers it. */
  isInterface(): boolean {
    return this.objectFlag(this._c.ts.ObjectFlags.Interface)
  }
  /** ts-morph's `Type.isObject()`, as the native view answers it. */
  isObject(): boolean {
    return this.flag(this._c.ts.TypeFlags.Object)
  }
  /** ts-morph's `Type.isAnonymous()`, as the native view answers it. */
  isAnonymous(): boolean {
    return this.objectFlag(this._c.ts.ObjectFlags.Anonymous)
  }
  /** ts-morph's `Type.isTypeParameter()`, as the native view answers it. */
  isTypeParameter(): boolean {
    return this._t.isTypeParameter()
  }
  /** ts-morph's `Type.isNullable()`, as the native view answers it. */
  isNullable(): boolean {
    return this.getUnionTypes().some((t) => t.isNull() || t.isUndefined())
  }
}

/** ts-morph's `Symbol`, over the checker's: a name and its declarations, each as a view. */
export class SymbolView {
  constructor(
    private readonly _c: Checker,
    private readonly _s: tsm.Symbol,
  ) {}
  /** ts-morph's `Symbol.getName()`, as the native view answers it. */
  getName(): string {
    return this._s.getName()
  }
  /** ts-morph's `Symbol.getEscapedName()`, as the native view answers it. */
  getEscapedName(): string {
    return String(this._s.getEscapedName())
  }
  /** ts-morph's `Symbol.getFlags()`, as the native view answers it. */
  getFlags(): number {
    return this._s.getFlags()
  }
  /** ts-morph's `Symbol.hasFlags()`, as the native view answers it. */
  hasFlags(flags: number): boolean {
    return has(this._s.flags, flags)
  }
  /** ts-morph's `Symbol.isAlias()`, as the native view answers it. */
  isAlias(): boolean {
    return has(this._s.flags, this._c.ts.SymbolFlags.Alias)
  }
  /** ts-morph's `Symbol.getDeclarations()`, as the native view answers it. */
  getDeclarations(): NodeView[] {
    return (this._s.declarations ?? []).map((d) => this._c.viewOf(d, 'getDeclarations'))
  }
  /** ts-morph's `Symbol.getValueDeclaration()`, as the native view answers it. */
  getValueDeclaration(): NodeView | undefined {
    const d = this._s.valueDeclaration
    return d === undefined ? undefined : this._c.viewOf(d, 'getValueDeclaration')
  }
  /** ts-morph's `Symbol.getAliasedSymbol()`, as the native view answers it. */
  getAliasedSymbol(): SymbolView | undefined {
    if (!this.isAlias()) return undefined
    const s = this._c.checker.getAliasedSymbol(this._s)
    return this._c.symbol(s)
  }
  /** ts-morph's `Symbol.getFullyQualifiedName()`, as the native view answers it. */
  getFullyQualifiedName(): string {
    return this._c.checker.getFullyQualifiedName(this._s)
  }
}

// Registered rather than imported by `native-view.ts`, which this module imports (no cycle).
registerCheckers({
  exported: exportedDeclarations,
  build: (tsconfig, views, ownProgram) => Checker.build(tsconfig, views, ownProgram),
  workspace: (tsconfigs, views, ownProgram) => Checker.workspace(tsconfigs, views, ownProgram),
  held: (name, views, project) => Checker.held(name, views, project),
  options: (tsconfigs) => compilerOptionsOf(tsconfigs),
})
