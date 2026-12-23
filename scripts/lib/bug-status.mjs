/**
 * What the bug board reads of a record: the lines under its `## Status`. One reader, for
 * `scripts/bugs-board.mjs`, which writes the board from them, and `scripts/settle-counts.mjs`, which
 * says what a record lacks when the row a branch wrote for it is dropped.
 */

/** The value of a `- **Label:** value` line of the record's `## Status` section, or undefined. */
export function statusLine(text, label) {
  const status = /^## Status\n([\s\S]*?)(?=^## |(?![\s\S]))/m.exec(text)?.[1] ?? ''
  const found = new RegExp(String.raw`^\s*[-*]?\s*\*\*${label}:?\*\*:?[ \t]*(.*)$`, 'm').exec(
    status,
  )
  return found === null ? undefined : found[1].trim()
}

/** Which of the three lines a row needs a record's text lacks. */
export function lacking(text) {
  return ['State', 'Severity', 'Origin'].filter((label) => !statusLine(text, label))
}
