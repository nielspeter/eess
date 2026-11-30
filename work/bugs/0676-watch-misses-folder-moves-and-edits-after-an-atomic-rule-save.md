# Bug 0676: watch misses folder moves, and every rule-file edit after an atomic save

## Status

- **State:** Draft — reproduced 2026-11-30 on `main` at 8595143c, Linux, Node 24.22.0, through the
  real `eess-ts check --watch`; no red test yet.
- **Severity:** Medium — a watch session can show a stale verdict, either way. A folder of violating
  files moved into `src` is not checked, so the session keeps showing the last run's pass. A folder
  moved out is not noticed, and the next run still counts its violation. After an editor's atomic save
  of the rule file, no later edit of that file re-runs the rules until eess-ts restarts. CI and a plain
  `check` are not affected; only `--watch` is.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-29.
- **Reported:** 2026-11-30

## Symptom

Measured with a scratch project (a `tsconfig.json` over `src`, a rule file with one
`functions(p).should().notContain(call('console.log'))` rule) and `node packages/ts/dist/cli/bin.js
check rules.ts --watch`, counting the summary line each run prints:

| step                                                         | runs before → after | expected |
| ------------------------------------------------------------ | ------------------- | -------- |
| edit `src/a.ts`                                              | 1 → 2               | a re-run |
| move a folder holding a `.ts` file into `src`                | 2 → 2               | a re-run |
| edit `src/a.ts` again (control)                              | 2 → 3               | a re-run |
| atomic save of `rules.ts` (a temporary file renamed over it) | 3 → 4               | a re-run |
| plain edit of `rules.ts` after that                          | 4 → 4               | a re-run |

And, in a second session whose only violation is in `src/infra/b.ts`: moving `src/infra` out of `src`
leaves the run count at 1; after a control edit of `src/a.ts`, the next run still reports
`1 violation`, though no violating file is left in `src`.

## Reproduction

The steps above, each followed by about three seconds' wait. In shell terms, from a scratch folder
inside an eess checkout after `npm ci && npm run build`:

```sh
node ../packages/ts/dist/cli/bin.js check rules.ts --watch > out.txt 2>&1 &
mkdir -p ../outside/d && echo 'export const e = 1' > ../outside/d/e.ts && mv ../outside/d src/d
cp rules.ts .rules.tmp && echo '// x' >> .rules.tmp && mv .rules.tmp rules.ts
echo '// y' >> rules.ts
grep -cE "eess-ts — [0-9]+ rule" out.txt
```

## Root cause

The kernel's `watchAndRerun` (`packages/core/src/watch.ts`), which eess-ts and eess-mermaid both use:

- **Folders.** Each watched folder is one recursive `fs.watch` (`packages/core/src/watch.ts:157-163`),
  and an event schedules a run only when its file name matches the dialect's pattern, for eess-ts
  `/\.[cm]?tsx?$/` (`packages/ts/src/cli/watch.ts:23`). A folder moved in or out is reported by the
  folder's own name, which does not match. Per the handing-over session's reading of Node's
  `internal/fs/recursive_watch`, the files found inside a moved-in folder are reported in the same
  synchronous call, and the async iterator consumed at `packages/core/src/watch.ts:130` keeps only the
  first event of such a burst.
- **Rule files.** Each is watched by path, non-recursively (`packages/core/src/watch.ts:166-171`).
  `fs.watch` follows the inode, so after a rename replaces the file the watch is left on the old one,
  and later edits to the new file report nothing.
- **A stale project.** A run re-reads the files it is told changed; a file that left the project is
  never reported as changed, so the loaded project still holds it.

eess-mermaid's `--watch` goes through the same loop (`packages/mermaid/src/cli/watch.ts:22`); it was not
measured.

## Fix

Not designed. Candidates from the handover: watch each rule file's folder and filter by name, or
re-arm the watch after a `rename`; treat a folder event as a change (and drop the project's view of a
folder that left); consume the recursive watcher through its `'change'` listener, which keeps every
event.

## Verification

- [ ] Red first, through `watchAndRerun` with a recording callback: a folder holding a matching file
      moved into a watched folder schedules a run. It schedules none today.
- [ ] A folder moved out schedules a run, and that run no longer counts the folder's files.
- [ ] After a rule file is replaced by a rename, a plain edit of it schedules a run.
- [ ] The same three for eess-mermaid's `--watch`, or a reason it differs.
- [ ] `npm run validate` green.

Deferred: none
