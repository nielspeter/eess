import { nativeText } from '../native.js' // one line: eess's line numbers stay

/**
 * The declared kind of a Mermaid diagram (plan 0214): the first token of the line that declares it,
 * such as `erDiagram`, `graph` or `stateDiagram-v2`, or `''` when the text declares none.
 *
 * Mermaid's grammar treats `%%…` lines as hidden terminals and permits a `---` frontmatter block, so
 * the keyword is not necessarily the first thing in a diagram. This is the one lexer for that
 * question in the family; it used to live in eess-crossvalidate as `declaredKind()`, while the ER
 * binding tested the raw text and missed a themed diagram entirely (bug 0210).
 */
export function diagramKind(text: string): string {
  return nativeText('diagramKind', text)
}
