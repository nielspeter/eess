/**
 * The versions the Python distributions' `pyproject.toml`s say (plan 0686, tasks 46, 48 and 82): each
 * takes its npm package's `package.json` version, and asks for each distribution of the family it stands on
 * by the range its npm package asks for that one's by, so a package has one version in both registries (plan
 * 0686, "Versions and changesets") and what npm installs together pip does: `eess` pins the binding, and a
 * dialect takes a range of `eess` and does not name the binding. `changeset version` moves the
 * `package.json`s; `version-packages` then writes the manifests (`scripts/write-python-versions.mjs`), and
 * `check:release` holds them equal (`python-versions.test.mjs`).
 *
 * A manifest's version is its one line `version = "…"`, and what it asks for its one `"<name>==…"` or
 * `"<name>>=…"`: a manifest with none or more than one is refused by name, never guessed. Pure: the caller
 * reads and writes.
 */

/** Each Python manifest, the package whose version it says, and the packages it stands on, by their Python name. */
export const PYTHON_MANIFESTS = [
  {
    file: 'native/crates/eess-seam-python/pyproject.toml',
    version: '@nielspeter/eess-binding',
    on: {},
  },
  {
    file: 'native/crates/eess-seam-python/fallback/pyproject.toml',
    version: '@nielspeter/eess-binding',
    on: {},
  },
  {
    file: 'packages/core/python/pyproject.toml',
    version: '@nielspeter/eess',
    on: { 'eess-binding': '@nielspeter/eess-binding' },
  },
  {
    file: 'packages/md/python/pyproject.toml',
    version: '@nielspeter/eess-md',
    on: { eess: '@nielspeter/eess' },
  },
  {
    file: 'packages/gherkin/python/pyproject.toml',
    version: '@nielspeter/eess-gherkin',
    on: { eess: '@nielspeter/eess' },
  },
  {
    file: 'packages/mermaid/python/pyproject.toml',
    version: '@nielspeter/eess-mermaid',
    on: { eess: '@nielspeter/eess' },
  },
  {
    file: 'packages/crossvalidate/python/pyproject.toml',
    version: '@nielspeter/eess-crossvalidate',
    on: {
      eess: '@nielspeter/eess',
      'eess-gherkin': '@nielspeter/eess-gherkin',
      'eess-md': '@nielspeter/eess-md',
    },
  },
  {
    file: 'packages/py/pyproject.toml',
    version: 'eess-py',
    on: { eess: '@nielspeter/eess' },
  },
]

const VERSION = /^version = "([^"\n]*)"$/gm

/** A regular expression's special characters, escaped. */
const literal = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/**
 * A range of npm's as Python writes it: `1.0.4` is `==1.0.4`, and `^1.0.4` is `>=1.0.4,<2` (`^0.3.1` is
 * `>=0.3.1,<0.4`, for before 1.0 a minor version may break); `>=1.0.4`, a peer's, is the same in both. Nothing for any
 * other, which no manifest here asks.
 *
 * @param {string | undefined} range
 * @returns {string | undefined}
 */
export function pythonRange(range) {
  const [, word, version, major, minor] =
    /^(\^|>=)?((\d+)\.(\d+)\.\d+)$/.exec(range ?? '') ?? []
  const caret = word === '^'
  if (version === undefined || (caret && major === '0' && minor === '0')) return undefined
  if (word === '>=') return range
  if (!caret) return `==${version}`
  return `>=${version},<${major === '0' ? `0.${Number(minor) + 1}` : Number(major) + 1}`
}

/** The range a package asks for another by, as a dependency or as a peer, which its installer adds as well. */
const rangeOf = (own, npm) => own.dependencies?.[npm] ?? own.peerDependencies?.[npm]

/**
 * What a manifest of `PYTHON_MANIFESTS` is to say: its npm package's version, and the range that one asks for each package it
 * stands on by; `refused`, by name, where it asks for one by a range Python has no such words for.
 *
 * @param {{ version: string, on: Record<string, string> }} manifest
 * @param {ReadonlyMap<string, { version: string, dependencies?: Record<string, string>, peerDependencies?: Record<string, string> }>} packages
 * @returns {{ version: string, asks: Record<string, string>, refused: string[] }}
 */
export function wanted({ version: name, on }, packages) {
  const own = packages.get(name)
  if (!own) return { version: '', asks: {}, refused: [`no package ${name} under packages/`] }
  const asked = Object.entries(on).map(([py, npm]) => [
    py,
    npm,
    pythonRange(rangeOf(own, npm)),
  ])
  return {
    version: own.version,
    asks: Object.fromEntries(asked.flatMap(([py, , range]) => (range ? [[py, range]] : []))),
    refused: asked
      .filter(([, , range]) => !range)
      .map(
        ([, npm]) =>
          `${name} depends on ${npm} by ${rangeOf(own, npm) ?? 'nothing'}, neither a version nor one after \`^\` or \`>=\``,
      ),
  }
}

/**
 * `text`, a manifest, saying `version` and asking for each of `asks` (a Python distribution's name to its
 * range, `==1.0.4` or `>=1.0.4,<2`).
 *
 * @param {string} text
 * @param {string} version
 * @param {Record<string, string>} asks
 * @returns {{ text: string, changes: { what: string, from: string, to: string }[], refused: string[] }}
 */
export function writeVersions(text, version, asks = {}) {
  const changes = []
  const refused = []
  const found = [...text.matchAll(VERSION)]
  if (found.length !== 1) {
    refused.push(`${found.length} lines \`version = "…"\`, not one`)
  } else if (found[0][1] !== version) {
    changes.push({ what: 'version', from: found[0][1], to: version })
    text = text.replace(VERSION, `version = "${version}"`)
  }
  for (const [name, range] of Object.entries(asks)) {
    const asked = new RegExp(`"${literal(name)}((?:==|>=)[^"\\n]*)"`, 'g')
    const at = [...text.matchAll(asked)]
    if (at.length !== 1) {
      refused.push(`${at.length} dependencies on \`${name}\`, not one`)
    } else if (at[0][1] !== range) {
      changes.push({ what: name, from: at[0][1], to: range })
      text = text.replace(asked, `"${name}${range}"`)
    }
  }
  return { text, changes, refused }
}
