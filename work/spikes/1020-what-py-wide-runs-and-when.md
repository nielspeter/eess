# [Spike 1020](./1020-what-py-wide-runs-and-when.md): what `py-wide` runs, and when

Run 2026-12-26, time-boxed to two hours, on `eess-py-tooling`, cut from `eess-py` at f35bf94a. It is the spike that the row of
task 65 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) asks for before its build. The
question: the wide comparison holds eess-py's engine to the reference evaluator over real projects with their packages
installed. What must a job download and install to run it, how long does that take from nothing and from a cache, what makes
it red, and is it a check on pull requests or a run on a schedule?

**Answer: a run on a schedule, in a workflow of its own, and no check a merge needs.** It runs `wide_rules.py compare` on
3.12 and 3.15 each week, when asked, and on a pull request only where that changes the comparison itself (its recorders, its
recorded counts, the workflow). Three measurements decide it, each enough alone:

1. **It takes too long for a pull request.** From a cache, with the engine built, the steps took 36 min on four cores of this machine while it was quiet; from
   nothing, about 52 min. A pull request should not wait more than about five.
2. **Its counts move with every change to the engine**, by design: they are held until `--update` records them on purpose. As
   a check on every pull request that touches the engine it fails each that did not record them again, and recording them is
   a run of the whole comparison.
3. **One of its inputs is the machine**, so the counts recorded on one machine are not known to be another's
   ([bug 1021](../bugs/1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md)). Until that is closed, a red run
   on a runner may be no difference between the engine and the evaluator at all.

The lesson of 2026-12-23 is the measure: a step of a pull request that drew a new seed on every run failed seven pull requests
for defects none of them had caused, and was taken out of the gate. A check a merge needs is red only by what the pull request
changes.

## What is there already

- **A job of `ci.yml`** runs on a pull request, is filtered by the `changes` job's outputs, and joins the `needs` of the one
  summary check, `native`. Its Rust is `./.github/actions/rust` (the pinned toolchain, Swatinem's cache keyed by job, the
  crates fetched); its Python is `actions/setup-python`; uv is `pip install 'uv==0.13.1'` (`py-tests`).
- **The random step** (`native-test (py)`) runs one written seed, with the reason beside it, and says that the search is not
  CI's "until it has a schedule of its own". `py-wide` is the first workflow of this repository on a schedule.
- **The comparison refuses what is not pinned**: `wide.py clone` checks each project's commit, each venv carries a
  fingerprint (the interpreter to the patch, uv, the lock or the requirements and their date, the commit) and `compare`
  refuses a venv made from other inputs, and `--only` is refused where `CI` is set.

## Method

- **The steps as the workflow writes them**, taken out of `.github/workflows/py-wide.yml` by a script and run in its order,
  as a user with an empty home (no uv cache, no interpreters, no projects), through the queue that gives a command four
  cores of this machine's twelve, which others were using. The actions were stood in for: the checkout is the worktree,
  `setup-python` a venv of CPython 3.12 first on the `PATH`, the Rust action this machine's toolchain, and the cache the
  folder the run before left.
- **Once from nothing, once from the cache.** The run from nothing stopped in its venvs (below); it was run again from that
  step with the cure, so the venvs' time from nothing is the first run's and the rest is the second's.

## Measured

What the job downloads and installs, each pinned:

| what                                      | pinned by                                                                              | size or count                   |
| ----------------------------------------- | -------------------------------------------------------------------------------------- | ------------------------------- |
| uv                                        | `0.13.1`, in the workflow                                                              | 17 MB                           |
| CPython 3.12.15 and 3.15.0                | to the patch, in the workflow, as uv installs them: the builds the counts were made on | 69 MB                           |
| six projects, shallow clones              | by commit, `wide.py`'s `CORPORA`; `clone` refuses another                              | 6 clones                        |
| 52 venvs: 26 projects on two Pythons      | each lock (`uv sync --frozen`); Django by `EXCLUDE_NEWER`, a date; and **the machine** | 3.2 GB with the clones          |
| uv's own cache, while the venvs are made  | not kept by the job                                                                    | 2.4 GB                          |
| the engine, `eess-seam`'s example `judge` | `native/Cargo.lock`, `--locked --offline`                                              | the whole seam, profile `quick` |

How long, on four cores of this machine:

| step                                          | from nothing                                | from the cache           |
| --------------------------------------------- | ------------------------------------------- | ------------------------ |
| uv and the two interpreters                   | 9 s                                         | 2 s                      |
| the six projects                              | 19 s                                        | 0.1 s (commits checked)  |
| the venvs                                     | 717 s, red on uv's lock; 352 s made again   | skipped                  |
| the engine built                              | 202 s                                       | 0.5 s (nothing to build) |
| `wide_rules.py compare`, both Pythons, 4 jobs | cut off after 23 min, not counted           | 2,173 s                  |
| together                                      | about 52 min, with the comparison's 2,173 s | 36 min                   |

The comparison's 2,173 s are CPython's facts of the five projects (398 s on 3.12, 385 s on 3.15, four jobs side by side),
then each rule by the engine and by the evaluator; Django's two jobs are the last to end. The row of task 65 says "4 min for
both interpreters": that was measured when the comparison held fewer rules, and is not its time now. The run from nothing was
on a machine others were loading (a load of 16 to 20 on 12 cores), and its comparison was cut off when the session ended, so
its time is the cached run's, measured once, whole, on a quiet machine. A runner has four cores and is slower than this
machine's: its times are to be read from its first run, not from here.

## Findings

1. **A run from nothing was red by a timeout, not by a count.** The venvs are made four side by side; `zstandard==0.25.0`
   has no wheel for 3.15 and took 547 s to build; the other project that needs it waited for uv's lock, and uv gives up after
   300 s. The workflow sets `UV_LOCK_TIMEOUT` to an hour for that step, and the step was green.
2. **Making the venvs again costs 352 s where all of them are there**, for each lock that does not install is tried again.
   So the step is skipped where the cache was restored. The key of the cache is then the only check that the venvs are made from
   these inputs: `wide_resolve.py compare` reads their fingerprints, and `wide_rules.py compare`, which the job runs, does not
   ([bug 1022](../bugs/1022-the-wide-comparison-of-rules-knows-not-whose-venvs-it-reads.md)).
3. **The venvs are saved before the comparison**, so a red comparison keeps the venvs it was red on, and the next run is not
   from nothing.
4. **The machine is an input** ([bug 1021](../bugs/1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md)):
   20 of the 26 venvs on 3.15 are bare because a package does not build here, three of them for a header this machine lacks,
   and Django's MySQL driver installs only where MySQL's library is. The cache's key therefore names the runner's image
   (`ubuntu-24.04`, not `ubuntu-latest`).
5. **The comparison itself draws nothing**: no seed, no clock in what it holds. Its times are printed and not compared.
6. **The comparison is red on `eess-py` as it stands** (at 6cb34f89), and not by a difference: the engine and the evaluator
   agree on all 192 rule lines of both Pythons, what loads agrees, the standard library's names agree. Six counts are not the
   recorded ones, all of cycles: Django's `no import cycle` gives 1,711 findings where 1,707 are recorded, on both Pythons,
   and the installed packages' causes of cycles differ for four packages (`pydantic_ai` 347 for 346, `setuptools` 259 for
   258, `trio` 438 for 428, `regex` 1 for none). The counts were last recorded on 2026-12-23; 54 commits to the engine and the
   evaluator are merged since, one of them about what counts as a read in a cycle. The venvs made here hold the same versions
   of those packages as the ones the counts were recorded on. This is the second reason above, seen on the branch itself: a
   branch that changed the engine did not record the counts again, and no check said so.

## What is built

`.github/workflows/py-wide.yml`: one job, `py-wide (3.12, 3.15)`.

- **When:** Mondays 03:17 UTC, `workflow_dispatch`, and a pull request that touches the workflow. The recorders and the
  recorded counts were among its paths as first built; the review took them out until [bug 1021](../bugs/1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md) is closed, for a pull
  request that touches them could be red for the runner's sake. GitHub runs a schedule and a dispatch only from the default branch, so until `eess-py` is merged the
  pull requests are its only runs; the first is the pull request that brings it.
- **Which half binds** (after the review of #455): `compare` ends 1 where the engine and the evaluator differ and 3 where only
  a recorded count does. On a runner the first is red and the second a warning, the job green: the counts bind where they
  are recorded, until a run knows that its venvs are the recorded ones (that bug, above).
- **What makes it red:** a project at another commit; a venv that does not install for a cause other than "no wheel and no
  build"; the engine not building; a rule on which the engine and the evaluator differ; what
  Python has on a cycle as it loads a project, or a name of the standard library, answered otherwise; and any exit but 0 and 3. A count that is
  not `wide-expected.json`'s is a warning there, and red on the machine it was recorded on.
- **What it caches:** `~/.cache/eess-py-wide` (the clones and the venvs), under the image, uv, both interpreters and the hash
  of `wide.py` and `wide_resolve.py`, which hold every pin and say how a venv is made; and the Rust build, as every native job.
- **Not in `ci.yml`, not in `native`'s `needs`:** the plan's CI table and the entry of tasks 63 and 64 say it joins them. It
  does not, for the three reasons above.

## Recommended, not built

1. **Close [bug 1021](../bugs/1021-the-wide-comparisons-venvs-are-what-one-machine-could-build.md) and record every count
   again**, after the change to the engine that is in flight has landed: that change moves the counts anyway, so they are
   recorded once. Until then a red `py-wide` on a runner is read, not obeyed.
2. **`wide.py compare` (the facts) and `wide_resolve.py compare` (both resolution oracles) are not in the job.** The second is
   about 266 CPU minutes, most of it the executing oracle (the plan's entry of tasks 28 and 29), and its counts hold the bare
   venvs and the extras by name, which is that bug at its plainest. They join the same workflow as steps of their own once the
   venvs are the same on every machine; on a schedule their time is no objection.
3. **The search of `random_rules.py` with a drawn seed** has no schedule yet (`ci.yml` says so). This workflow is where it
   would go; it is not task 65's.

## Not measured

- **A runner.** Not by this spike: the first run is #455's. Its times, whether the cache of 3.2 GB restores faster than the venvs are made, and
  whether its venvs are this machine's, are the first run's to say.
- **Why `pydantic-core`, `jiter`, `tiktoken`, `ormsgpack` and `pyarrow` do not build on 3.15 here.**
- **macOS and Windows.** The comparison was only ever run on Linux.

## Artefacts (outside the repository)

The script that takes the steps out of the workflow and the two logs were kept in the session's scratch folder and are not
committed: the times above are what they gave.
