# native/: eess's native engine

Every rule eess runs is judged here, by one Rust engine per dialect on one native kernel
([ADR-025](../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)). The
packages under `../packages` write the rules and call the engine in-process through
`@nielspeter/eess-binding` (`../packages/binding`), whose library is built from `crates/eess-seam-node`.
eess-py (`../packages/py`) calls it through `eess-binding`, a Python wheel built from `crates/eess-seam-python`.

## What lives where

| folder                                           | what                                                                                                       |
| ------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| `crates/eess-kernel-native`                      | the kernel: filtering, baselines, waivers, reporting                                                       |
| `crates/eess-ts-native`, `-md-`, `-mermaid-`, `-gherkin-`, `-py-`, `-crossvalidate-native` | one engine per dialect (the suffix names the language checked, never the implementation's) |
| `crates/eess-seam`                               | the seam of strings every host calls (`judge(request) -> answer`, the plan format `eess-plan/1`)           |
| `crates/eess-seam-node`, `crates/eess-seam-python` | the seam as a Node library (napi-rs) and a Python module (PyO3); nothing goes to PyPI yet               |
| `vendor/regress`, `crates/eess-md-native/vendor/markdown`, `crates/eess-py-native/vendor/ruff` | third-party crates, patched (each patch marked `eess-native patch N` / `eess-md-native patch N` / `eess-py-native patch N`), with their licences; not ours: no lints, no formatting |
| `api/`                                           | each dialect's rule-writing API as data (`eess-api/1`), from which every host's builders are generated: `npm run generate:api`, held by `npm run check:api` |
| `conformance/`                                   | eess's own tests recorded as data: the regression suite (below)                                            |
| `ci/`                                            | the checks of a built library: what it needs from the machine, and the load-and-judge smoke tests         |
| `code-quality/`, `code-coverage/`                | the ratchets: curated lints and duplication, and coverage, each against a baseline; CI divides the coverage run over machines (`code-coverage/parts.mjs`) |

The toolchain (`rust-toolchain.toml`), the denied lints (`[workspace.lints]` in `Cargo.toml`,
test allowances in `clippy.toml`) and the licence policy (`deny.toml`) are this folder's; the rules
for working here are in the repository's `CLAUDE.md`, "The native engine".

## Running the cases

The recorded answers are stock eess 8595143's (`conformance/SCHEMA.md`). The runners read that eess
from `eess-stock` here (ignored by git), or from `EESS_ROOT`. Keep the clone outside the checkout and
link it: `check:corpus` indexes every file under the repository that is not behind a link, and a
second copy of eess's tree in it makes the corpus's code pointers ambiguous.

```bash
git worktree add --detach ../eess-stock-8595143 8595143
(cd ../eess-stock-8595143 && npm ci && npm run build && npm rebuild)
ln -s ../../eess-stock-8595143 native/eess-stock
cd native && cargo test --workspace
```

The runners compare the answers, not where they were recorded. Stock's clone stood seven folders
deep, under no folder whose name starts with a dot: a path that climbs out of the clone to the root
is compared as the absolute path it names, and a glob over paths no disk is read for is judged with
the clone at a place of that shape (`conformance/replay/place.rs`), so a clone and a checkout at any
place give the same comparisons. The runners stage their cases outside the repository, whose
`check:corpus` indexes every file in it: in `eess-native/<hash of the checkout's path>` in the
user's cache folder (`XDG_CACHE_HOME`, or `~/.cache`), or where `EESS_NATIVE_SCRATCH` says
(`conformance/replay/scratch.rs`). Where the stage sits, under a folder whose name starts with a
dot or not, changes no answer: a path glob reads no folder above the project.

**The replays through the Node host want the temporary folder to be `/tmp`.** Some of their recorded answers name the file a case
wrote there (`/tmp/eess-md-host-scenario-…`), and Node takes the folder from `TMPDIR`. With `TMPDIR` set to another folder, 14 answers
of `conformance/replay/md-host-cases.mjs` differ by that path alone, which reads as a change of the engine and is none: run it as
`env -u TMPDIR node native/conformance/replay/md-host-cases.mjs …`.

A few case files stayed in the eess-rust lab, because their answers name the machine they were
recorded on or an adopter's projects: `conformance/cases/left-in-lab.json` lists each with why, and
its runner says it was not replayed.

## "finding NNNN"

The engine was built and proven against eess 8595143 in the eess-rust lab, a repository of its own.
Its code, cases and known-difference lists cite the lab's records as "finding NNNN" (about two
thousand citations): those numbers name lab records, not this repository's bugs, plans or
proposals, whose numbers overlap them. `conformance/lab-records.json` holds each lab record's state
as of the lab commit this tree was cut from, which the runners read where a known difference or a
decided answer cites one. A path under `proto/` or `.harness-data/` in a comment names the lab too.
New work here cites this repository's own records.
