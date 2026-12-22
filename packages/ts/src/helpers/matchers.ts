import { describedAs, matchedBy, triviaOf, recordedAs } from '../core/recorded.js'
import { matcherNumbers } from '../native-view.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import type { Node, SyntaxKind } from 'ts-morph'

/**
 * A matcher that tests whether a ts-morph AST node matches a specific pattern.
 *
 * Matchers are created by helper functions (call, access, newExpr, expression)
 * and consumed by body analysis conditions (contain, notContain, useInsteadOf).
 */
export interface ExpressionMatcher {
  /** Human-readable description for violation messages */
  readonly description: string

  /**
   * The SyntaxKind(s) this matcher targets.
   * Used to narrow the AST traversal — only nodes of these kinds are tested.
   * If undefined, all descendant nodes are tested (used by expression()).
   */
  readonly syntaxKinds?: SyntaxKind[]

  /**
   * Test whether a single AST node matches this pattern.
   *
   * Precondition: the node's kind is one of `syntaxKinds` (if specified).
   * The condition layer enforces this — matchers can assume the kind is correct.
   */
  matches(node: Node): boolean

  /**
   * Every position at which this matcher's pattern matches a comment attached
   * to `node`. Absent for an ordinary matcher, where the node *is* the match.
   *
   * **Presence of this method is what makes a matcher a trivia matcher.** It
   * was two members — a `matchesTrivia: true` flag beside a single-position
   * accessor — and that admitted four states of which two were silently wrong:
   * the flag without the accessor reported every node at its own line, and the
   * accessor without the flag reproduced the original bug. Both were measured.
   * One member cannot disagree with itself.
   *
   * **Every** position, not the first. A node routinely carries several
   * matching comments — four stacked `// TODO` lines lead one statement — and
   * the unit of a comment finding is the **comment**. Returning one collapsed
   * them, which left `noStubComments()` reporting a single finding for four
   * stubs: a ratchet hole exactly where agent-written stubs accumulate, in the
   * rule `agentGuardrails` ships to catch them.
   *
   * Must be **pure and stable for a node**: the traversal calls it to
   * enumerate and deduplicate matches, and the conditions layer calls it again
   * to name the line, across a layer boundary, and the two must agree.
   */
  matchedTriviaPositions?(node: Node): readonly number[]
}

/** An expression matcher the engine applies: `name` is the function that made it. */
function recordedMatcher(
  name: string,
  from?: string,
  args?: ArrayLike<unknown>,
): ExpressionMatcher {
  const token: ExpressionMatcher = {
    get description(): string {
      return describedAs(name, token, 'matches').description
    },
    get syntaxKinds(): SyntaxKind[] | undefined {
      const kinds = describedAs(name, token, 'matches').kinds
      return kinds === undefined ? undefined : matcherNumbers(kinds)
    },
    matches: (node): boolean => matchedBy(name, token, node),
  }
  return recordedAs(token, name, from, args)
}

/**
 * A comment matcher: its `matchedTriviaPositions` marks it as one (eess-ts's traversal reads its
 * presence), and answers where the node's comments that hold start (finding 5211).
 */
function recordedTriviaMatcher(
  name: string,
  from?: string,
  args?: ArrayLike<unknown>,
): ExpressionMatcher {
  const token = recordedMatcher(name, from, args)
  token.matchedTriviaPositions = (node): readonly number[] => triviaOf(name, token, node)
  return token
}

/**
 * Match a CallExpression by function/method name.
 *
 * Matches against `CallExpression.getExpression().getText()` after
 * normalizing optional chaining.
 *
 * @param _nameOrRegex - Exact name (e.g. 'parseInt', 'this.normalizeCount')
 *                      or regex for flexible matching.
 *
 *
 *
 * @example
 * call('parseInt')                    // matches parseInt(x)
 * call('this.normalizeCount')         // matches this.normalizeCount(x) AND this?.normalizeCount(x)
 * call(/^console\./)                  // matches console.log, console.warn, etc.
 */
export function call(_nameOrRegex: string | RegExp): ExpressionMatcher {
  return nativeCalled('call', '@nielspeter/eess-ts', nativePassed([_nameOrRegex]), () => {
    return recordedMatcher('call', '@nielspeter/eess-ts', nativePassed([_nameOrRegex]))
  })
}

/**
 * Match a PropertyAccessExpression by the dotted chain.
 *
 * Matches against `PropertyAccessExpression.getText()` after normalizing
 * optional chaining. Useful for detecting direct property access patterns
 * like `process.env`, `this.db`, `window.location`.
 *
 * @param _chain - Exact dotted chain (e.g. 'process.env') or regex.
 *
 *
 *
 * @example
 * access('process.env')               // matches process.env.FOO (the inner access)
 * access(/^this\.db/)                 // matches this.db, this.db.query, etc.
 */
export function access(_chain: string | RegExp): ExpressionMatcher {
  return nativeCalled('access', '@nielspeter/eess-ts', nativePassed([_chain]), () => {
    return recordedMatcher('access', '@nielspeter/eess-ts', nativePassed([_chain]))
  })
}

/**
 * Match a NewExpression by constructor name.
 *
 * Matches against `NewExpression.getExpression().getText()`.
 * The PoC confirmed this correctly distinguishes 'Error' from 'DomainError'.
 *
 * @param _nameOrRegex - Exact constructor name or regex.
 *
 *
 *
 * @example
 * newExpr('Error')                    // matches new Error(...) but NOT new DomainError(...)
 * newExpr('DomainError')              // matches new DomainError(...)
 * newExpr(/Error$/)                   // matches new Error, new DomainError, new TypeError, etc.
 */
export function newExpr(_nameOrRegex: string | RegExp): ExpressionMatcher {
  return nativeCalled('newExpr', '@nielspeter/eess-ts', nativePassed([_nameOrRegex]), () => {
    return recordedMatcher('newExpr', '@nielspeter/eess-ts', nativePassed([_nameOrRegex]))
  })
}

/**
 * Escape hatch: match any node whose getText() contains or matches the given pattern.
 *
 * This is intentionally broad and should be used sparingly. It walks ALL
 * descendant nodes and checks getText() against the pattern. A runtime
 * console.warn is emitted the first time expression() is used, encouraging
 * users to prefer call/access/newExpr where possible.
 *
 * @param _textOrRegex - Substring to search for (string) or regex pattern.
 *
 *
 *
 * @example
 * expression('eval')                  // matches any node containing 'eval'
 * expression(/document\.write/)       // matches document.write calls
 */
export function expression(_textOrRegex: string | RegExp): ExpressionMatcher {
  return nativeCalled('expression', '@nielspeter/eess-ts', nativePassed([_textOrRegex]), () => {
    return recordedMatcher('expression', '@nielspeter/eess-ts', nativePassed([_textOrRegex]))
  })
}

export function property(
  _name: string | RegExp,
  _value?: boolean | number | string | RegExp,
): ExpressionMatcher {
  return nativeCalled('property', '@nielspeter/eess-ts', nativePassed([_name, _value]), () => {
    return recordedMatcher('property', '@nielspeter/eess-ts', nativePassed([_name, _value]))
  })
}

/**
 * Default stub/deferred-work patterns found in comments.
 * Matches common markers (see regex) and phrases like
 * "not implemented" or "coming soon".
 *
 * Exported as a constant for use with `comment()`. Users can pass
 * their own RegExp to `comment()` for narrower matching.
 */
const MARKER = 'TODO|FIXME|HACK|XXX|STUB|DEFERRED|PLACEHOLDER'

/** Start of a comment, or of a line inside one, past any `//`, `/*` or `*`. */
const COMMENT_LINE_START = String.raw`(?:^|\n)[ \t]*(?:\/\/+|\/\*+|\*+)?[ \t]*`

/**
 * A stub marker: an **UPPERCASE** marker word opening a comment line, or either
 * of two phrases.
 *
 * Both halves of that are load-bearing, and each was found by a prose false
 * positive in this repo's own source
 * ([ts-archunit bug 0053](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0053-the-stub-rule-matched-prose-about-stubs.md)).
 *
 * **Anchored to a line start**, because unanchored it matched every sentence that
 * mentions a marker — including the docstring of the fix for bug 0052, which says
 * the word TODO three times.
 *
 * **Case-sensitive for the markers**, because anchoring alone was not enough: a
 * wrapped JSDoc sentence put the lowercase word "stub," at the start of a
 * continuation line. Uppercase is the convention (`// TODO:`, `// FIXME`) and the
 * casing is what separates a marker from the English word. Known limit, stated
 * rather than discovered: a lowercase `// todo: x` is not matched. That is the
 * price of not matching "the todo list below", and it is the right trade for a
 * rule whose findings must fail a build.
 *
 * The phrase forms are anchored too, because unanchored they matched
 * `noStubComments()`'s own docstring, which lists them. That is bug 0043's shape:
 * documentation of a syntax read as the syntax.
 *
 * **The phrase forms ARE case-insensitive, since v0.55.0** — and were not between v0.47.0
 * and then, though this text claimed otherwise for part of that window. The `i` flag was
 * dropped for the whole expression, correctly, because the MARKERS must stay
 * case-sensitive: that is what rejects a wrapped JSDoc line beginning `stub,`. But only
 * the phrases' INITIAL letters were alternated, so `// NOT IMPLEMENTED` and
 * `// COMING SOON` silently stopped matching. The reasoning offered at the time was
 * "nobody writes NOT IMPLEMENTED", which is precisely the casing the marker branch would
 * otherwise have caught. `anyCase` below DERIVES the alternation, so the class cannot come
 * back one letter at a time
 * ([ts-archunit bug 0061](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0061-an-all-caps-stub-marker-no-longer-matches.md)).
 */
/**
 * A word matched case-INSENSITIVELY, letter by letter.
 *
 * JavaScript has no inline `(?i:…)` group and the `i` flag applies to the whole expression,
 * which cannot be used here — the MARKER branch must stay case-sensitive. So the phrase
 * branch alternates its own letters, and it is DERIVED rather than hand-written, because
 * hand-writing it is what produced bug 0061: `[Nn]ot\\s+[Ii]mplemented` alternates the
 * first letter of each word and nothing else.
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function anyCase(word: string): string {
  const escape = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return [...word]
    .map((ch) => {
      const lower = ch.toLowerCase()
      const upper = ch.toUpperCase()
      // A character CLASS while both mappings are single characters, and an ALTERNATION
      // when either is not.
      //
      // The alternation is the correctness half: a case mapping is not one-to-one.
      // Measured, `'ß'.toUpperCase()` is `'SS'` — two characters — so `[SSß]` is a class of
      // three single characters matching `S` or `ß` and **not** `SS`, and
      // `anyCase('straße')` produced a pattern that did not match its own uppercase form
      // without throwing. Same silent-wrongness as an unescaped metacharacter; the first
      // version of this function fixed only that half.
      //
      // Keeping the class for the single-character case is the *cost* half, and it is not
      // cosmetic. `[Nn]` and `(?:N|n)` match identically, so switching every letter to an
      // alternation would move `STUB_PATTERNS`' text — and therefore every baselined
      // finding's identity — while changing no behaviour at all. That is a migration
      // charged to every adopter for nothing. Found by the change detector firing on it.
      if (lower !== upper) {
        return upper.length === 1 && lower.length === 1
          ? `[${escape(upper)}${escape(lower)}]`
          : `(?:${escape(upper)}|${escape(lower)})`
      }
      // A character with no case is passed through ESCAPED. Measured before adding this:
      // `anyCase('todo(x)')` produced `[Tt][Oo][Dd][Oo]([Xx])` — a capture group; `'wip.'`
      // produced a `.` meaning any character; `'a+b'` produced "one or more a". None of
      // them throw, so the pattern silently means something other than the phrase.
      //
      // No live defect — today's phrases are letters and spaces — but this function exists
      // to be called with a new phrase, and that is when it would bite.
      return escape(ch)
    })
    .join('')
}

/** `not implemented` / `coming soon`, any casing, any run of whitespace between words. */
const PHRASES = ['not implemented', 'coming soon']
  .map((phrase) => phrase.split(' ').map(anyCase).join('\\s+'))
  .join('|')

export const STUB_PATTERNS = new RegExp(
  [`${COMMENT_LINE_START}(?:${MARKER})\\b`, `${COMMENT_LINE_START}(?:${PHRASES})\\b`].join('|'),
)

/**
 * Match comments attached to AST nodes.
 *
 * Unlike other matchers that test AST nodes, this matcher tests the
 * leading and trailing comment ranges of each node. It uses
 * `syntaxKinds: undefined` so the broad traversal path visits every node,
 * and `matches(node)` checks that node's comment ranges.
 *
 * The same comment is visible as trivia of several nested nodes, so the
 * traversal deduplicates by the comment's own position — this matcher holds no
 * state of its own (bug 0034).
 *
 * @param _pattern - String substring or RegExp to test against comment text.
 *
 *
 *
 * @example
 * comment(/HACK/)                     // matches hack marker comments
 * comment(STUB_PATTERNS)              // matches all common stub markers
 * comment('HACK')                     // matches hack comments
 */
export function comment(_pattern: string | RegExp): ExpressionMatcher {
  return nativeCalled('comment', '@nielspeter/eess-ts', nativePassed([_pattern]), () => {
    return recordedTriviaMatcher('comment', '@nielspeter/eess-ts', nativePassed([_pattern]))
  })
}

/**
 * Match a JSX element by tag name.
 *
 * Targets `JsxElement` (has children) and `JsxSelfClosingElement` (no children).
 * This is a **tag-only** matcher — it cannot check attributes. Use the
 * `jsxElements()` entry point for attribute-level rules.
 *
 * @param _tagOrRegex - Exact tag name (e.g. 'div', 'Button') or regex.
 *
 *
 *
 * @example
 * jsxElement('div')                    // matches <div>...</div> and <div />
 * jsxElement('Button')                 // matches <Button>...</Button>
 * jsxElement(/^motion\./)              // matches <motion.div>, <motion.span>, etc.
 */
export function jsxElement(_tagOrRegex: string | RegExp): ExpressionMatcher {
  return nativeCalled('jsxElement', '@nielspeter/eess-ts', nativePassed([_tagOrRegex]), () => {
    return recordedMatcher('jsxElement', '@nielspeter/eess-ts', nativePassed([_tagOrRegex]))
  })
}

/**
 * Match hardcoded JSX text content — the children of JSX elements.
 *
 * Where {@link jsxElement} matches elements by tag and the `jsxElements()`
 * entry point handles attribute values, this matcher covers the remaining
 * gap: literal text rendered as element children. Composes with
 * `notContain()` for i18n-style rules ("no hardcoded user-facing text").
 *
 * Matches:
 * - `JsxText` nodes with non-whitespace content (`<button>Save</button>`).
 * - `JsxExpression` wrapping a bare string literal (`<div>{"Save"}</div>`)
 *   or a no-substitution template (`` <div>{`Save`}</div> ``) — these render
 *   identically to plain text and would otherwise be a trivial bypass.
 *
 * Does NOT match: inter-element whitespace, `{expr}` wrapping an identifier
 * or call (`<div>{t("save")}</div>`), templates with substitution
 * (`` <div>{`Hi ${name}`}</div> ``), or attribute values whether braced or
 * quoted (`title={"Save"}`, `title="Save"`) — those belong to the
 * `jsxElements()` entry point. No letter-presence filter is baked in —
 * `<div>123</div>` matches; the matcher takes no options, so to narrow which
 * text is flagged, scope the rule with folder/file predicates or
 * `.excluding(...)`. Note: text inside translation wrappers like `<Trans>`
 * also matches — scope those out the same way if your i18n setup uses them.
 *
 * @example
 * modules(p)
 *   .that()
 *   .resideInFolder('src/components/**')
 *   .should()
 *   .notContain(jsxText())
 *   .because('User-facing text must go through t()')
 *   .check()
 */
export function jsxText(): ExpressionMatcher {
  return nativeCalled('jsxText', '@nielspeter/eess-ts', [], () => {
    return recordedMatcher('jsxText', '@nielspeter/eess-ts', [])
  })
}

/**
 * Options for the `typeAssertion()` matcher.
 */
export interface TypeAssertionOptions {
  /**
   * Whether to allow `as const` in user code (default: true).
   *
   * | Option                 | Matcher matches `as const`? | With `notContain()` — is `as const` allowed in code? |
   * | ---------------------- | --------------------------- | ---------------------------------------------------- |
   * | default (`true`)       | no                          | yes — idiomatic literal preservation                 |
   * | `{ allowConst: false }` | yes                         | no — bans ALL `as` expressions                      |
   *
   * Does NOT affect angle-bracket assertions (`<Type>value`) — those can't
   * express `as const` and are always matched.
   */
  readonly allowConst?: boolean
}

/**
 * Match type assertion expressions — both `as Type` and the legacy
 * angle-bracket `<Type>value` form.
 *
 * By default, `as const` is excluded from matches (it narrows types rather
 * than widening them, so it's idiomatic for literal preservation). The
 * `allowConst` option does not affect angle-bracket assertions — those
 * can't express `as const` and are always matched.
 *
 * Does NOT match `satisfies` expressions — those are validation, not
 * assertions, and should not be banned.
 *
 * @example
 * // Allow `as const` in user code (default)
 * classes(p).should().notContain(typeAssertion()).check()
 *
 * @example
 * // Ban `as const` too — no `as` expressions of any kind
 * modules(p).should().notContain(typeAssertion({ allowConst: false })).check()
 */
export function typeAssertion(_options?: TypeAssertionOptions): ExpressionMatcher {
  return nativeCalled('typeAssertion', '@nielspeter/eess-ts', nativePassed([_options]), () => {
    return recordedMatcher('typeAssertion', '@nielspeter/eess-ts', nativePassed([_options]))
  })
}

/**
 * Match `!` non-null assertion expressions.
 *
 * @example
 * functions(p).should().notContain(nonNullAssertion()).check()
 */
export function nonNullAssertion(): ExpressionMatcher {
  return nativeCalled('nonNullAssertion', '@nielspeter/eess-ts', [], () => {
    return recordedMatcher('nonNullAssertion', '@nielspeter/eess-ts', [])
  })
}
