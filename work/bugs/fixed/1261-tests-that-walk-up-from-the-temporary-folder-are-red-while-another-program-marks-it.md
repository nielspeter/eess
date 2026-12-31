# Bug 1261: tests that walk up from the temporary folder are red while another program marks it

## Status

- **State:** Fixed — 2026-12-30, on `a-missing-target-is-declared`: three places in the tests; no code of eess changes. Two tests stay exposed, see Closing.
- **Severity:** Low: no verdict of eess, and CI's machines have no such program. A developer reads a red that no change
  caused, and that is gone on the next run.
- **Origin:** self-found: `function_cases` was red once in a run of eess-ts's crate, and green on the next.
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`cargo test -p eess-ts-native`, once on 2026-12-30:

```
generateBaseline                      5      4         0         4         1  eess_kernel::baseline::dialect::generate_baseline
3 judged cases differ and are not in known-differences.json: ["generateBaseline 317038f872a0", "generateBaseline 3f5a8941fa64", "generateBaseline 81b0735eecda"]
```

(The fourth has a decided answer, which it did not give either.) Later the same day
`a_checkout_under_a_folder_named_like_the_glob_answers_as_elsewhere` of `vacuity.rs` was red once, in another worktree.
[Plan 1203](../../plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md) had met it as
"stores relative paths" of `packages/ts/tests/helpers/baseline.test.ts`.

## Root cause

A baseline's root is the nearest folder, from the baseline's own upwards, that holds a `.git`. These tests make their
folder in the system's temporary one and mark no root in it, so the walk goes on to `/tmp`. The two lines that show who
marks it: a script that looked at `/tmp` every 10 ms printed the folder's device and inode, and the entry that a coding
agent's sandbox keeps of what it makes.

```
14:11:31  /tmp/.git is 49:1840340
          /tmp/codex-bwrap-synthetic-mount-targets-1000/object-49-1-49-1840340/name says .git
```

That sandbox makes an empty `/tmp/.git` for each command it runs, and removes it: 175 were seen in 18 minutes, and each stood for 0.05 to 0.51 seconds. Two runs of the tests at once share no path: each folder has the process's number
in its name.

With a `.git` that stays in the folder that `TMPDIR` names, the same is red on each run:

- `function_cases`: the same row and the same three keys. A `package.json` there does it too.
- `vacuity.rs`: six tests, of 446 of the crate.
- `baseline.rs` of the kernel: `a_counted_baseline_is_rooted_at_a_python_project_and_holds_no_path_of_this_machine`, of 344.
- `packages/ts/tests/helpers`: "stores relative paths". The other vitest files that write a baseline are green (422
  tests), and so are the kernel's (403) and the tests of eess-py's crate (108).

## Fix

- A test that is not about finding no root has a repository of its own: `fixture()` of `vacuity.rs`, and "stores relative
  paths".
- The recorded cases found no root, so their answer is the one given while no `.git` lay above, looked for before and
  after the call. A `.git` that stays is red after five seconds, and the message says so.

## Closing

Each mended place was run as a program of its own, `TMPDIR` at a folder where a script made a `.git` and removed it, there
for 60 ms of every 150. `function_cases` was green in 6 of 6 runs, and with a `.git` that stays it is red with the message.
`vacuity.rs` was green in 4 of 6, and red only in the walk test below; with a `.git` that stays one of its tests is red,
where six were. "stores relative paths" is green with one that stays.

What it leaves, each exposed for the milliseconds that it runs:

- `a_walk_that_gave_up_says_so_and_names_what_consumed_it_first` counts the entries of a folder as eess-ts's recorded
  answer does, and a `.git` would be one more.
- The kernel's `a_counted_baseline_is_rooted_at_a_python_project_and_holds_no_path_of_this_machine` asks in several places
  what is found where nothing is marked.
- `function_cases`, by a `package.json` in the temporary folder. The sandbox makes none.

A run with `TMPDIR` at a folder outside `/tmp`, with no repository above it, is exposed to none of this.
