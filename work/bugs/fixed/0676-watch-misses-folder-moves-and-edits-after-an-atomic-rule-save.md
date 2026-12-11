# Bug 0676: watch misses folder moves, and every rule-file edit after an atomic save

## Status

- **State:** Fixed — 2026-12-09, in the native release: a folder that comes into, goes out of or moves
  within a watched folder is a change, by its own name, and a rule file is watched through its folder, so an
  atomic save and every save after it are seen, in core's `watchAndRerun` (`packages/core/src/watch.ts`)
  and in eess-ts-native's watch alike (the native-engine work's findings 3901 and 6096). Reproduced
  2026-11-30 on `main` at 8595143c, Linux, Node 24.22.0, through the real `eess-ts check --watch`;
  reviewed the same day by the method lens ("Review, 2026-11-30").
- **Severity:** Medium — a watch session can show a verdict the project no longer has, either way,
  until some other change triggers a run. A folder of violating files moved into a watched folder is
  not checked, so the session keeps showing the last run's pass: a stale pass. A folder moved out
  triggers no run, so a failure it held stays on screen: a stale failure. After an editor's atomic
  save of the rule file, edits to that file no longer trigger a run; the next source-file change does
  run, with the rule file read afresh. CI and a plain `check` are not affected; only `--watch` is.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-29.
- **Reported:** 2026-11-30

## Symptom

`docs/cli.md:148` says `--watch` "also watches the rule files themselves", and every change in a
watched folder is meant to re-run the rules. Measured with the script below, counting the summary line
each run prints:

| step                                                         | runs after it | expected |
| ------------------------------------------------------------ | ------------- | -------- |
| first run                                                    | 1             | 1        |
| edit `src/a.ts`                                              | 2             | a re-run |
| a folder holding a `.ts` file moved into `src`               | 2             | a re-run |
| edit `src/a.ts` (control)                                    | 3             | a re-run |
| atomic save of `rules.ts` (a temporary file renamed over it) | 4             | a re-run |
| plain edit of `rules.ts` after it                            | 4             | a re-run |
| a folder moved out of `src`                                  | 4             | a re-run |
| edit `src/a.ts` (control)                                    | 5             | a re-run |

Each control re-runs, so the watch is alive; only the three changes are missed. Every run rebuilds the
project from disk (`resetProjectCache()` and a fresh import of the rule file,
`packages/ts/src/cli/index.ts:138-140`; `docs/cli.md:156`), so a run that does happen sees the right
files: the defect is the runs that do not happen.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build` (Linux; about 35 s; it works in a
scratch folder and removes it):

```bash
#!/bin/bash
# Bug 0676's reproduction. Run from the root of an eess checkout after `npm ci && npm run build`.
# It works in a scratch folder under the checkout and removes it at the end.
set -u
S=__watch_repro__; rm -rf "$S" "$S-outside"; mkdir -p "$S/src" "$S-outside/d"
ROOT=$PWD
trap 'kill "${W:-}" 2>/dev/null; cd "$ROOT" && rm -rf "$S" "$S-outside"' EXIT
cd "$S"
printf '{ "compilerOptions": { "strict": true, "module": "Node16", "moduleResolution": "Node16", "target": "ES2022", "noEmit": true }, "include": ["src"] }\n' > tsconfig.json
printf "import { project, functions, call } from '@nielspeter/eess-ts'\nconst p = project('tsconfig.json')\nexport default [functions(p).should().notContain(call('console.log')).rule({ id: 'fx/no-log' })]\n" > rules.ts
echo 'export const a = 1' > src/a.ts
echo 'export const e = 1' > "../$S-outside/d/e.ts"
node ../packages/ts/dist/cli/bin.js check rules.ts --watch > out.txt 2>&1 &
W=$!
runs() { grep -cE 'eess-ts — [0-9]+ rule' out.txt; }
step() { sleep 3; printf '%-46s runs %s\n' "$1" "$(runs)"; }
sleep 6; printf '%-46s runs %s\n' 'first run' "$(runs)"
echo 'export const a = 2' > src/a.ts;                              step 'edit src/a.ts'
mv "../$S-outside/d" src/d;                                        step 'a folder of .ts moved into src'
echo 'export const a = 3' > src/a.ts;                              step 'edit src/a.ts (control)'
cp rules.ts .rules.tmp && echo '// x' >> .rules.tmp && mv .rules.tmp rules.ts; step 'atomic save of rules.ts'
echo '// y' >> rules.ts;                                           step 'plain edit of rules.ts after it'
mv src/d "../$S-outside/d";                                        step 'a folder moved out of src'
echo 'export const a = 4' > src/a.ts;                              step 'edit src/a.ts (control)'
kill "$W"; wait "$W" 2>/dev/null; cd ..; rm -rf "$S" "$S-outside"
```

It prints the table above. eess-ts starts watching only after its first run finishes
(`packages/ts/src/cli/index.ts:130-135`), which is why the script waits before its first change.

## Root cause

The kernel's `watchAndRerun` (`packages/core/src/watch.ts`), which eess-ts and eess-mermaid both use:

- **Folders.** Each watched folder is one recursive `fs.watch` (`packages/core/src/watch.ts` lines 157-163 at 8595143 (the file has changed since)),
  and an event schedules a run only when its file name matches the dialect's pattern, for eess-ts
  `/\.[cm]?tsx?$/` (`packages/ts/src/cli/watch.ts:23`). A folder moved in or out is reported by the
  folder's own name, which does not match. The files inside a moved-in folder are reported in the same
  synchronous call, and the async iterator consumed at `packages/core/src/watch.ts:131` resolves on
  `once('change')`, so it keeps only the first event of that burst. Read in Node 24.22.0's bundled
  `internal/fs/recursive_watch` by the handing-over session, and checked by the method review.
- **Rule files.** Each is watched by path, non-recursively (`packages/core/src/watch.ts` lines 166-171 at 8595143).
  `fs.watch` follows the inode, so after a rename replaces the file the watch is left on the old one,
  and edits to the new file report nothing.
- **Why nothing caught it:** the watch tests never drive `watchAndRerun` against a real filesystem.

eess-mermaid's `--watch` goes through the same loop (`packages/mermaid/src/cli/watch.ts:22`), and its
file pattern does not match a bare folder name either; it was not measured.

## Fix

Not designed. Candidates from the handover: watch each rule file's folder and filter by name, or
re-arm the watch after a `rename`; treat a folder event as a change; consume the recursive watcher
through its `'change'` listener, which keeps every event.

## Verification

- [x] Red first, through `watchAndRerun` on a real temporary folder with a recording callback: a
      folder holding a matching file moved into a watched folder schedules a run. It schedules none
      today.
      _Done-otherwise:_ eess-ts-native's `cli::watch::linux::tests::a_folder_that_came_or_went_is_a_change`;
      23 recorded `--watch` sessions, recorded again from eess with the fix, replay natively 23 of 23.
- [x] A folder moved out of a watched folder schedules a run. _Done-otherwise:_ the same.
- [x] After a rule file is replaced by a rename, a plain edit of it schedules a run. _Done-otherwise:_ the
      same sessions.
- [x] The same three through eess-mermaid's `--watch`. _Done-otherwise:_ eess-mermaid's `--watch`
      is core's `watchAndRerun` with its own file pattern.
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none

## Review, 2026-11-30

The method lens reviewed the first form of this record. Its one claim of its own, that a run after a
folder moved out still counted the folder's violation, was false: every run rebuilds the project from
disk, and the reviewer measured `0 failing` with the setup the record described, a tsconfig with `include: ["src"]`. (Without an `include` the moved folder is still in the project, and its violation is correctly reported at its new path.) It is removed; what
holds is that no run happens. Its Reproduction showed nothing when run as written, since every change
landed before the watch began; it is now a script that prints the table. "Until eess-ts restarts" was
too strong: the next source change re-reads the rule file.
