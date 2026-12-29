// JSDoc comments made from its grammar, for `ts-comments.mjs make`: each tag with each kind of type, and
// with every form of name and of trailing text in turn, types nested in types. The comments that are
// installed hold what somebody happened to write: none of 65,186 has a function type whose first parameter
// is a function type, which was read wrongly in silence (bug 1140). Much of what is made here TypeScript
// reads with an error, and what its recovery makes of it is what is compared.
//
// The same count and seed make the same comments. The first 2,000 hold every tag with every kind of type.

/** @returns {(n: number) => number} a whole number below `n`, the same row for the same seed */
function row(seed) {
  let s = seed >>> 0
  return (n) => {
    s = (Math.imul(s, 1103515245) + 12345) >>> 0
    return (s >>> 8) % n
  }
}

const NAMES = ['a', 'b', 'c1', 'of', 'type', 'is', 'get', 'readonly', 'new', 'default', '$x', 'infer', 'asserts', 'this']
const REFERENCES = ['A', 'B', 'Foo', 'Object', 'Promise', 'Function', 'Array', 'NS.Foo', 'NS.In.C', 'event', 'external']
const WORDS = [
  'string', 'number', 'boolean', 'any', 'unknown', 'never', 'void', 'null', 'undefined', 'object', 'symbol', 'bigint', 'this',
  'true', "'a'", '"b c"', '1', '-1', '10n', '-2n', '1.5e3', '`t`', '*', '?', 'function', 'unique symbol', 'module:foo/bar', 'Foo~bar',
]
/** What stands where a tag's name does, whatever the tag takes. */
const NAMED = [
  '', 'a', '[a]', '[a=1]', '[ a = "x y" ]', '[a=[1, 2]]', '[a={ b: 1 }]', '[a=(b) => c]', '[a', '[a=1', '[a b]', 'a.b', 'a.b.c', 'a[]', 'a[].b',
  '`a`', '[`a`]', '`a', 'a-b', '...a', '#a', 'a#b', '"a"', '1', '.a', 'a.', 'a,', 'a, b', 'const a', 'static a', 'class', '- a', '* a', '{B} a', '(a)', '=a', '@a',
]
/** What stands after it. */
const AFTER = [
  '', 'the words', '- the words', 'the {@link w} words', '{@link a.b|c}', '{@linkcode a#b} {@link}', '\n * the words', '\n *\n * more {@link w}\n *   indented',
  '`code @x` end', 'a@b.c', '* * x', '{not closed', '<https://a.b/c>', '\\@esc', '@deprecated', '\n@sameline', '@', '// words', "it's", '```\n * @x\n * ```',
]
const TAGS = [
  'param', 'arg', 'argument', 'property', 'prop', 'returns', 'return', 'type', 'typedef', 'callback', 'overload', 'this', 'enum', 'template', 'extends',
  'augments', 'implements', 'satisfies', 'see', 'throws', 'exception', 'author', 'import', 'class', 'constructor', 'public', 'private', 'protected', 'readonly',
  'override', 'deprecated', 'since', 'default', 'link', 'x-y', '',
]

/** The makers of comments, all of one seed. */
function grammar(seed) {
  const r = row(seed)
  const of = (all) => all[r(all.length)]
  const maybe = (text) => (r(3) === 0 ? text : '')
  const upTo = (n, make, between = ', ') => Array.from({ length: r(n + 1) }, make).join(between)
  const some = (n, make, between = ', ') => Array.from({ length: 1 + r(n) }, make).join(between)
  const space = () => (r(12) === 0 ? '\n * ' : ' ')
  const name = () => of(NAMES)
  const parameters = (d) => upTo(3, () => `${maybe('...')}${name()}${maybe('?')}${r(4) ? `: ${type(d)}` : ''}`)
  const typeParameters = (d) =>
    `<${some(2, () => `${maybe('const ')}${of(['T', 'U', 'V'])}${maybe(` extends ${type(d)}`)}${maybe(` = ${type(d)}`)}`)}>`
  const member = (d) =>
    of([
      () => `${maybe('readonly ')}${of([name(), "'q r'", '3', '[Symbol.iterator]'])}${maybe('?')}${r(5) ? `: ${type(d)}` : ''}`,
      () => `${name()}${maybe('<K>')}(${parameters(d)})${maybe(`: ${type(d)}`)}`,
      () => `[k: string]: ${type(d)}`,
      () => `(${parameters(d)}): ${type(d)}`,
      () => `new (${parameters(d)}): ${type(d)}`,
      () => `${of(['get', 'set'])} ${name()}(${maybe('v')})${maybe(`: ${type(d)}`)}`,
    ])()
  /** Each kind of type there is, of types nested `d` deep. */
  const KINDS = [
    () => of(REFERENCES),
    () => of(WORDS),
    (d) => `${type(d)}${space()}|${space()}${type(d)}`,
    (d) => `${type(d)} & ${type(d)}`,
    (d) => `${of(['|', '&'])} ${type(d)} | ${type(d)}`,
    (d) => `(${type(d)})`,
    (d) => `${type(d)}[]`,
    (d) => `(${type(d)})[]`,
    (d) => `${type(d)}[${type(d)}]`,
    (d) => `?${type(d)}`,
    (d) => `!${type(d)}`,
    (d) => `${type(d)}?`,
    (d) => `${type(d)}!`,
    (d) => `${of(REFERENCES)}<${some(3, () => type(d))}>`,
    (d) => `${of(REFERENCES)}.<${some(2, () => type(d))}>`,
    (d) => `function(${upTo(3, () => `${maybe('...')}${type(d)}${maybe('=')}`)})${maybe(`: ${type(d)}`)}`,
    (d) => `function(${of(['this', 'new'])}${maybe(':')} ${type(d)}${maybe(`, ${type(d)}`)})${maybe(`: ${type(d)}`)}`,
    (d) => `(${parameters(d)}) => ${type(d)}`,
    (d) => `${typeParameters(d)}(${parameters(d)}) => ${type(d)}`,
    (d) => `${maybe('abstract ')}new (${parameters(d)}) => ${type(d)}`,
    (d) => `(${name()}) => ${name()} is ${type(d)}`,
    (d) => `(a) => asserts a${maybe(` is ${type(d)}`)}`,
    (d) => `{${space()}${upTo(3, () => member(d), of([', ', '; ', '\n * ']))}${space()}}`,
    (d) => `{ ${maybe('readonly ')}[K in ${type(d)}${maybe(` as ${type(d)}`)}]${of(['', '?', '-?', '+?'])}: ${type(d)} }`,
    (d) => `[${upTo(3, () => `${maybe('...')}${type(d)}${maybe('?')}`)}]`,
    (d) => `[${some(2, () => `${maybe('...')}${name()}${maybe('?')}: ${type(d)}`)}]`,
    (d) => `${of(['readonly', 'keyof', 'unique'])} ${type(d)}`,
    () => `typeof ${of(['a', 'a.b', 'a.b<C>', "import('x')"])}`,
    (d) => `import('./x')${maybe('.B')}${maybe(`.C<${type(d)}>`)}`,
    (d) => `${type(d)} extends ${maybe('infer U extends ')}${type(d)} ? ${type(d)} : ${type(d)}`,
    (d) => `\`a\${${type(d)}}b\${${type(d)}}\``,
  ]
  const type = (d) => (d <= 0 || r(4) === 0 ? KINDS[r(2)](0) : of(KINDS)(d - 1))
  /** Where a tag's type stands: a whole type of the kind, in braces or not, whole or with something missing. */
  const typed = (kind) => {
    const whole = KINDS[kind](1 + r(2))
    const said = of([whole, whole, whole, `${whole}=`, `...${whole}`, `${name()} is ${whole}`, `asserts ${name()} is ${whole}`])
    return of([
      `{${said}}`, `{${said}}`, `{${said}}`, `{${said}}`, `{${said}}`, `{${space()}${said}${space()}}`, said, `{${said}`, `${said}}`, `{{${said}}}`, '{}', '',
    ])
  }
  const tag = (word, kind) => {
    const rest = [typed(kind), of(NAMED), of(AFTER)]
    if (r(8) === 0) rest.splice(0, 2, rest[1], rest[0])
    return `@${word} ${rest.filter((part) => part !== '').join(' ')}`
  }
  /** The tags that hold others, and those with a syntax of their own. */
  const held = (kind) =>
    of([
      () => `@template ${maybe(typed(kind))} ${some(3, () => of(['T', 'U', '[V=string]', `[W=${type(1)}]`, 'const X', 'in Y', '']))} ${of(AFTER)}`,
      () => `@${of(['extends', 'implements'])} {${of(REFERENCES)}<${some(2, () => type(2))}>${maybe('}')} ${of(AFTER)}`,
      () => `@${of(['callback C', 'overload'])} ${of(AFTER)}\n * @param ${typed(kind)} ${of(NAMED)}\n * ${maybe('@this {A}\n * ')}${maybe('@template T\n * ')}@returns ${typed(kind)} ${of(AFTER)}`,
      () =>
        `@${of(['typedef {Object} N', 'typedef N', 'typedef {object[]}', 'param {Object} a', 'property {Object} a'])} ${of(AFTER)}\n * ${some(3, () => `@${of(['property', 'prop', 'param', 'type'])} ${typed(kind)} ${of(['a', 'a.b', 'a.b.c', '[a.d]', 'e'])}`, '\n * ')}`,
      () => `@import ${of(['A', '{ A }', '{ A as B, type C }', '* as N', 'A, { B }', 'type A', '{ "a b" as C }', '{ A, }', 'the words'])} ${of(["from './a.js'", "from './a.js' with { type: 'json' }", "'./a.js'", 'from a', ''])} ${of(AFTER)}`,
    ])()
  return { r, tag, held, some, kinds: KINDS.length }
}

/** `count` different comments, each `{ at, comment }` as `ts-comments.mjs collect` writes them. */
export function made(count, seed) {
  const { r, tag, held, kinds } = grammar(seed)
  const seen = new Map()
  for (let i = 0; seen.size < count; i++) {
    const [word, kind] = [TAGS[i % TAGS.length], Math.floor(i / TAGS.length) % kinds]
    const tags = [r(4) === 0 ? held(kind) : tag(word, kind)]
    while (r(3) === 0) tags.push(r(2) === 0 ? held(r(kinds)) : tag(TAGS[r(TAGS.length)], r(kinds)))
    const text = `${r(4) === 0 ? 'The words.\n *\n * ' : ''}${tags.join('\n * ')}`
    const comment = r(5) === 0 ? `/** ${text} */` : `/**\n * ${text}\n */`
    if (comment.indexOf('*/') === comment.length - 2 && comment.length < 4_000 && !seen.has(comment)) seen.set(comment, `made ${i}`)
  }
  return [...seen].map(([comment, at]) => ({ at, comment }))
}
