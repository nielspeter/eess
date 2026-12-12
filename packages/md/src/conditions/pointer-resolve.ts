/** How a pointer path resolves against the repo file index. */
export interface PointerResolveOptions {
  /**
   * - `suffix` (default) — a pointer resolves to the one file whose repo-relative
   *   path *ends with* the pointer path on a `/` boundary. Bare basenames are the
   *   single-segment case, so `index.vue` and `admin/index.vue` resolve by the
   *   same rule. Multiple matches → ambiguous, which is a violation naming the
   *   candidates (bug 0254). `externalRoots` are tried first and win if the
   *   pointer grounds there; if they do not resolve it — including when none is
   *   present on disk — the ambiguity is reported rather than skipped.
   * - `exact` — a pointer must be the exact repo-relative path; no suffix or
   *   basename leniency. Choose this when pointers are required to carry full
   *   paths (e.g. the external repo's `spec-check.ts` strictness).
   */
  readonly paths?: 'suffix' | 'exact'
  /**
   * Additional absolute roots to try when a pointer does not resolve in-repo —
   * e.g. a sibling checkout of the legacy system a traceability matrix cites
   * (plan 0069 Phase 5). Resolution under an external root is by exact
   * relative path (no suffix leniency; no tree walk). Semantics when a pointer
   * fails in-repo:
   *  - some listed root exists → the pointer must ground there (broken/stale
   *    violations name the roots searched);
   *  - **no listed root exists** → the pointer is **skipped, not passed** — it
   *    yields no violation, and the calling gate must say so out loud (use
   *    `presentExternalRoots` to report the skipped scope in its summary line;
   *    a skip that reads as a pass is the vacuity this option must not create).
   */
  readonly externalRoots?: readonly string[]
}
