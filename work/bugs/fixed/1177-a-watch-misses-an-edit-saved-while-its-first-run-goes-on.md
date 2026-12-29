# Bug 1177: `check --watch` misses an edit saved while its first run goes on

## Status

- **State:** Fixed — 2026-12-29, on `a-watch-sees-an-edit-during-its-first-run`: the watchers are set before the first run, which is a run like every other.
- **Severity:** High. **A false green, in released code** (each of the 36 tagged versions, 0.1.1 to 1.1.1, of eess-ts and eess-mermaid): `✓` stands over a file that breaks a rule until the next save.
- **Origin:** self-found · a test of the watch whose edit was missed now and then, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/b.ts` holds `export class Good {}`, and a rule says that every class is named `Good`. `npx eess-ts check arch.rules.mjs --watch` is started, and `export class Bad {}` is
saved before its first run has ended (eess-ts 1.2.0 as published, Linux, Node 24.22):

```text
eess-ts — watching for changes
✓ eess-ts — 2 rules across 1 file · 0 failing (910ms)
Watching for changes...
```

Nothing more is said. `check` run anew says `1 of 2 rules failing`. The same edit saved during any later run is seen: that run says `✓`, and one more follows at once.
The [docs](../../../docs/cli.md#watch-mode) promised it of every run: "Queues re-runs if a change arrives during an active check".

**An error of the first run was dropped too.** With `--baseline` naming a file that is not JSON, `check` fails, and `check --watch` said `Watching for changes...` and nothing else.

## Root cause

Each command line made its first run itself, and called `watchAndRerun` when that had ended (`packages/ts/src/cli/index.ts`, `packages/mermaid/src/cli/index.ts`). The kernel's
`RunScheduler`, which remembers a change that comes during a run and prints a run's error, was made only then. The first run's own `catch` printed a refusal of the engine
and nothing else ([bug 0676](./0676-watch-misses-folder-moves-and-edits-after-an-atomic-rule-save.md) mended two other edits a watch missed).

## Fix

`watchAndRerun` takes `runFirst` (`packages/core/src/watch.ts`): it sets its watchers, then makes the first run through the same scheduler, with nothing cleared and no change named.
A change meanwhile is run for when that run ends, and an error is printed as any run's is. Both command lines use it, and their own first run is gone. What a watcher fails with is
still said below the first run's findings.

A watcher is live as soon as it is made: an edit in the same turn of the event loop was seen 20 times of 20, in a folder watched with its subfolders and in one alone (Linux).
Ctrl-C ends the first run at once, as before: the watch answers it itself only from the end of that run.

**A known limit.** A rule file that writes a watched file on every run keeps the watch running without end, now from the start, where it did from the first edit on before (24 runs in 6 s without an edit,
where eess-ts 1.2.0 made one). `docs/cli.md` says so, with the way out: write only when the text differs, or outside `watchDirs`.

An older dialect on this kernel does not ask for `runFirst` and watches as it did: eess-ts 1.2.0 was run on it.

## Verification

- [x] Red tests written first, through the commands themselves: `packages/ts/tests/cli/watch-sees-an-edit-during-the-first-run.test.ts` (a source file, the rule file, an error of the first run; Ctrl-C ends that run, red where the watch's own handler is set before it) and `packages/mermaid/tests/cli/watch-sees-an-edit-during-the-first-run.test.ts`. A rule of the first run saves the edit, so no clock decides whether it is in time. The command's stdout and stderr go to one file, so the order read is the order written; as two pipes, two of these tests failed where the reader stood still for four seconds.
- [x] The scheduler alone: `packages/ts/tests/cli/watch.test.ts`.

Deferred: none
