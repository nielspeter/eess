# Bug 0721: eess-ts's judgement-time resolution keeps disk caches for the process

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`: outside any project's read the
  door makes its types-only resolver for each call, and keeps whether a file is a module by the file's
  stamp.
- **Severity:** Medium — a resolution a rule made while it was judged could answer from a package
  manifest or a module check read earlier in the process, after the file changed.
- **Origin:** self-found · enforcement review of [bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

A project's read keeps its own caches since [bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md) ([spike 0714](../../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)
finding 3), but a resolution outside any read went through the door `disk::plain()`, which kept for
the life of the process the resolver that reads a package's `exports` for its types alone (with
oxc_resolver's cache of paths and manifests) and whether a file is a module (bounded at 65,536 paths,
never checked against the disk). Reproduced through the door: a declaration file in `node_modules`
asked whether it is a module, then made one, answered as before; a package's `exports` asked for its
types, then pointed at another file, answered the first.

## Root cause

`native/crates/eess-ts-native/src/disk.rs`: `Door::types_only` and `Door::is_module` of the plain door,
reached by `project::resolve_imported_in` from a rule's judgement (`rest.rs`, `exported.rs`,
`unused.rs`) and from a project the host holds (`held.rs`). Moved there unchanged from `project.rs` by
[bug 0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md)'s first commit.

## Fix

- **The types-only resolver** (`Door::types_only`, which now resolves and answers the path): in a read,
  one resolver per read, through its door, as before; outside any read, one made for the call, so no
  manifest it read outlives it. It is asked only where a bare name's resolution found a file with no
  declarations beside it.
- **Whether a file is a module** (`Door::is_module`): in a read, kept by the read; outside any, kept for
  the process by the file's kernel stamp (taken before the file is read), answered again once the stamp
  changed, and not kept while it is less than two seconds old. A hit costs one `stat`.

## Verification

- [x] Red first, through the plain door: `native/crates/eess-ts-native/src/disk.rs`
      `the_plain_door_keeps_nothing_a_change_on_the_disk_would_make_stale`, written against the door
      as it was and red on it twice, once for each half; green on the fix. The fixture is settled two
      seconds before the first ask and again after the edit, so the module check is kept and only its
      stamp can tell.
- [x] Sabotaged by hand: the stamp not compared (red at `a file since made a module`; before the
      second settle was added it stayed green, the edit's newness alone forcing a read); one
      types-only resolver for the process again (red at `a package's exports since changed`).
- [x] eess-ts-native's tests and recorded cases, with `EESS_ROOT`.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
