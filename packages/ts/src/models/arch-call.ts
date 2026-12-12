import type { CallExpression, SourceFile, Node, Node as NodeUtils } from 'ts-morph'
import { nativeDecline } from '@nielspeter/eess/internal'
import { loadedTsMorph } from '../ts-morph-lazy.js'
import {
  askedOfFile,
  askedOfProjectFile,
  heldNodesOf,
  placeFor,
  placesIn,
  type WidthOf,
} from '../native-call.js'
import { list, rec, str } from '../native-read.js'

/**
 * Options for {@link ArchCall.getName}.
 *
 * Both fields are opt-in. With no options, `getName()` returns the bare
 * `${object}.${method}` form (e.g. `app.post`) — the predicate-visible
 * identity.
 */
interface GetNameOptions {
  /**
   * Index of an argument whose source text should be folded into the
   * returned name. When the indexed argument is a `StringLiteral` or
   * `NoSubstitutionTemplateLiteral`, the returned name becomes
   * `` `${callee}(${arg.getText()})` ``. Otherwise the bare name is
   * returned unchanged (graceful degrade — see plan 0057 edge cases).
   */
  readonly withArgument?: number

  /**
   * When `true` and `withArgument` produced an enriched name, elide
   * the middle of a literal whose `getText()` exceeds 80 characters
   * with `…`. Uses `slice(0, 38) + '…' + slice(-38)` so the resulting
   * literal portion is exactly 77 characters.
   *
   * Used at violation-message sites to keep CI output scannable.
   * The element field passes `elide: false` (the default) so exclusion
   * patterns key on stable, verbatim identities.
   */
  readonly elide?: boolean
}

/**
 * Unified representation of a call expression in the project.
 *
 * Wraps a ts-morph CallExpression with precomputed fields for
 * efficient predicate evaluation.
 *
 * Satisfies Named and Located interfaces from identity predicates.
 * Does NOT satisfy Exportable --- call expressions cannot are exported.
 */
export interface ArchCall {
  /**
   * Full expression text, e.g. "app.get", "router.post", "db.query".
   *
   * With `options.withArgument` set, folds the indexed argument's raw
   * source text into the name when it's a `StringLiteral` or
   * `NoSubstitutionTemplateLiteral`. See {@link GetNameOptions}.
   *
   * Identity predicates (`haveNameMatching`, etc.) call this with no
   * arguments and see the bare name — argument enrichment is an
   * identity/exclusion concern, not a filtering concern. To filter by
   * argument value, use `withStringArg(i, glob)` or
   * `withArgMatching(i, pattern)`.
   */
  getName(options?: GetNameOptions): string | undefined

  /** Source file containing this call expression. */
  getSourceFile(): SourceFile

  /** The object the method is called on, or undefined for bare calls. */
  getObjectName(): string | undefined

  /** The method name, or the function name for bare calls. */
  getMethodName(): string | undefined

  /** The arguments to the call expression. */
  getArguments(): Node[]

  /** Underlying ts-morph CallExpression node. */
  getNode(): CallExpression

  /** Start line number in the source file. */
  getStartLineNumber(): number
}

/**
 * What the engine answers of a call (finding 5630): `getObjectName()` (`null` for none),
 * `getMethodName()`, and for each argument what `getName({ withArgument })` folds in, as written
 * and elided, or `null` where it is not a plain string (a `StringLiteral` or a
 * `NoSubstitutionTemplateLiteral`).
 */
interface CallFacts {
  object: string | undefined
  method: string | undefined
  args: ReadonlyArray<readonly [string, string] | undefined>
}

/** A call's facts as the engine answers them with a rule's view (`CallFact::handed`): `{object, method, args}`. */
function callFactsOf(v: unknown): CallFacts {
  const e = rec(v)
  return { object: str(e['object']), method: str(e['method']), args: list(e['args']).map(foldedOf) }
}

/** What `getName({ withArgument })` folds in of an argument: `[written, elided]`, a text that is both, or none. */
function foldedOf(a: unknown): readonly [string, string] | undefined {
  if (typeof a === 'string') return [a, a]
  const pair = list(a)
  const raw = str(pair[0])
  const elided = str(pair[1])
  if (raw === undefined || elided === undefined) return undefined
  return [raw, elided]
}

/**
 * The calls of a file as `collectCallsOfFiles` answers them (finding 5725): one flat list, each
 * call `start, end, object, method, n` and its `n` arguments ({@link foldedOf}).
 */
const callWidth: WidthOf = (answer, at) => {
  const n = answer[at + 4]
  return typeof n === 'number' && Number.isInteger(n) && n >= 0 ? 5 + n : 0
}

/** The facts of the call at `at` of a file's flat list of calls. */
function callFactsAt(answer: readonly unknown[], at: number): CallFacts {
  const args: Array<readonly [string, string] | undefined> = []
  for (let k = 0, n = callWidth(answer, at) - 5; k < n; k++) args.push(foldedOf(answer[at + 5 + k]))
  return { object: str(answer[at + 2]), method: str(answer[at + 3]), args }
}

/**
 * The caller's call expression wrapped as an `ArchCall`, in what the engine answered of it
 * (`facts`, read when first asked): its object and method names and the arguments
 * `getName({ withArgument })` folds in. `fromCallExpression`, `collectCalls` and a rule's view of
 * a call all wrap a node this way; nothing is read off the node in JavaScript (finding 5630).
 */
export function archCallOf(expr: CallExpression, facts: () => unknown): ArchCall {
  return archCallRead(expr, () => callFactsOf(facts()))
}

/**
 * The places of the calls of a flat list as `collectCallsOfFiles` answers them (finding 5725), as a
 * call back hands the calls of a project the caller holds by file (finding 5767).
 */
export function callPlacesOf(flat: readonly unknown[]): number[] {
  return placesIn(flat, callWidth)
}

/** The caller's call expression wrapped as an `ArchCall` in the facts of the call at `at` of a flat list ({@link callPlacesOf}). */
export function archCallAt(expr: CallExpression, flat: readonly unknown[], at: number): ArchCall {
  return archCallRead(expr, () => callFactsAt(flat, at))
}

/** {@link archCallOf}, its facts read by `facts` when first asked. */
function archCallRead(expr: CallExpression, facts: () => CallFacts): ArchCall {
  let read: CallFacts | undefined
  const known = (): CallFacts => (read ??= facts())
  const fullName = (): string | undefined => {
    const { object, method } = known()
    return object !== undefined ? `${object}.${String(method)}` : method
  }
  return {
    getName: (options?: GetNameOptions): string | undefined => {
      if (options?.withArgument === undefined) return fullName()
      const folded = known().args[options.withArgument]
      if (folded === undefined) return fullName()
      return `${String(fullName())}(${options.elide === true ? folded[1] : folded[0]})`
    },
    getSourceFile: () => expr.getSourceFile(),
    getObjectName: () => known().object,
    getMethodName: () => known().method,
    getArguments: () => expr.getArguments(),
    getNode: () => expr,
    getStartLineNumber: () => expr.getStartLineNumber(),
  }
}

/**
 * The engine's answer for the calls of `sourceFile`, one flat list ({@link callWidth},
 * `collectCallsOfFiles`), kept per file and text: asked with the caller's project's next files
 * (finding 5705); a file the engine did not read so is asked alone (`collectCalls`), its entries
 * laid out the same.
 */
function callsOfFile(sourceFile: SourceFile): unknown[] {
  const batched = askedOfProjectFile(sourceFile, 'collectCallsOfFiles')
  if (Array.isArray(batched)) return batched
  return list(askedOfFile(sourceFile, 'collectCalls', '')).flatMap((v) => {
    const e = rec(v)
    const args = list(e['args'])
    return [e['start'], e['end'], e['object'], e['method'], args.length, ...args]
  })
}

/**
 * Create an ArchCall from a CallExpression.
 *
 * For `app.get(...)`, objectName is "app" and methodName is "get".
 * For `handleError(...)`, objectName is undefined and methodName is "handleError".
 * Both are the engine's reading of the call's file, asked once per file and its text, the call
 * found by its span (finding 5630). Its call is not recorded: an `ArchCall` is never a plan's
 * data, as `collectCalls()`' are not, and recording each cost a quarter of a pass (finding 5705).
 */
export function fromCallExpression(expr: CallExpression): ArchCall {
  return archCallRead(expr, () => {
    const calls = callsOfFile(expr.getSourceFile())
    const at = placeFor(calls, expr, callWidth)
    if (at !== undefined) return callFactsAt(calls, at)
    return nativeDecline(
      'eess-ts',
      'fromCallExpression()',
      'rule-kind-not-ported',
      `a call the caller's file ${expr.getSourceFile().getFilePath()} holds at ${String(expr.getStart())}:${String(expr.getEnd())} that the engine did not read`,
    )
  })
}

/**
 * Scan a source file for all call expressions.
 *
 * Walks all descendants of kind CallExpression. This includes
 * nested calls (e.g., calls inside callbacks), which is intentional ---
 * users filter with predicates to select the calls they care about.
 *
 * Which calls, and what each is, is the engine's reading of the file (findings 5320, 5630); each
 * node is the caller's own, found by its span.
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function collectCalls(sourceFile: SourceFile): ArchCall[] {
  const answered = callsOfFile(sourceFile)
  const held =
    answered.length === 0
      ? new Map<string, NodeUtils>()
      : heldNodesOf(sourceFile, [loadedTsMorph().SyntaxKind.CallExpression])
  return placesIn(answered, callWidth).map((at) => {
    const found = held.get(`${String(answered[at])}:${String(answered[at + 1])}`)
    const call = loadedTsMorph().Node.isCallExpression(found)
      ? found
      : nativeDecline(
          'eess-ts',
          'collectCalls()',
          'rule-kind-not-ported',
          `a call the engine found that the caller's file ${sourceFile.getFilePath()} does not hold (at ${String(answered[at])})`,
        )
    return archCallRead(call, () => callFactsAt(answered, at))
  })
}
