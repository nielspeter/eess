import { ArchConfigError } from '@nielspeter/eess'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import type {
  ConstructorDeclaration,
  FunctionDeclaration,
  GetAccessorDeclaration,
  SetAccessorDeclaration,
  VariableDeclaration,
  MethodDeclaration,
  ArrowFunction,
  FunctionExpression,
  SourceFile,
  ParameterDeclaration,
  Type,
  Node,
} from 'ts-morph'
import { loadedTsMorph } from '../ts-morph-lazy.js'
import { askedOfFile, heldNodeAt } from '../native-call.js'
import { list, num, rec, str } from '../native-read.js'
import { nativeDecline } from '@nielspeter/eess/internal'

/**
 * Unified representation of a TypeScript function.
 *
 * Wraps every function `collectFunctions` collects: a FunctionDeclaration (`function foo() {}`), a
 * VariableDeclaration holding a function (`const foo = () => {}`), a class member — a method, the
 * constructor, an accessor or a property holding a function (bug 0315) — or, when asked, a function
 * value in an object literal. {@link FunctionKind} names which.
 *
 * Satisfies Named, Located, and Exportable interfaces from identity predicates.
 */
export interface ArchFunction {
  /** Function name, or undefined for anonymous functions. */
  getName(): string | undefined

  /** Source file containing this function. */
  getSourceFile(): SourceFile

  /** Whether this function is exported from its module. */
  isExported(): boolean

  /** Whether this function is declared async. */
  isAsync(): boolean

  /** Parameter declarations of this function. */
  getParameters(): ParameterDeclaration[]

  /** Return type of this function (resolved by the type checker). */
  getReturnType(): Type

  /** Function body node, for body analysis (plan 0011). */
  getBody(): Node | undefined

  /**
   * Underlying ts-morph node for violation reporting: the FunctionDeclaration, the
   * VariableDeclaration, the class member's declaration (method, constructor, accessor or property),
   * or an object-literal function itself.
   */
  getNode(): Node

  /**
   * Start line number in the source file.
   * Used for violation reporting.
   */
  getStartLineNumber(): number

  /**
   * Visibility scope of this function.
   *
   * - Standalone functions and arrow functions are always `'public'` (module-level).
   * - Class members return their actual modifier (`public`, `protected`, or `private`).
   *   A member with no explicit modifier defaults to `'public'`.
   */
  getScope(): 'public' | 'protected' | 'private'
}

/**
 * What the engine answers of a function-like node the caller holds (`functionFactsOf`, finding
 * 5630): `getName()`, `isExported()`, `isAsync()` and `getScope()` as the adapter wrapping it
 * answers them, read off the engine's answer for its file (asked once per file and its text), the
 * node found by its kind and span. A node the engine did not read is declined by name.
 */
interface FunctionFacts {
  name: string | undefined
  method: string | undefined
  exported: boolean
  async: boolean
  scope: 'public' | 'protected' | 'private'
}

/** Each answer of `functionFactsOf`, by kind and span: read once per answer. */
const functionFacts = new WeakMap<object, Map<string, FunctionFacts>>()

function factsOf(node: Node, subject: string): FunctionFacts {
  const sf = node.getSourceFile()
  const found = askedOfFile(sf, 'functionFactsOf', '')
  let at = typeof found === 'object' && found !== null ? functionFacts.get(found) : undefined
  if (at === undefined) {
    at = new Map<string, FunctionFacts>()
    for (const v of list(found)) {
      const e = rec(v)
      const scope = e['scope'] === 'protected' || e['scope'] === 'private' ? e['scope'] : 'public'
      at.set(`${String(e['kind'])}:${String(e['start'])}:${String(e['end'])}`, {
        name: str(e['name']),
        method: str(e['method']),
        exported: e['exported'] === true,
        async: e['async'] === true,
        scope,
      })
    }
    if (typeof found === 'object' && found !== null) functionFacts.set(found, at)
  }
  const key = `${node.getKindName()}:${String(node.getStart())}:${String(node.getEnd())}`
  return (
    at.get(key) ??
    nativeDecline(
      'eess-ts',
      subject,
      'rule-kind-not-ported',
      `a ${node.getKindName()} the caller's file ${sf.getFilePath()} holds at ${String(node.getStart())} that the engine did not read`,
    )
  )
}

/** {@link factsOf}, asked the first time a member asks. */
function factsWhenAsked(node: Node, subject: string): () => FunctionFacts {
  let read: FunctionFacts | undefined
  return () => (read ??= factsOf(node, subject))
}

/**
 * Wrap a callable node as an `ArchFunction`, taking its name from the caller.
 *
 * `getName` is the caller's because only the caller knows: a callback argument is anonymous, a
 * function expression may name itself, and an object-literal value is named by its property-key
 * path (each the engine's reading, `extractCallbacks`, finding 5630). `isAsync()` is the engine's
 * reading of the node (an accessor is never async).
 *
 * `isExported: false` and `getScope: 'public'` are facts about this shape
 * rather than defaults: none of these nodes is a declaration that `export` can
 * precede, and none carries an access modifier. Reading them off the node
 * would return the enclosing declaration's answer, which is a different
 * subject from the one the violation names.
 */
export function fromCallableNode(
  node:
    | ArrowFunction
    | FunctionExpression
    | MethodDeclaration
    | GetAccessorDeclaration
    | SetAccessorDeclaration,
  getName: () => string | undefined,
): ArchFunction {
  const facts = factsWhenAsked(node, 'extractCallbacks()')
  return {
    getName,
    getSourceFile: () => node.getSourceFile(),
    isExported: () => false,
    isAsync: () => facts().async,
    getParameters: () => node.getParameters(),
    getReturnType: () => node.getReturnType(),
    getBody: () => node.getBody(),
    getNode: () => node,
    getScope: () => 'public',
    getStartLineNumber: () => node.getStartLineNumber(),
  }
}

/**
 * Create an ArchFunction from a FunctionDeclaration.
 *
 * Its name, `isExported()` and `isAsync()` are the engine's reading (finding 5630).
 *
 * Its call is not recorded: an `ArchFunction` of a caller's node is never a plan's data (finding 5726).
 */
export function fromFunctionDeclaration(decl: FunctionDeclaration): ArchFunction {
  return ofDeclaration(decl, factsWhenAsked(decl, 'fromFunctionDeclaration()'), () => 'public')
}

/**
 * The `ArchFunction` of a declaration that is its own function (a function's, a method's): its
 * parameters, return type, body and line read off the node, its name, `isExported()` and
 * `isAsync()` the engine's reading (`facts`), its scope `scope`'s.
 */
function ofDeclaration(
  decl: FunctionDeclaration | MethodDeclaration,
  facts: () => FunctionFacts,
  scope: () => FunctionFacts['scope'],
): ArchFunction {
  return {
    getName: () => facts().name,
    getSourceFile: () => decl.getSourceFile(),
    isExported: () => facts().exported,
    isAsync: () => facts().async,
    getParameters: () => decl.getParameters(),
    getReturnType: () => decl.getReturnType(),
    getBody: () => decl.getBody(),
    getNode: () => decl,
    getStartLineNumber: () => decl.getStartLineNumber(),
    getScope: scope,
  }
}

/**
 * Create an ArchFunction from a VariableDeclaration whose initializer is a function — an arrow
 * function or a function expression, directly or behind parentheses, `as`, `<T>`, `satisfies` or `!`
 * (bug 0315).
 *
 * Precondition: caller must verify the initializer is one, with {@link functionValueOf}.
 *
 * Its call is not recorded: an `ArchFunction` of a caller's node is never a plan's data (finding 5726).
 */
export function fromFunctionInitializerDeclaration(decl: VariableDeclaration): ArchFunction {
  const arrow = functionValueOf(decl.getInitializer())
  if (!arrow)
    throw new ArchConfigError(
      'fromFunctionInitializerDeclaration',
      'Expected an arrow function or function expression initializer',
    )
  // Its name, `isExported()` (its statement's) and `isAsync()` (its function's) are the engine's
  // reading (finding 5630).
  const facts = factsWhenAsked(decl, 'fromFunctionInitializerDeclaration()')
  return {
    getName: () => facts().name,
    getSourceFile: () => decl.getSourceFile(),
    isExported: () => facts().exported,
    isAsync: () => facts().async,
    getParameters: () => arrow.getParameters(),
    getReturnType: () => arrow.getReturnType(),
    getBody: () => arrow.getBody(),
    getNode: () => decl,
    getStartLineNumber: () => decl.getStartLineNumber(),
    getScope: () => 'public',
  }
}

/**
 * Create an ArchFunction from a class MethodDeclaration.
 *
 * Method name is prefixed with the class name for clarity in violation messages:
 * "Space.getWebhooks" instead of just "getWebhooks". The class's name (its own, else the binding
 * that holds it, else `<anonymous>`), `isExported()` (its class's), `isAsync()` and `getScope()`
 * are the engine's reading (finding 5630).
 *
 * Its call is not recorded: an `ArchFunction` of a caller's node is never a plan's data (finding 5726).
 */
export function fromMethodDeclaration(method: MethodDeclaration): ArchFunction {
  const facts = factsWhenAsked(method, 'fromMethodDeclaration()')
  return ofDeclaration(method, facts, () => facts().scope)
}

/**
 * What an `ArchFunction` is (bug 0315): `'function'` — a function declaration, a variable holding a
 * function, or a function value in an object literal; `'method'` — of a class, or an object literal's
 * shorthand; `'constructor'`; `'getter'`; `'setter'`; or `'property'` — a class property whose value
 * is a function.
 */
export type FunctionKind = 'function' | 'method' | 'constructor' | 'getter' | 'setter' | 'property'

/**
 * The function a node holds, read through the wrappers that leave it unchanged at run time —
 * parentheses, `as`, `<T>`, `satisfies` and `!` — or `undefined` when it holds something else.
 * Which it is, is the engine's reading (`functionValuesOf`, finding 5320), asked once per file and
 * its text; the caller's own node is handed back.
 */
function functionValueOf(node: Node | undefined): ArrowFunction | FunctionExpression | undefined {
  if (node === undefined) return undefined
  const sf = node.getSourceFile()
  const text = sf.getFullText()
  const kept = valueOfNode.get(node)
  if (kept !== undefined && kept.text === text) return kept.value
  const value = functionValueRead(node, sf)
  valueOfNode.set(node, { text, value })
  return value
}

/** Each node's function value, with the text of its file it was read from (finding 5320). */
const valueOfNode = new WeakMap<
  Node,
  { text: string; value: ArrowFunction | FunctionExpression | undefined }
>()

/** {@link functionValueOf}, read off the engine's answer for the file. */
function functionValueRead(
  node: Node,
  sf: SourceFile,
): ArrowFunction | FunctionExpression | undefined {
  const found = askedOfFile(sf, 'functionValuesOf', '')
  let at = typeof found === 'object' && found !== null ? functionValues.get(found) : undefined
  if (at === undefined) {
    at = new Map<string, { kind: string; start: number; end: number }>()
    for (const v of list(found)) {
      const e = rec(v)
      at.set(`${String(e['start'])}:${String(e['end'])}`, {
        kind: str(e['kind']) ?? '',
        start: num(e['fnStart']) ?? -1,
        end: num(e['fnEnd']) ?? -1,
      })
    }
    if (typeof found === 'object' && found !== null) functionValues.set(found, at)
  }
  const value = at.get(`${String(node.getStart())}:${String(node.getEnd())}`)
  if (value === undefined) return undefined
  const held = heldNodeAt(node, value.start, value.end, [value.kind])
  return loadedTsMorph().Node.isArrowFunction(held) ||
    loadedTsMorph().Node.isFunctionExpression(held)
    ? held
    : undefined
}

/** Each answer of `functionValuesOf`, by span: read once per answer. */
const functionValues = new WeakMap<
  object,
  Map<string, { kind: string; start: number; end: number }>
>()

/**
 * Options for {@link collectFunctions} / the `functions()` entry point.
 *
 * A named declaration is collected by default — a function, a variable holding a function, and a class
 * member (bug 0315) — because each is a subject a rule is written about. An anonymous function value in
 * an object literal is opt-in (proposal 016), because collecting every inline callback would flood every
 * rule with subjects nobody named.
 */
export interface FunctionCollectionOptions {
  /**
   * Include class members (pattern 3): methods, the constructor, accessors and function-valued
   * properties. Default: `true`.
   */
  includeMethods?: boolean
  /**
   * Include object-literal function property values — arrows, function
   * expressions, and method shorthand (`{ GET: () => {} }`, `{ GET(){} }`).
   * Default: `false`. Opt-in because it widens the "named unit" default set
   * (proposal 016). Each is named by its qualified property-key path.
   */
  includeObjectLiteralFunctions?: boolean
}

/**
 * Scan a source file for functions.
 *
 * Returns ArchFunction wrappers for these *named* shapes by default:
 * 1. FunctionDeclarations — `function foo() {}`
 * 2. VariableDeclarations whose initializer is a function — `const foo = () => {}`, also behind
 *    parentheses, `as`, `<T>`, `satisfies` or `!`
 * 3. Class members, when includeMethods is true — methods (`Foo.bar`), the constructor
 *    (`Foo.constructor`), accessors (`Foo.get x`, `Foo.set x`) and function-valued properties
 *    (`Foo.handler`)
 *
 * Plus, when `includeObjectLiteralFunctions` is set (default off):
 * 4. Object-literal function property values (arrows / function expressions /
 *    method shorthand), named by their qualified property-key path.
 *
 * @param sourceFile - The source file to scan
 * @param options - {@link FunctionCollectionOptions}
 */
export function collectFunctions(
  sourceFile: SourceFile,
  options?: FunctionCollectionOptions,
): ArchFunction[] {
  return nativeCalled(
    'collectFunctions',
    '@nielspeter/eess-ts',
    nativePassed([sourceFile, options]),
    () => {
      // Which functions, their names (a namespace's path, a class's or binding's, an object literal's
      // key path), `isExported()`, `isAsync()` and `getScope()`: the engine's reading of the file
      // (finding 5320); each node is the caller's own, found by its span.
      const asked = {
        includeMethods: Boolean(options?.includeMethods ?? true),
        includeObjectLiteralFunctions: Boolean(options?.includeObjectLiteralFunctions ?? false),
      }
      const found = askedOfFile(
        sourceFile,
        'collectFunctions',
        `${String(asked.includeMethods)}:${String(asked.includeObjectLiteralFunctions)}`,
        [asked],
      )
      return list(found).map((f) => collectedFunction(sourceFile, rec(f)))
    },
  )
}

/** The kinds of node that carry a function's parameters, return type and body. */
type FunctionLike =
  | FunctionDeclaration
  | MethodDeclaration
  | ConstructorDeclaration
  | GetAccessorDeclaration
  | SetAccessorDeclaration
  | ArrowFunction
  | FunctionExpression

function isFunctionLike(node: Node | undefined): node is FunctionLike {
  return (
    loadedTsMorph().Node.isFunctionDeclaration(node) ||
    loadedTsMorph().Node.isMethodDeclaration(node) ||
    loadedTsMorph().Node.isConstructorDeclaration(node) ||
    loadedTsMorph().Node.isGetAccessorDeclaration(node) ||
    loadedTsMorph().Node.isSetAccessorDeclaration(node) ||
    loadedTsMorph().Node.isArrowFunction(node) ||
    loadedTsMorph().Node.isFunctionExpression(node)
  )
}

/** A function the engine collected: the node `getNode()` names and its function-like node. */
function collectedFunction(sourceFile: SourceFile, f: Record<string, unknown>): ArchFunction {
  const at = rec(f['at'])
  const fnAt = rec(f['fn'])
  const kinds = (v: unknown): string[] => list(v).filter((k): k is string => typeof k === 'string')
  const lost = (what: string): never =>
    nativeDecline(
      'eess-ts',
      'collectFunctions()',
      'rule-kind-not-ported',
      `${what} the engine collected that the caller's file ${sourceFile.getFilePath()} does not hold`,
    )
  const node =
    heldNodeAt(sourceFile, num(at['start']) ?? -1, num(at['end']) ?? -1, kinds(at['kinds'])) ??
    lost(`a function at ${String(at['start'])}`)
  const like = kinds(fnAt['kinds'])
  const body = fnAt['body']
  let fn: Node | undefined
  if (body === null || body === undefined) fn = like.includes(node.getKindName()) ? node : undefined
  else {
    const b = rec(body)
    fn = heldNodeAt(sourceFile, num(b['start']) ?? -1, num(b['end']) ?? -1, [])?.getParent()
    while (fn !== undefined && !like.includes(fn.getKindName())) fn = fn.getParent()
  }
  const callable = isFunctionLike(fn)
    ? fn
    : lost(`the function-like node of a function at ${String(at['start'])}`)
  const name = str(f['name'])
  const exported = f['exported'] === true
  const isAsync = f['async'] === true
  const scope = f['scope'] === 'protected' || f['scope'] === 'private' ? f['scope'] : 'public'
  return {
    getName: () => name,
    getSourceFile: () => node.getSourceFile(),
    isExported: () => exported,
    isAsync: () => isAsync,
    getParameters: () => callable.getParameters(),
    getReturnType: () => callable.getReturnType(),
    getBody: () => callable.getBody(),
    getNode: () => node,
    getStartLineNumber: () => node.getStartLineNumber(),
    getScope: () => scope,
  }
}
