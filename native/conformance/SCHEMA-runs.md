# The run cases — schema `eess-run-cases/1`

A case is a staged directory and one or more runs of a native binary in it, each compared with what
the REAL eess answered for the same input: its command line's stdout, stderr and exit code, or the
JSON the harness's JavaScript side printed for a package function. They are what the comparison
harness (`proto/eess-native/harness/run-all.sh` and the scripts it runs) compares, recorded so that
`cargo test` replays them with no Node. The recorded answer is eess's and is never edited. (The gate
mutations have their own schema, `eess-gate-cases/1`, in `SCHEMA.md`.)

```
cases/mermaid/{model,cli,bridge}.json            record/mermaid.mjs     crates/eess-mermaid-native/tests/mermaid_runs.rs
cases/gherkin/gherkin.json                       record/gherkin.mjs     crates/eess-gherkin-native/tests/gherkin_runs.rs
cases/eess-ts-cli/cli.json                       record/ts-cli.mjs      crates/eess-ts-native/tests/cli_runs.rs
cases/crossval/crossval.json                     record/crossval.mjs    crates/eess-crossvalidate-native/tests/crossval_runs.rs
cases/crossval-spec/spec.json                    record/crossval-spec.mjs crates/eess-crossvalidate-native/tests/spec_runs.rs
cases/ts-projects/projects.json                  record/ts-projects.mjs crates/eess-ts-native/tests/project_runs.rs
cases/ts-loader/loader.json                      record/ts-loader.mjs   crates/eess-ts-native/tests/loader_runs.rs
cases/ts-identity/identity.json                  record/ts-identity.mjs crates/eess-ts-native/tests/identity_runs.rs
cases/eess-ts-cli-tests/init.json                record/ts-cli-tests.mjs crates/eess-ts-native/tests/cli_test_runs.rs
cases/eess-ts-cli-tests/commands.json            record/ts-cli-tests.mjs crates/eess-ts-native/tests/cli_test_commands.rs
cases/mermaid-cli-tests/cli.json                 record/mermaid-cli-tests.mjs crates/eess-mermaid-native/tests/cli_test_runs.rs
cases/eess-ts-watch/watch.json                   record/ts-watch.mjs    crates/eess-ts-native/tests/watch_runs.rs  (schema `eess-watch-cases/1`, below)
.harness-data/slices/adopter-cases/ts-projects.json   (the adopter's cases: never in this repository)
cases/<dir>/known-differences.json               runs a native binary is known to answer differently, with the cause
cases/<dir>/*.suite.json                         what the recording saw: the clone's state, counts, sizes, times
record/runs-lib.mjs                              what the recorders share
replay/runs.rs                                   the replay, shared by the crates' tests through #[path]
```

## A case file

```jsonc
{
  "schema": "eess-run-cases/1",
  "suite": "<name>",                 // the known-differences key, and the staging folder's name
  "harness": "<the harness script whose comparison this is>",
  "implementation": "<crate>",
  "eess": { "commit", "staged": "every tracked file" | [paths], "dirty", "dirtyPackages"?, "dist" },
  "rootToken": "<ROOT>",
  "blank": { "pattern", "flags", "replacement" } | null,      // stderr, for `blanked` runs
  "stdoutBlank": { "pattern", "flags", "replacement" },      // optional: stdout, for `blanked` runs
  "fileBlank": { … }?,                                         // a file a run writes
  "trees": { "<name>": { "files", "dirs" } }?,                 // shared by several cases
  "templates": { "<key>": "<text with <P0>, <P1>…>" }?,        // shared texts, filled per case
  "cases": [Case]
}
```

`eess.dist` is, per package the real code came from, the sha256 of its built `dist` (every file's
path and bytes, sorted) and the clone's `git status` when recorded: the real eess ran the clone's
build, which the commit does not pin when the working tree is dirty (finding 1102).

### Case

| field | meaning |
| --- | --- |
| `label` | unique in the file; a run is named `<label> · <run name>` |
| `eessAt` | the repository at `eess.commit` (`git archive`, hard-linked from one extraction) at this path in the case's folder |
| `trees` | `{ "<at>": "<name>" }`: the file's shared tree staged at `<at>` |
| `files` | `{ rel: { text } \| { base64 } \| { text, rooted: true } \| { template, fill } }`: `rooted` text has `<ROOT>` replaced by the case's folder; a template is the file's `templates[key]` with each `fill` placeholder replaced |
| `dirs` | folders to make (empty ones) |
| `links` | `{ rel: target }`: symbolic links; `<EESS>` in a target is the clone (its `node_modules`, which the recorded projects resolved their imports through) |
| `pins` | the projects outside the case the runs read (slice 4): `{ name, path, git: { commit, state: "clean" \| sha256 } }` or `{ name, path, tree: sha256 }`, `adopter: true` for an adopter's. Checked before the case runs: not as recorded fails; an adopter's project that is absent is not replayed, counted by name |
| `runs` | `[Run]` |
| `tests` | the eess tests the case replays, `[{ file, test }]` (cases/eess-ts-cli-tests: the `runInit`, `run(argv)`, `runCheck`, `runBaseline`, `runDoctor` and `runExplain` calls the tests made, `record/ts-cli-tests.mjs` says when a case names a test; cases/mermaid-cli-tests: the `run(argv)` calls of eess-mermaid's tests, `record/mermaid-cli-tests.mjs`); the scoreboard credits a test when every case naming it is identical. The other run cases have none: they are the harness's inputs. |

### Run

| field | meaning |
| --- | --- |
| `name` | the run's name (else its arguments) |
| `args` | the native binary's arguments, `<ROOT>` the case's folder |
| `cwd` | relative to the case's folder |
| `env` | variables set; the replay first removes `CI`, `GITHUB_ACTIONS`, `FORCE_COLOR`, `NO_COLOR`, `TERM` (the recorder cleared them for the real command too) |
| `compare` | below |
| `exit`, `stdout`, `stderr` | the real command's, `<ROOT>` for the case's folder |
| `file` | `{ path, text \| null }`: a file the run writes, compared after `fileBlank` (`null`: the real command wrote none) |
| `answer` | `json`/`value`: the JavaScript side's answer |

| `compare` | what is compared |
| --- | --- |
| `exact` | exit code, stdout, stderr |
| `blanked` | as `exact`, the native stderr blanked by `blank` first, and stdout by `stdoutBlank` when the file has one (the recorded ones were) |
| `trimEnd` | exit code, and stdout without trailing white space: as text (`stdout`), or by `stdoutSha256`/`stdoutBytes` |
| `json` | exit 0; stdout read as JSON equals `answer`, object keys in the recorded order (the harness compared `JSON.stringify` texts) |
| `value` | as `json`, key order not compared (the harness compared with `isDeepStrictEqual`) |
| `rules` | `check`'s report against a per-rule summary (below) |

An `answer` may hold hashed parts: `{ "$sha256", "bytes", "sorted"? }` stands for a value whose JSON
text (with every object's keys sorted when `sorted`) has that sha256; a larger object keeps its keys
and each value is kept or hashed in turn, so a difference is named down to the hashed part. When the
answer is an array, every element is compared and the count of differing ones is reported.

### `rules` (real projects)

The run is `eess-ts-native check <plan>`, whose stdout is `{ judged, skipped, findings }`. The run
keeps eess-ts's answer as `rules: { <id>: { count, sha256, orderSha256 } }`: per rule id, how many
findings and the sha256 of their 14 fields (`JSON.stringify([rule, ruleId, severity, element, file,
line, kind, message, because, suggestion, docs, codeFrame, measured, relatedFiles])`, each absent
value `null`), sorted by UTF-16 code units and joined by newlines, and of them in the reported order.
Each rule is one comparison, `<label> · check · <id>`: the count and the sorted hash must match (the
harness compares a rule's findings as a multiset); the order is noted, not compared. A rule the native
declines that `declined` lists (it declined it when recorded) is counted; any other decline fails.
`notCompared` counts eess-ts findings under ids no plan rule has and the native does not judge (the
harness skips them too). `truth` names the harness cache the answer came from, its time and sha256.

## Replaying

Per case: check the pins, stage the folder, run every run, compare. Runs go 12 at a time (RUNS_JOBS).
A comparison that differs fails unless `known-differences.json` (`{ "suites": { "<suite>": { "<key>":
"<cause>" } } }`; a list two case files of one suite share keys them by file instead, `{ "files": {
"<case file without .json>": { "<key>": "<cause>" } } }`) lists it; a listed one that is identical
now fails too (the list is a ratchet), and so does one whose key names no comparison of the case
file when every case was replayed, or a `files` key naming no case file (finding 0014). A
case that cannot be staged fails. Environment: RUNS_BIN (another binary for every run: how a red is
proved), RUNS_STAGE, RUNS_JOBS, RUNS_ONLY, RUNS_KEEP, RUNS_SHOW, EESS_ROOT; RUNS_ADOPTER_CASES for
`project_runs.rs`.

## Watch sessions — schema `eess-watch-cases/1`

`cases/eess-ts-watch/watch.json` holds `eess-ts check --watch` sessions (finding 3900): a small project,
the watch started on it, a script of file changes, and a signal that stops it. The file has `schema`,
`suite`, `harness`, `implementation`, `eess`, `rootToken` and `blank` as a run-case file does, and
`plans`: `{ <version>: <the rule file's plan text, { file, rules }> }`, one per text of the rule file
the sessions use. A case:

| field | meaning |
| --- | --- |
| `label`, `what` | the name (unique) and the kind of change |
| `files` | `{ rel: text }` under the case's folder (`p/` the project); the recorder also linked `p/node_modules` to the clone's |
| `plan` | the version staged at `plans/arch.plan.json` |
| `cwd`, `env` | as a run's |
| `args` | `{ eess, native }`: the real CLI's arguments and the binary's (`<ROOT>` the case's folder) |
| `steps` | `[{ actions, replan?, cycles }]`: the changes made one after another (`write`, `append`, `unlink`, `rmdir`, `mkdir`, `rename`, `chmod`, `touch`; paths under the case's folder); `replan`, the plan version the replay writes at once after them (a stand-in recording the rule file again); `cycles`, how many `Change detected:` lines there were once the step settled |
| `stop` | the signal sent once the last step settled: `SIGINT` or `SIGTERM` |
| `exit`, `signal`, `stdout`, `stderr` | the real CLI's, `<ROOT>` for the case's folder |

After the watch prints `Watching for changes...`, each step's changes are made (within 150 ms, else
the session is void and run again: a loaded machine stalled the script), then the driver waits until
every `Change detected:` has its `Watching for changes...` and nothing was printed for a while (the
recorder: 1.5 s, then 1 s quiet; the replay: until the recorded count is reached, then 750 ms
quiet). Compared: the cycles after each step, exit code and signal, stdout exactly, stderr after
`blank` (the summary's elapsed time). The recorder records every session twice and stops when the two
answers differ. `known-differences.json` lists a case by its label.

## Re-recording

Each recorder runs only the real side, against the clone as it is (HEAD, its built packages), and
writes its case files and suite file; run it when eess changes, then the replay. `ts-projects.mjs`
reads the harness's caches of eess-ts's answers: run `harness/eess-ts-native/run-everything.sh` first.
