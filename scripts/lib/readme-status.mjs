/**
 * The README Packages table's Status cells, written to the versions a release ships (RELEASING.md
 * step 3b).
 *
 * `spec/readme-status-matches-version` (spec.rules.ts) binds each cell to its package's
 * `major.minor`, so every release that moves one reds `check:spec` until the cell is edited. Done by
 * hand, the step was left out of the version commit (finding 6152 on the 1.0 branch: seven cells
 * still said 0.x), so `version-packages` runs it after `changeset version`. The gate still reads
 * the cells against `package.json`: a version moved outside this step, or a cell edited by hand,
 * reds it as before.
 *
 * Pure: the caller reads and writes the file.
 */

/** Split a table row into its cells (the text between unescaped pipes, untrimmed). */
function cellsOf(line) {
  const inner = line.trim().replace(/^\|/, '').replace(/\|$/, '')
  return inner.split(/(?<!\\)\|/)
}

/** The name a Package cell names: its link text without backticks, as spec.rules.ts's `bare`. */
function nameOf(cell) {
  return cell
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`/g, '')
    .trim()
}

/**
 * Every row of the README's `Packages` table whose Package cell names a workspace package gets the
 * Status `<major>.<minor>.x` of that package's version, unless its cell already contains the
 * `major.minor` (a patch release keeps its cell; what the gate asks). A cell that lacks it and is
 * not a plain `<major>.<minor>.x` is refused by name, not guessed; so is a README without the table.
 * A written cell keeps the column's width where it fits (the caller formats the file).
 *
 * @param {string} text the README
 * @param {{ name: string, version: string }[]} packages the workspace's packages
 * @returns {{ text: string, changes: { pkg: string, from: string, to: string }[], refused: string[] }}
 */
export function writeStatusCells(text, packages) {
  const versions = new Map(packages.map((p) => [p.name, p.version]))
  const lines = text.split('\n')
  const changes = []
  const refused = []
  const heading = lines.findIndex((l) => /^#{1,6}\s+Packages\s*$/.test(l))
  let at = heading === -1 ? -1 : lines.findIndex((l, i) => i > heading && l.startsWith('|'))
  if (at !== -1 && lines.slice(heading + 1, at).some((l) => /^#{1,6}\s/.test(l))) at = -1
  const header = at === -1 ? [] : cellsOf(lines[at]).map((c) => c.trim())
  const pkgCol = header.findIndex((c) => /^Package$/.test(c))
  const statusCol = header.findIndex((c) => /^Status$/.test(c))
  if (pkgCol === -1 || statusCol === -1) {
    refused.push('README.md has no Packages table with a Package and a Status column')
    return { text, changes, refused }
  }
  for (let i = at + 2; i < lines.length && lines[i].startsWith('|'); i++) {
    const cells = cellsOf(lines[i])
    const name = nameOf(cells[pkgCol] ?? '')
    const version = versions.get(name)
    if (version === undefined) continue
    const [major, minor] = version.split('.')
    const wanted = `${major}.${minor}`
    const status = (cells[statusCol] ?? '').trim()
    if (status.includes(wanted)) continue
    if (!/^\d+\.\d+\.x$/.test(status)) {
      refused.push(`${name}: the Status cell is '${status}', not '<major>.<minor>.x'`)
      continue
    }
    const to = `${wanted}.x`
    const width = cells[statusCol].length - 2
    cells[statusCol] = ` ${to.padEnd(width)} `
    lines[i] = `|${cells.join('|')}|`
    changes.push({ pkg: name, from: status, to })
  }
  return { text: lines.join('\n'), changes, refused }
}
