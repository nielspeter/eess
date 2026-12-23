/**
 * What the bug board reads of a record: the lines under its `## Status`. One reader, for
 * `scripts/bugs-board.mjs`, which writes the board from them, and `scripts/settle-counts.mjs`, which
 * says what a record lacks when the row a branch wrote for it is dropped.
 */

/**
 * The value of a `- **Label:** value` line of the record's `## Status` section, or undefined: the
 * line and the indented lines that continue it, as one line. Line ends are read either way (CRLF).
 */
export function statusLine(text, label) {
  const status =
    /^## Status\n([\s\S]*?)(?=^## |(?![\s\S]))/m.exec(text.replace(/\r\n?/g, '\n'))?.[1] ?? ''
  const lines = status.split('\n')
  const at = lines.findIndex((l) =>
    new RegExp(String.raw`^\s*[-*]?\s*\*\*${label}:?\*\*:?(?:[ \t]|$)`).test(l),
  )
  if (at === -1) return undefined
  const value = [lines[at].replace(/^\s*[-*]?\s*\*\*[^*]*\*\*:?/, '')]
  for (const next of lines.slice(at + 1)) {
    if (!/^[ \t]+\S/.test(next) || /^\s*[-*]\s/.test(next)) break
    value.push(next)
  }
  return value.join(' ').replace(/\s+/g, ' ').trim()
}

/** Which of the three lines a row needs a record's text lacks. */
export function lacking(text) {
  return ['State', 'Severity', 'Origin'].filter((label) => !statusLine(text, label))
}

/**
 * The first words of a Severity or Origin value: the grade, or who found it, without the reasons.
 * What is struck through (`~~Low~~ **Raised to Medium**`) is a value taken back: it is dropped with
 * its marks, never shown as the live one. A link is kept whole, wherever the cut falls.
 */
export function leading(value) {
  if (value === undefined) return '—'
  const links = []
  const held = value
    .replace(/~~[\s\S]*?~~/g, ' ')
    .replace(/\[[^\]]*\]\([^)]*\)/g, (link) => `\u0000${links.push(link) - 1}\u0000`)
    .replace(/\*\*/g, '')
    .replace(/\s+/g, ' ')
    .trim()
  const first = held
    .split(/ — | · |: |\. |; | \(/)[0]
    .replace(/[:.]$/, '')
    .trim()
  // eslint-disable-next-line no-control-regex -- the mark this function itself put around a link's place
  return first === '' ? '—' : first.replace(/\u0000(\d+)\u0000/g, (_, n) => links[Number(n)])
}
