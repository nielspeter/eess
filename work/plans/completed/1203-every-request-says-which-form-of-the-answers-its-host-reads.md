# Plan 1203: every request says which form of the answers its host reads

## Status

- **State:** Done — built 2026-12-30 in one pull request into `eess-py-next`, and closed with it.
- **Priority:** High — an older dialect on a newer engine can pass a rule falsely, and nothing in a request tells the
  engine which one asks. Each release without the number is one more that cannot be told apart.
- **Effort:** Small — one pull request, half a day.
- **Created:** 2026-12-30
- **Context:** the first step of
  [spike 1173](../../spikes/1173-an-older-dialect-on-a-newer-engine.md)'s recommendation, its second choice with its
  check, which was decided for on 2026-12-30 under the owner's delegation. The rule is
  [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3, amended with this
  plan. The check in CI, the spike's second step, is a plan of its own, a Draft:
  [plan 1204](../1204-published-releases-of-each-dialect-run-on-the-trees-engine.md).

## Problem

A dialect takes a range of the kernel, and the kernel pins its engine exactly, so a dialect runs on engines newer than the
one it was built with. What the host **sends** names its version, and an engine refuses one it does not know. What the
engine sends **back** has none. In
[bug 1170](../../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) that let a rule pass
falsely, and two answers stay wrong there for good, because an engine cannot tell eess-ts 1.1.0, which misreads them, from
1.2.0, which reads them right.

## Decisions

- **A member of the envelope, `answers`: a whole number from 1, counted for each dialect by itself.** Beside `version`,
  which says what the request is written in, it says what the host reads. It is described once,
  in [`native/conformance/SCHEMA.md`](../../../native/conformance/SCHEMA.md), "The form a host reads", with when it is
  raised.
- **The package that reads the answers says it, and the kernel never says it for one.** In Node the kernel writes every
  dialect's request. A number of the kernel's own would come from the newest package of the installation and speak for an
  older dialect, which is the very mix it is to tell apart. So a dialect asks by its name **and** its number together
  (`NativeAsker` in Node, `Asker` in Python). A dialect released before this names itself by its name alone, and its
  requests go out with none.
- **A package that reads another dialect's answers itself says that number too.** eess-ts and eess-py each read one of the
  kernel's (`derived`).
- **One writer in each language** (`requestOf` in `packages/core/src/native-seam.ts`, `Asker.request` in
  `packages/core/python/src/eess/_engine.py`). Six places in Node and fourteen in
  the Python packages wrote an envelope by hand. They ask it now.
- **Every dialect starts at 1**, which is what the engines write today. A request without a number is read as 1 as well: a
  host released before this.
- **No engine reads it yet, and none checks it**, so the engine is not changed. What an engine does with it comes with the
  first change that needs a second form
  ([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clauses 3 and 5).

## Tried first: a released engine takes a member it does not know

The mix this is to mend, an older dialect on a newer engine, sends no number, and a new dialect cannot be installed on these engines
unforced: its floor is the kernel released with it, which pins its own engine. The trial shows that the number does no harm where
somebody forces it ([bug 1205](../../bugs/1205-an-older-kernel-forced-under-a-new-dialect-names-the-wrong-remedy.md) is what Node says of
an older kernel there). Each request of these suites was sent twice, as it
was and with `"answers": 1` in it, to the libraries published as 1.3.0 and 1.4.0 (npm and PyPI, linux-x64):

| what was run, on each engine                                                         | requests | with the member and without                       |
| ------------------------------------------------------------------------------------ | -------: | ------------------------------------------------- |
| this tree's Node hosts, by the suites of the five small packages                     |   16,439 | the same tests pass, the same requests are judged |
| this tree's eess-ts, by its builders', helpers', smells', graphql and presets' tests |    7,045 | the same                                          |
| each release's five small Python packages, by their own tests                        |    9,660 | the same                                          |
| each release's eess-py, by its own tests                                             |    1,621 | the same, in one process (below)                  |

Some tests of this tree's Node suites fail on a released engine, which lacks what the tree has mended since, and the same
ones fail both ways. The counts differ only in what is released as an object is collected.

eess-py's own tests were run by four processes at once, and there two more failed with the member on 1.4.0, and eight more on 1.3.0.
Neither is the member's doing:

- One test writes a `.pth` line into the environment that the four share, and seven of the ten failures name that line. The test
  itself fails when another interpreter of the environment ends while it runs. Alone in an environment of its own it passed
  eight times of eight with the member and eight of eight without, on each engine.
- The baseline test fails while a `/tmp/.git` stands, which another program on the machine made and removed. It failed the same way
  without the member, and so did eess-ts's.

In one process the files that hold the rest pass on both engines, with the member and without.

## The task

| what                                                                                                                                                                                                                                                                             | proves                                                                                                                                                                                                                                                   |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| the number described in the schema and in `SCHEMA.md`; one writer in each language; each package's own number, read from one place; [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) amended in clauses 3, 5 and 14, with three rows | red first in both languages: every request of every host's own suite is watched, and one that says no number fails the test that sent it; the engine of this tree answers every request of the seam's schema test the same with the number as without it |

## Files changed

`native/conformance/eess-plan-1.schema.json`, `native/conformance/SCHEMA.md`,
`native/crates/eess-seam/tests/seam/plan_schema.rs`. Node: `packages/core/src/native-seam.ts`, `internal.ts` and
`matching.ts`; `packages/ts/src/native-asker.ts` and `packages/md/src/native-asker.ts` (new) and the files that ask;
`packages/mermaid/src/native.ts`, `packages/gherkin/src/native.ts`, `packages/crossvalidate/src/native/glue.ts`. Python:
`packages/core/python/src/eess/_engine.py`, `_cli.py`, `_kernel.py` and `internal.py`; `_runtime.py` of each dialect;
`packages/crossvalidate/python/src/eess_crossvalidate/_files.py`. The nets and their tests, below.

## Test inventory

| test                                                                                                                     | holds                                                                                                                                                                                            |
| ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `packages/core/tests/support/every-request.setup.ts`, named by all seven vitest configurations                           | each request a suite sends to the library, by whichever way it is asked, says a number                                                                                                           |
| `packages/core/tests/a-request-says-the-form-its-host-reads.test.ts`                                                     | the net sees a request that says none; the kernel says none for a dialect that names itself alone, and that request is answered the same; every vitest configuration names the net               |
| the types: `NativeAsker` is what a dialect asks by                                                                       | a site that names a dialect without its number does not compile (`npm run typecheck`)                                                                                                            |
| `packages/core/python/tests/support/every_request.py`, a plugin named by the `pyproject.toml` of all six Python packages | each request eess's own code sends to the library says a number                                                                                                                                  |
| `packages/core/python/tests/test_requests.py`                                                                            | the net sees one that says none, and it is answered the same; what an `Asker` writes; a folder that is named is all that is asked for; every Python package's pytest configuration names the net |
| `native/crates/eess-seam/tests/seam/plan_schema.rs`                                                                      | every request there is the schema's with the number as without it, and is answered the same                                                                                                      |

The nets do not see what a process that a test starts sends (a command line). It goes by the same one writer in each language.

**Red first**, the nets over the hosts as they were: in Node 2,503 of 2,626 tests of the six packages (eess-ts by its
builders' and smells' tests); in Python 527 tests of the five small packages, each
naming the dialect and the operation that said no number. **Broken in a copy**, each goes red: a host without its number, a request
sent as a module is imported (before any test), and a suite that does not name the net, in either language.

**As they were:** no recorded answer moves and no recorded plan. A plan compared between hosts, or with a recorded one, is the
request's `plan` and not its envelope.

## Limits

- **The two answers of
  [bug 1170](../../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) that stay wrong are not
  mended by this.** The releases that misread them send no number, and neither does any later one before this, which reads them right.
- **The kernel's code reads part of a dialect's answer** (in Python every receipt; in Node those of eess-ts and
  eess-crossvalidate, and the whole `rule` answer of eess-mermaid and eess-gherkin). The number speaks for that part too, so the kernel will have to read each form a dialect names. It reads one
  today, and there is one.
- **Two findings that eess-ts gets from the kernel go by the kernel's number** (`nativeKernelCall` and `nativeKernelDecided`,
  which hand on the engine's answer as it came). A kernel that raises its own number has to hand on what it did before;
  `SCHEMA.md` says so, and nothing checks it.
- **A number that is wrong is not seen**: a host that reads an old form and says a new one. The nets see only that one is
  said. What finds that is
  [plan 1204](../1204-published-releases-of-each-dialect-run-on-the-trees-engine.md)'s check, over the answers themselves.

## Out of scope

- The check in CI: [plan 1204](../1204-published-releases-of-each-dialect-run-on-the-trees-engine.md).
- The engine's reading of the number, its table of what each one holds, and the refusal. The spike asks for them "from the first
  change that needs it, and not before", so they are part of that change, whichever it is, and not a phase of a plan that
  would stay open for it. [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  holds the rule, its row `pending`.
