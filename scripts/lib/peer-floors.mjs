/**
 * eess-crossvalidate's peer floors, raised to the versions a release ships (RELEASING.md step 3a).
 *
 * `changeset version` never moves them: a `>=X` floor stays in range as the dialects move up, and
 * `onlyUpdatePeerDependentsWhenOutOfRange` (.changeset/config.json) leaves an in-range peer as it
 * is. Left at the previous release's numbers, a floor admits a dialect built against the previous
 * kernel: two kernels in one tree. Raised by hand, the step was skipped, so `version-packages` runs
 * it after `changeset version`. Never before it: a floor at a version not yet published makes
 * `npm install` fail with `ETARGET` (RELEASING.md, "Do it in the `changeset version` commit").
 *
 * Pure: the caller reads and writes the files.
 */

/**
 * Every peer of a workspace package that is itself a workspace package gets the floor
 * `>=<its version>`. A peer range that is not a single `>=` floor is refused by name, not guessed.
 *
 * @param {{ name: string, version: string, peerDependencies?: Record<string, string> }[]} manifests
 * @returns {{ changes: { pkg: string, peer: string, from: string, to: string }[], refused: string[] }}
 *   `changes` are applied to the manifests given (their `peerDependencies` are rewritten in place).
 */
export function raisePeerFloors(manifests) {
  const versions = new Map(manifests.map((m) => [m.name, m.version]))
  const changes = []
  const refused = []
  for (const m of manifests) {
    for (const [peer, range] of Object.entries(m.peerDependencies ?? {})) {
      const version = versions.get(peer)
      if (version === undefined) continue
      if (!/^>=\d+\.\d+\.\d+$/.test(range)) {
        refused.push(`${m.name}: the peer ${peer} is '${range}', not a '>=' floor`)
        continue
      }
      const to = `>=${version}`
      if (range === to) continue
      m.peerDependencies[peer] = to
      changes.push({ pkg: m.name, peer, from: range, to })
    }
  }
  return { changes, refused }
}
