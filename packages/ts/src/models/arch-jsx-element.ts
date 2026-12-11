import type { JsxElement, JsxSelfClosingElement, SourceFile, Node } from 'ts-morph'
import { nativeCalled, nativeDecline, nativePassed } from '@nielspeter/eess/internal'
import { loadedTsMorph } from '../ts-morph-lazy.js'
import { answeredFor, askedOfFile, heldNodesOf } from '../native-call.js'
import { list, rec, str } from '../native-read.js'

/**
 * Standard HTML tag names per the WHATWG HTML Living Standard.
 * Use with `areHtmlElements(...STANDARD_HTML_TAGS)`
 * for unambiguous "all standard HTML elements" matching (excludes custom
 * elements like `<my-widget>`).
 */
export const STANDARD_HTML_TAGS: readonly string[] = [
  'a',
  'abbr',
  'address',
  'area',
  'article',
  'aside',
  'audio',
  'b',
  'base',
  'bdi',
  'bdo',
  'blockquote',
  'body',
  'br',
  'button',
  'canvas',
  'caption',
  'cite',
  'code',
  'col',
  'colgroup',
  'data',
  'datalist',
  'dd',
  'del',
  'details',
  'dfn',
  'dialog',
  'div',
  'dl',
  'dt',
  'em',
  'embed',
  'fieldset',
  'figcaption',
  'figure',
  'footer',
  'form',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'head',
  'header',
  'hgroup',
  'hr',
  'html',
  'i',
  'iframe',
  'img',
  'input',
  'ins',
  'kbd',
  'label',
  'legend',
  'li',
  'link',
  'main',
  'map',
  'mark',
  'menu',
  'meta',
  'meter',
  'nav',
  'noscript',
  'object',
  'ol',
  'optgroup',
  'option',
  'output',
  'p',
  'picture',
  'pre',
  'progress',
  'q',
  'rp',
  'rt',
  'ruby',
  's',
  'samp',
  'script',
  'search',
  'section',
  'select',
  'slot',
  'small',
  'source',
  'span',
  'strong',
  'style',
  'sub',
  'summary',
  'sup',
  'table',
  'tbody',
  'td',
  'template',
  'textarea',
  'tfoot',
  'th',
  'thead',
  'time',
  'title',
  'tr',
  'track',
  'u',
  'ul',
  'var',
  'video',
  'wbr',
] as const

/**
 * Unified representation of a JSX element in the project.
 *
 * Wraps both JsxElement (has children) and JsxSelfClosingElement (no children)
 * with a uniform interface for predicate/condition evaluation.
 *
 * Satisfies Named (getName) and Located (getSourceFile) interfaces from
 * identity predicates.
 */
export interface ArchJsxElement {
  /** Tag name: 'div', 'Button', 'Icons.Check', etc. */
  getName(): string

  /** Source file containing this element. */
  getSourceFile(): SourceFile

  /**
   * Whether this is an HTML intrinsic element (lowercase first char, no dot).
   * Dot-notation tags (e.g. `motion.div`) are always classified as components.
   */
  isHtmlElement(): boolean

  /**
   * Whether this is a component element (uppercase first char or dot-notation).
   */
  isComponent(): boolean

  /**
   * Get attribute value by name. Returns undefined if absent or valueless.
   * For valueless attributes (`<input disabled />`), returns undefined —
   * use `hasAttribute('disabled')` for presence checks.
   * For expression attributes (`onClick={() => {}}`), returns the raw
   * initializer text including braces (e.g. `{() => {}}`).
   *
   * Only checks named JsxAttribute nodes — spread attributes are not inspected.
   */
  getAttribute(name: string): string | undefined

  /**
   * Check whether a named attribute exists (including valueless like `disabled`).
   * Spread attributes (`{...props}`) are not inspected.
   */
  hasAttribute(name: string): boolean

  /**
   * Get all named attribute names. Spread attributes are excluded.
   */
  getAttributeNames(): string[]

  /** Whether this element has children (JsxElement vs JsxSelfClosingElement). */
  hasChildren(): boolean

  /** Underlying ts-morph node. */
  getNode(): JsxElement | JsxSelfClosingElement

  /** Start line number in the source file. */
  getStartLineNumber(): number
}

/**
 * The caller's JSX element wrapped as an `ArchJsxElement`, in what the engine answered of it
 * (`facts`, read when first asked: `JsxFact::handed`): its tag, whether it is HTML, its named
 * attributes and whether it can hold children. `fromJsxElement`, `fromJsxSelfClosingElement`,
 * `collectJsxElements` and a rule's view of an element all wrap a node this way; nothing is read
 * off the node in JavaScript (findings 5320, 5630).
 */
export function archJsxElementOf(
  el: JsxElement | JsxSelfClosingElement,
  facts: () => unknown,
): ArchJsxElement {
  let read:
    | {
        tagName: string
        html: boolean
        attributes: Array<{ name: string; value: string | undefined }>
        children: boolean
      }
    | undefined
  const known = (): NonNullable<typeof read> => {
    if (read !== undefined) return read
    const e = rec(facts())
    read = {
      tagName: str(e['name']) ?? '',
      html: e['html'] === true,
      attributes: list(e['attributes'])
        .map((a) => list(a))
        .map(([name, value]) => ({ name: String(name), value: str(value) })),
      children: e['children'] === true,
    }
    return read
  }
  return {
    getName: () => known().tagName,
    getSourceFile: () => el.getSourceFile(),
    isHtmlElement: () => known().html,
    isComponent: () => !known().html,
    getAttribute: (name: string) => known().attributes.find((a) => a.name === name)?.value,
    hasAttribute: (name: string) => known().attributes.some((a) => a.name === name),
    getAttributeNames: () => known().attributes.map((a) => a.name),
    hasChildren: () => known().children,
    getNode: () => el,
    getStartLineNumber: () => el.getStartLineNumber(),
  }
}

/**
 * A JSX element the caller holds, wrapped in the engine's reading of its file (any file: TypeScript
 * reads JSX in a `.js` file too), asked once per file and its text, the element found by its span.
 */
function heldJsxElement(el: JsxElement | JsxSelfClosingElement, subject: string): ArchJsxElement {
  return archJsxElementOf(el, () => {
    const found = answeredFor(el, 'collectJsxElements', 'anyFile', [{ anyFile: true }])
    return (
      found ??
      nativeDecline(
        'eess-ts',
        subject,
        'rule-kind-not-ported',
        `a JSX element the caller's file ${el.getSourceFile().getFilePath()} holds at ${String(el.getStart())}:${String(el.getEnd())} that the engine did not read`,
      )
    )
  })
}

/**
 * Create an ArchJsxElement from a JsxElement (has opening + closing tags).
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function fromJsxElement(el: JsxElement): ArchJsxElement {
  return heldJsxElement(el, 'fromJsxElement()')
}

/**
 * Create an ArchJsxElement from a JsxSelfClosingElement (no children).
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function fromJsxSelfClosingElement(el: JsxSelfClosingElement): ArchJsxElement {
  return heldJsxElement(el, 'fromJsxSelfClosingElement()')
}

/**
 * Scan a source file for all JSX elements.
 *
 * Short-circuits on non-.tsx/.jsx files. Uses single-pass traversal.
 * Collects both JsxElement (has children) and JsxSelfClosingElement (no children).
 * JsxFragment nodes are intentionally excluded — they have no tag name or attributes.
 * Nested JSX elements ARE collected (consistent with collectCalls).
 *
 * Which elements, their tags, whether each is HTML and their named attributes are the engine's
 * reading of the file (finding 5320); each node is the caller's own, found by its span.
 */
export function collectJsxElements(sourceFile: SourceFile): ArchJsxElement[] {
  return nativeCalled(
    'collectJsxElements',
    '@nielspeter/eess-ts',
    nativePassed([sourceFile]),
    () => {
      const answered = list(askedOfFile(sourceFile, 'collectJsxElements', ''))
      const held =
        answered.length === 0
          ? new Map<string, Node>()
          : heldNodesOf(sourceFile, [
              loadedTsMorph().SyntaxKind.JsxElement,
              loadedTsMorph().SyntaxKind.JsxSelfClosingElement,
            ])
      return answered.map((v): ArchJsxElement => {
        const e = rec(v)
        const kind = str(e['kind']) ?? ''
        const found = held.get(`${String(e['start'])}:${String(e['end'])}`)
        const el =
          loadedTsMorph().Node.isJsxElement(found) ||
          loadedTsMorph().Node.isJsxSelfClosingElement(found)
            ? found
            : nativeDecline(
                'eess-ts',
                'collectJsxElements()',
                'rule-kind-not-ported',
                `a JSX element the engine found that the caller's file ${sourceFile.getFilePath()} does not hold (${kind} at ${String(e['start'])})`,
              )
        return archJsxElementOf(el, () => v)
      })
    },
  )
}
