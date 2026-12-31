/**
 * What a JSDoc comment says, as ts-morph's `JSDoc` and `JSDocTag` answer it (bug 1274), read from the
 * comment's own text: its lines without their stars, its description, and the comment TypeScript's own
 * parser makes of it, for which that one comment is parsed and no program is built.
 */
import type { ts } from 'ts-morph'
import { scanningTypescript } from './native-typescript.js'

/** TypeScript's white space of one line and its line breaks, as ts-morph's `isWhitespaceCharCode()` tells them. */
const isBlank = (c: string | undefined): boolean => c !== undefined && /^\s$/.test(c)

/** ts-morph's `JSDoc.getInnerText()`: a comment's text without its opening, its end and its lines' stars. */
export function withoutStars(comment: string): string {
  const inner = comment.replace(/^\/\*\*[^\S\n]*\n?/, '').replace(/(\r?\n)?[^\S\n]*\*\/$/, '')
  return inner
    .split('\n')
    .map((line) => line.replace(/^\s*\* ?/, ''))
    .join('\n')
}

/** The place before `pos` that the characters `passed` names reach back to. */
function back(text: string, pos: number, passed: (c: string | undefined) => boolean): number {
  let at = pos
  while (at > 0 && passed(text[at - 1])) at--
  return at
}

/**
 * ts-morph's `JSDoc.getDescription()` of the comment from `start` to `end` in a file's text: what
 * stands before its first tag, which starts at `firstTag`, with the line break it may open with.
 */
export function descriptionOf(
  text: string,
  start: number,
  end: number,
  firstTag: number | undefined,
): string {
  const from = text[start + 3] === ' ' ? start + 4 : start + 3
  const lineOrText = back(text, firstTag ?? end - 2, (c) => c !== '\n' && (isBlank(c) || c === '*'))
  const to = back(text, lineOrText, (c) => c === '\n' || c === '\r')
  return withoutStars(text.slice(from, to))
}

/** What TypeScript's parser makes of a comment's or a tag's words: their text, and whether they are nodes (a link among them). */
export interface Words {
  readonly text: string | undefined
  readonly nodes: boolean
}

/**
 * The words of the JSDoc comment from `start` to `end` in a file's text, or of its tag that starts at
 * `tag`. The comment is parsed alone, in the column it stands in: TypeScript takes the indent of its
 * lines from there.
 */
export function wordsOf(
  text: string,
  start: number,
  end: number,
  tag: number | undefined,
): Words | undefined {
  const compiler = scanningTypescript()
  const column = start - (text.lastIndexOf('\n', start - 1) + 1)
  const alone = `${' '.repeat(column)}${text.slice(start, end)}\n;`
  const file = compiler.createSourceFile('comment.ts', alone, compiler.ScriptTarget.Latest, true)
  const statement = file.statements[0]
  const doc =
    statement === undefined
      ? undefined
      : compiler.getJSDocCommentsAndTags(statement).find((d) => compiler.isJSDoc(d))
  if (doc === undefined) return undefined
  const holder = tag === undefined ? doc : tagAt(compiler, doc, tag - start + column)
  if (holder === undefined) return undefined
  const { comment } = holder
  return {
    text: typeof comment === 'string' ? comment : compiler.getTextOfJSDocComment(comment),
    nodes: comment !== undefined && typeof comment !== 'string',
  }
}

/** The tag that starts at `pos` in the comment `doc`, one inside another's type (`@property`) among them. */
function tagAt(compiler: typeof ts, doc: ts.JSDoc, pos: number): ts.JSDocTag | undefined {
  const isTag = (n: ts.Node): n is ts.JSDocTag => 'tagName' in n
  const find = (n: ts.Node): ts.JSDocTag | undefined =>
    isTag(n) && n.pos === pos ? n : compiler.forEachChild(n, find)
  return find(doc)
}
