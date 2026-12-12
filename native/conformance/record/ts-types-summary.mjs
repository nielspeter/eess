// What the ts-view type cases read of a type and a symbol (decision 4344), shared by the recorder
// (record/ts-view.mjs --types, over ts-morph) and the replay (replay/ts-view-types.mjs, over the
// host's view objects and its TypeScript checker), so both ask the same methods the same way.

/** A node outside the files a view was made of: ts-morph's lies in no recorded file; the host's
 * checker asks the engine for its file (`ViewWanted`), which the replay answers as outside too. */
const OUTSIDE = Symbol('outside')
function outside(f) {
  try {
    return f()
  } catch (error) {
    if (error?.constructor?.name === 'ViewWanted') return OUTSIDE
    throw error
  }
}

/** The type answers recorded, by key: each a ts-morph `Type` method with no argument. */
const TYPE_FLAGS = [
  'isUnion',
  'isIntersection',
  'isString',
  'isNumber',
  'isBoolean',
  'isStringLiteral',
  'isNumberLiteral',
  'isBooleanLiteral',
  'isLiteral',
  'isEnumLiteral',
  'isTemplateLiteral',
  'isArray',
  'isReadonlyArray',
  'isNull',
  'isUndefined',
  'isVoid',
  'isNever',
  'isAny',
  'isUnknown',
  'isClass',
  'isClassOrInterface',
  'isInterface',
  'isObject',
  'isAnonymous',
  'isTypeParameter',
  'isNullable',
  'isBigInt',
  'isBigIntLiteral',
  'isUnionOrIntersection',
]

/** A type as the summary records it (`Type` methods by name): what eess-ts's matchers and the census read. */
export function typeSummary(t, norm) {
  const texts = (list) => list.map((x) => norm(x.getText()))
  const tryIt = (f) => {
    try {
      return f()
    } catch {
      return { throws: true }
    }
  }
  const literal = t.getLiteralValue()
  return {
    text: norm(t.getText()),
    flags: TYPE_FLAGS.map((m) => (t[m]() ? '1' : '0')).join(''),
    nonNullable: norm(t.getNonNullableType().getText()),
    union: texts(t.getUnionTypes()),
    intersection: texts(t.getIntersectionTypes()),
    properties: t.getProperties().map((p) => p.getName()),
    literal:
      literal === undefined
        ? null
        : typeof literal === 'object'
          ? { big: `${literal.negative ? '-' : ''}${literal.base10Value}` }
          : literal,
    symbol: norm(t.getSymbol()?.getName() ?? '') || null,
    alias: norm(t.getAliasSymbol()?.getName() ?? '') || null,
    typeArguments: tryIt(() => texts(t.getTypeArguments())),
    arrayElement: tryIt(() => {
      const e = t.getArrayElementType()
      return e === undefined ? null : norm(e.getText())
    }),
    baseTypes: texts(t.getBaseTypes()),
    hasFind: t.getProperty('findIdBySpaceUuidAndHandle') !== undefined,
  }
}

/** A symbol as the summary records it; a declaration as `[file, node]`, or the answer `{outside}` when one lies outside the project's files. */
export function symbolSummary(s, place, norm) {
  const decls = outside(() => s.getDeclarations().map(place))
  const value = outside(() => s.getValueDeclaration() ?? null)
  return {
    name: norm(s.getName()),
    escaped: norm(String(s.getEscapedName())),
    flags: s.getFlags(),
    alias: s.isAlias(),
    aliased: norm(s.getAliasedSymbol()?.getName() ?? '') || null,
    fullyQualified: norm(s.getFullyQualifiedName()),
    declarations: decls === OUTSIDE || decls.some((d) => d === null) ? { outside: true } : decls,
    value: value === OUTSIDE ? { outside: true } : value === null ? null : (place(value) ?? { outside: true }),
  }
}

/** The kinds `getBaseClass()` and `getReturnType()` are asked of (ts-morph's). */
export const CLASS_KINDS = new Set(['ClassDeclaration', 'ClassExpression'])
export const RETURN_KINDS = new Set([
  'FunctionDeclaration',
  'FunctionExpression',
  'ArrowFunction',
  'MethodDeclaration',
  'MethodSignature',
  'Constructor',
  'GetAccessor',
  'SetAccessor',
  'CallSignature',
  'ConstructSignature',
  'IndexSignature',
  'FunctionType',
  'ConstructorType',
  'CallExpression',
])

/** The keys a node of the view's own forms is asked: every node but tokens, lists, JSDoc and trivia. */
export function formKeys(kind) {
  if (kind === 'SyntaxList' || kind.endsWith('Token') || kind.endsWith('Keyword') || kind.startsWith('JSDoc') || kind.endsWith('Trivia')) return null
  return ['t', 's', ...(CLASS_KINDS.has(kind) ? ['b'] : []), ...(RETURN_KINDS.has(kind) ? ['r'] : [])]
}

/** The keys a project's node is asked in a census recording: what the first adopter's functions read of it. */
export function censusKeys(kind) {
  if (kind === 'Identifier') return ['s']
  if (kind === 'Parameter' || kind === 'PropertyDeclaration') return ['t']
  if (CLASS_KINDS.has(kind)) return ['b']
  if (RETURN_KINDS.has(kind) && kind !== 'CallExpression') return ['r']
  return null
}

/**
 * Per node of each file, the answers to the keys `keysOf(f, i, kind)` names (`null`: none, the
 * node recorded as 0): `t` getType(), `s` getSymbol(), `b` getBaseClass(), `r` getReturnType().
 */
export function typeAnswers(files, place, summary, keysOf) {
  const answer = (f) => {
    try {
      return f()
    } catch (error) {
      return error?.name === 'EessViewError' ? { refused: String(error.message) } : { throws: true }
    }
  }
  const ask = {
    t: (n) => summary.type(n.getType()),
    s: (n) => {
      const s = n.getSymbol()
      return s === undefined ? null : summary.symbol(s)
    },
    b: (n) => {
      const b = outside(() => n.getBaseClass() ?? null)
      return b === OUTSIDE ? { outside: true } : b === null ? null : (place(b) ?? { outside: true })
    },
    r: (n) => summary.type(n.getReturnType()),
  }
  return files.map((nodes, f) =>
    nodes.map((n, i) => {
      const keys = keysOf(f, i, n.getKindName())
      if (keys === null) return 0
      return Object.fromEntries(keys.map((k) => [k, answer(() => ask[k](n))]))
    }),
  )
}
