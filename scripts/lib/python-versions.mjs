/**
 * The versions the Python distributions' `pyproject.toml`s say (plan 0686, tasks 46 and 48): each
 * takes its npm package's `package.json` version, and pins each distribution of the family it stands on
 * at that one's npm package's, so a package has one version in both registries (plan 0686, "Versions and
 * changesets"). `changeset version` moves the `package.json`s; `version-packages` then writes the
 * manifests (`scripts/write-python-versions.mjs`), and `check:release` holds them equal
 * (`python-versions.test.mjs`).
 *
 * A manifest's version is its one line `version = "…"`, and a pin its one `"<name>==…"`: a manifest
 * with none or more than one is refused by name, never guessed. Pure: the caller reads and writes.
 */

/** Each Python manifest, the package whose version it says, and the packages it pins. */
export const PYTHON_MANIFESTS = [
  {
    file: 'native/crates/eess-seam-python/pyproject.toml',
    version: '@nielspeter/eess-binding',
    pins: {},
  },
  {
    file: 'native/crates/eess-seam-python/fallback/pyproject.toml',
    version: '@nielspeter/eess-binding',
    pins: {},
  },
  {
    file: 'packages/core/python/pyproject.toml',
    version: '@nielspeter/eess',
    pins: { 'eess-binding': '@nielspeter/eess-binding' },
  },
  {
    file: 'packages/py/pyproject.toml',
    version: 'eess-py',
    pins: { eess: '@nielspeter/eess', 'eess-binding': '@nielspeter/eess-binding' },
  },
]

const VERSION = /^version = "([^"\n]*)"$/gm

/** A regular expression's special characters, escaped. */
const literal = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/**
 * `text`, a manifest, saying `version` and pinning each of `pins` (a Python distribution's name to
 * its version) exactly.
 *
 * @param {string} text
 * @param {string} version
 * @param {Record<string, string>} pins
 * @returns {{ text: string, changes: { what: string, from: string, to: string }[], refused: string[] }}
 */
export function writeVersions(text, version, pins = {}) {
  const changes = []
  const refused = []
  const found = [...text.matchAll(VERSION)]
  if (found.length !== 1) {
    refused.push(`${found.length} lines \`version = "…"\`, not one`)
  } else if (found[0][1] !== version) {
    changes.push({ what: 'version', from: found[0][1], to: version })
    text = text.replace(VERSION, `version = "${version}"`)
  }
  for (const [name, pinned] of Object.entries(pins)) {
    const pin = new RegExp(`"${literal(name)}==([^"\\n]*)"`, 'g')
    const at = [...text.matchAll(pin)]
    if (at.length !== 1) {
      refused.push(`${at.length} pins \`"${name}==…"\`, not one`)
    } else if (at[0][1] !== pinned) {
      changes.push({ what: name, from: at[0][1], to: pinned })
      text = text.replace(pin, `"${name}==${pinned}"`)
    }
  }
  return { text, changes, refused }
}
