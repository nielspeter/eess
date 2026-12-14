# Bug 0721: eess-ts's judgement-time resolution keeps disk caches for the process

## Status

- **State:** Draft — found by the enforcement review of [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s fix, 2026-12-14; read, not
  reproduced.
- **Severity:** Medium — a resolution a rule makes while it is judged can answer from a package
  manifest or a module check read earlier in the process, after the file changed.
- **Origin:** self-found · enforcement review of [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md).
- **Reported:** 2026-12-14

## Symptom

Not reproduced. A project's read keeps its own caches since [bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md) ([spike 0714](../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)
finding 3), but a resolution outside any read goes through the door `disk::plain()`, which keeps for
the life of the process the resolver that reads a package's `exports` for its types alone (with
oxc_resolver's cache of paths and manifests) and whether a file is a module (bounded at 65,536 paths,
never checked against the disk).

## Root cause

`native/crates/eess-ts-native/src/disk.rs`: `Door::types_only` and `Door::is_module` of the plain door,
reached by `project::resolve_imported_in` from a rule's judgement (`rest.rs`, `exported.rs`,
`unused.rs`) and from a project the host holds (`held.rs`). Moved there unchanged from `project.rs` by
[bug 0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s first commit.

## Fix

To decide: build both per judgement (a rule's `World`, a held project's resolving), or stamp what they
keep with the kernel's stamp, as a project's read is.

## Verification

- [ ] Red first: a rule that resolves a bare name at judgement time, a package's `exports` edited
      between two runs in one process, answers as a fresh process.
- [ ] `npm run validate` green.

Deferred: none
