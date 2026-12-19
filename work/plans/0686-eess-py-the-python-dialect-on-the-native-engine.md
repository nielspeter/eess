# Plan 0686: eess-py, the Python dialect on the native engine

## Status

- **State:** Ready — accepted by the owner on 2026-12-12 with
  [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) ("merge #359 and
  start the build"); the build started the same day with phase A's tasks 1 and 2. The owner decided
  on 2026-12-12 to build eess-py after the eess-rs spike (lab finding 6183), which follows the native
  1.0 release. This plan settles the three open decisions and the layout, and splits the build into
  tasks.
- **Amended:** 2026-12-12, with [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md), both accepted by the owner that day ("merge #363"),
  on the owner's goal of that day: "I want to be able to write pure Python for a Python project",
  and "the same for other languages we might add". Python now writes every dialect, from builders
  generated from one description per dialect: decision 4, sections G and H (tasks 75 to 91), tasks
  53 to 55 replaced, task 57 widened, and "Done", "Publishing" and "Out of scope" changed to match.
- **Amended:** 2026-12-13, on the owner's word that Python 3.15 is out: eess-py claims 3.12 to
  3.15, and its cases are recorded on CPython 3.12.15, 3.13.16, 3.14.8 and 3.15.0. 3.15 adds
  `lazy` imports (PEP 810), read as an import's `lazy` fact.
- **Implements:** [proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md), its asks A, C
  and E; B, D and F were rejected on its promotion, each with its reason there.
- **Priority:** Medium — extends reach: Python code joins the family. A green run means the same; there
  is more of it.
- **Effort:** Large — 100 tasks of about an hour each (the 74 accepted, 3 of them replaced, 17
  added by the amendment, tasks 92 to 95 by reviews, task 96 by a trial, task 97 with tasks 50 and 51, and tasks 98 to 103 by the audit of eess-py against the family), five of them spikes time-boxed at two hours: about 105 hours of building
  (Tasks, below).
- **Created:** 2026-12-12
- **Context:** the eess-py spike, lab finding 4125 (cited as "finding NNNN" as
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) cites the eess-rust lab's records), and the records it left: findings 4126 to 4137.
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) decided the shape (a native engine per dialect, rules written in the host language, one
  seam, one library per platform per host). [Proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md) and spikes
  [0417](../spikes/0417-which-engine-reads-python-for-eess-py.md) and
  [0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md) came before
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md): their engine (Python's `ast` run by a helper for a TypeScript dialect) is replaced by it,
  and their fail-closed criteria are carried into the Test inventory below. The amendment's
  evidence is the lab's findings 6220 (the polyglot spike: builders generated for Python, Rust and
  TypeScript from one description), 6221 (four TypeScript-shaped parts of `eess-plan/1`), 6222
  (eess's `check:corpus` driven from Python) and 6223 (the Python binding has no host call-back).
- **Decided here, each with its reason below and each overrulable:** the three open decisions of the
  spike (standard-library modules by name, roots from the Python builder, encodings other than UTF-8
  declined), drafted as [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) because the second one adds to what a host holds, which [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  rules; and the layout, the packaging, the proof and the CI below.
- **The owner's, and only the owner's:** accepting [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) or overruling it, and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)
  with this plan's amendment (both accepted on 2026-12-12); the PyPI account and its seven trusted publishers (Publishing, below);
  and when the build starts relative to other work.

## Problem

eess has no dialect for Python. A Python project cannot state its architecture in eess, and a
project with Python beside TypeScript cannot hold both halves in one family with one evidence
receipt. [Spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md)
measured where the existing Python tools pass when they should not: an import of a project module
that does not exist, a literal `import_module` target, a misspelt forbidden target.

The spike (finding 4125) showed the native route works: Ruff's parser, vendored, agreed with
CPython 3.14's `ast.parse` on every file of five real projects (4,751 files); 448,059 facts read
natively were identical to CPython's; native import resolution agreed with importlib on 33,151
imports up to three named causes; and reading every fact of Django took 0.288 s on one thread
against CPython's 2.961 s floor. What is hard is not parsing but the environment: which folders are
on `sys.path` for which file, and what the interpreter does at start-up. The spike left three
decisions open and nine gaps, and nothing of it is in eess yet.

**Amended 2026-12-12.** The plan as accepted gave Python builders for eess-py alone, so a Python
project that keeps its docs in Markdown, its specs in Gherkin or its diagrams in Mermaid still needed
Node and npm to state rules about them. The owner's goal is that a Python project needs only Python
("I want to be able to write pure Python for a Python project"), and that every host language eess
adds gets the same. Written by hand, that is about 460 API items and 48 option shapes per host
language, each change made once per host (finding 6220); [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) generates them instead.

## Decisions

### 1. A standard-library module no folder holds is known by name (finding 4129)

**Decided: yes**, as the spike does it. An import whose top-level name is in the host interpreter's
`sys.stdlib_module_names`, and which no folder holds, is a standard-library module, never "not
found". It never answers whether `from m import x` names a submodule.

**Why.** `os.path` and, in 3.14, `collections.abc` exist only because their parent puts them in
`sys.modules`; `msvcrt` and `winreg` have no file on Linux. A resolver that runs nothing cannot find
them, and neither can importlib's own non-executing finders. The corpus has 337 imports of the first
two and 2 of the last; by name they agree with `find_spec`, except the 2 Windows-only ones, which no
Linux interpreter imports and which are still standard library. Every rule proposed asks "standard
library, third party or ours?", never which standard-library file. Applied to the submodule question
the same fallback made over 1,000 wrong answers in a first try, so it is kept out of it. [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
clause 4.

### 2. The source roots come from the Python builder, each with its reason (finding 4130)

**Decided: the builder derives them; the engine takes them as given.** The builder reads the
project's `pyproject.toml` with `tomllib` and pytest's ini files as pytest does, and derives: the
project folder; a `src` layout its build backend names (setuptools `package-dir` and
`packages.find`, hatch's wheel `packages`); pytest's `pythonpath`; pytest's prepend rule (the first
folder up from each test file without `__init__.py`); and folders the caller names
(`project(".", script_dirs=["scripts"])`), with "given" as their reason. The engine never reads a
configuration file and never runs an interpreter. A file under two roots is named by the longest root
that holds it (pytest's reading), and the run says so.

**Why.** An import's meaning depends on the runner. With the project folder as its only root, 32 of
the Python adopter's 525 imports did not resolve; with the derived roots, only the 13 imports of
optional dependency groups that were not installed, and native agreed with both importlib oracles on
all 525. On the five public projects the derived roots gave the same agreement as roots set by hand.
`sys.path` must come from the interpreter anyway, the builder runs in it, and `tomllib` is the reader
pytest and the build backends use: a native TOML and INI reader would be two new crates to prove
against them, for no answer the host does not already have. A script folder cannot be told from a
package by reading it, so the caller names it. Because [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s target says anything else in a host
is a defect, this is drafted as [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clauses 1 and 2.

### 3. A source in an encoding other than UTF-8 is declined by name (finding 4128)

**Decided: decline.** UTF-8 (with or without a byte-order mark or a UTF-8 cookie) is read, and so is
an ASCII cookie over an ASCII body. Any other cookie declines the file as `encoding: <codec>` with
its remedy (convert the file to UTF-8, or leave it out of the project's files). A declined file is a
cause of every rule whose verdict it could change
([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), never examined as a
pass. Finding 4128 suggested decoding latin-1 too; that is not taken.

**Why.** One file of the spike's 8,636 needed another codec, and it is a Ruff test fixture written to
test a `latin` cookie. Counted again on 2026-12-12 over the five projects' installed packages and
CPython 3.14's standard library (a scratch count): 9,791 files, 138 with a UTF-8 cookie, none with
any other cookie, none whose bytes are not UTF-8. Each codec the engine decodes is one more table to
prove against CPython's; decoding in the host is reading, which [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) puts in the engine. The
decline is loud and its remedy is one command. Latin-1 is the cheapest to add exactly (one byte, one
code point) the day an adopter's file needs it. [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 5.

### 4. Python writes every dialect, from generated builders ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md))

**Decided** (amendment of 2026-12-12; [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) is the decision, this is its first build). A Python
project writes rules for eess-py, eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate in
Python, and runs them with Python alone: `pip install`, then `eess check <rules.py…>` or pytest. The
builders are generated from one description per dialect (`native/api/<dialect>.json`), extracted from
the TypeScript builders and gated against them; eess-py's description is its own source, since it has
no TypeScript builder. The generator (section G) comes before eess-py's builder tasks, so eess-py's
builder is its first Python output and tasks 53 to 55 are not written by hand and then thrown away.

- **What it takes beyond the builders.** `judge_with` on the Python binding (finding 6223: the
  binding has only `judge` and `clear`, so no caller's function can be called back; a 12-line lab
  patch made all 1,744 of `check:corpus`'s requests from Python with answers equal to Node's); one
  dispatcher of the engine's host calls; element views emitted from the dialects' interfaces; one
  command line for every dialect.
- **What a Python host refuses by name.** eess-mermaid's `mermaidParser()`, which asks the
  `mermaid` npm package; eess's own native Mermaid grammar is the default. eess-ts's type reads are
  the other refusal [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) names; eess-ts's Python builders are not in this plan (Out of scope).
- **The distributions.** One pure-Python distribution per npm package, named as it is without the
  scope: `eess` (the kernel's chain, the runtime and the `eess` command), `eess-md`, `eess-gherkin`,
  `eess-mermaid`, `eess-crossvalidate`, and `eess-py` as planned. Each pins `eess-binding` exactly,
  and each takes its version from its npm package's `package.json`, so a package has one version in
  both registries and `check:release` reads a change to its Python half as a change to it. A project
  installs what it checks, as on npm.
- **Speed is not a reason either way.** The same engine requests took 5.42 s from Python and 6.20 s
  from Node (finding 6222, median of 5 at a load of 8.6 to 9.5): the requests are the cost, not the
  host.

### Decided with them

- **One library per platform for every Python package, its own PyPI project.** The PyO3 seam ships
  as `eess-binding` on PyPI, as `@nielspeter/eess-binding` does on npm, at the same version; `eess-py`
  is pure Python and pins it exactly, as the kernel pins the binding. Bundling the library into
  `eess-py` would put a second copy into any process that later loads a Python builder of another
  dialect ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clauses 14 and 16: one library per platform per host, carrying every dialect).
- **Installing succeeds on every platform; judging only on the claimed ones.** Clause 11 asks that a
  project install where eess does not run, and clause 16 forbids a source distribution. So
  `eess-binding` ships the three abi3 wheels and one `py3-none-any` wheel holding only the loader,
  which refuses every request by "no library for this platform", naming the platform it found and
  the three claimed. Measured in a scratch spike on 2026-12-12 with four stand-in wheels of one
  version: pip 26.2.1 and uv 0.13.1 both chose the platform wheel on linux-x64-gnu (glibc 2.43),
  manylinux_2_28 aarch64 and macOS arm64, and the `py3-none-any` one on musl, Windows, macOS on Intel
  and a manylinux_2_17 machine (older than the glibc floor).
- **The cycle search lives in `eess-py-native`.** The kernel graph of [proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md)'s ask B stays its
  own work; rule 5 below needs only the resolved imports and whether each is deferred: inside a
  function, or `lazy` (PEP 810, 3.15).
- **Python type-level tests run under mypy `--strict`.** A Python project needs no Node; mypy is the
  reference checker and pip-installable. Tier-2 type reads stay refused by name until ty is stable
  ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).

## The layout in eess

| where                                        | what                                                                                                                                                                                                                                                                                                                           |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `native/crates/eess-py-native/`              | the engine: parser checks, the facts, scopes, the resolver, the rules; a command line `eess-py-native` for the cases and the wide comparison                                                                                                                                                                                   |
| `native/crates/eess-py-native/vendor/ruff/`  | Ruff 0.17.6 (commit `a7ba68b4919e56b6af949a42b2da38fe4eec67a9`): `ruff_python_parser`, `_ast`, `_trivia`, `ruff_source_file`, `ruff_text_size`, `ruff_unicode_names2` and its generator; excluded from the workspace like `markdown`; MIT, with Ruff's `LICENSE` (and `unicode_names2`'s two licences) shipped beside the code |
| `native/crates/eess-py-native/Cargo.toml`    | the patch list at its head, as eess-md-native lists `markdown`'s: `eess-py-native patch 1` standalone manifests, `2` `get-size2` removed (finding 4133), `3` the stack guard (finding 4126), each marked in the source                                                                                                         |
| `native/crates/eess-seam/`                   | a `py` feature in `default`, the `eess-py` dialect in the request dispatch and in `version()`                                                                                                                                                                                                                                  |
| `native/conformance/eess-plan-1.schema.json` | `eess-py` in the dialect list and its request (`project`, `files`, `environment`, `roots`, `rules`); additive, so no new plan version (the schema's own rule)                                                                                                                                                                  |
| `native/conformance/record/py/`              | the recorders, in Python: `parse.py`, `facts.py`, `scopes.py`, `resolve.py` (both resolution oracles), `rules.py` (the reference evaluator), `wide.py`, `wide_resolve.py` and `wide_rules.py`                                                                                                                                  |
| `native/conformance/cases/py-*/`             | the recorded cases and the committed corpus they were recorded on (below)                                                                                                                                                                                                                                                      |
| `native/crates/eess-seam-python/`            | becomes the `eess-binding` distribution: a maturin mixed project, the loader (today's `load.py`) as `python/eess_binding/__init__.py`, the extension as `eess_binding._native`; a second `pyproject` builds the `py3-none-any` wheel from the same loader                                                                      |
| `packages/py/`                               | `eess-py`, pure Python: `pyproject.toml` (hatchling, `requires-python >=3.12`), `src/eess_py/` (the builder, `_environment.py`, `_roots.py`, the terminals, the command line), `py.typed`, `tests/`, `README.md`, `CHANGELOG.md`, `LICENSE`, and a `package.json` (below)                                                      |
| `native/api/`                                | the descriptions, one `<dialect>.json` per dialect, checked in (task 75); eess-py's is its source                                                                                                                                                                                                                              |
| `scripts/api/`                               | the extractor, one emitter per host language, and `check:api`, the drift gate (tasks 75, 76, 79, 81)                                                                                                                                                                                                                           |
| `packages/<name>/python/`                    | the Python distribution of the npm package `<name>` (`core` as `eess`, `md`, `gherkin`, `mermaid`, `crossvalidate`): its `pyproject.toml` and its generated builders and views, checked in (tasks 82, 83, 89)                                                                                                                  |
| `docs/python.md`                             | getting started with eess-py                                                                                                                                                                                                                                                                                                   |

**Versions and changesets.** `check:release`, changesets, `check:spec` (the README Packages table)
and `write-readme-status` all read the packages under `packages/` by their `package.json`, and
`spec.rules.ts` reads one in every folder there. So `packages/py/package.json` is a private
manifest that carries no code: `{"name": "eess-py", "version": "1.0.0", "private": true}`. With it,
nothing in the gates' discovery changes:

- a change under `packages/py/` needs a changeset naming `eess-py`, as for any package;
- `changeset version` bumps it and writes its `CHANGELOG.md` (`privatePackages: { version: true, tag:
false }`, written out in `.changeset/config.json`); `changeset publish` and `publish.yml`'s npm
  loop skip it, because it is private and the loop names its packages;
- the wheel's version is stamped from that manifest when it is built, and its `eess-binding==` pin
  from `packages/binding/package.json`, as `build:native` stamps the library's version; a test fails
  when a built wheel says otherwise;
- `eess-binding`'s wheels take `packages/binding/package.json`'s version, so a change under
  `native/crates/` already needs the binding changeset that `check:release` asks for today
  (`BUILT_FROM`), and the PyPI and npm libraries of one release are the same version;
- `eess-py` joins the family at the family's next minor (1.N.0) and moves with it after. Its README
  row reads `1.N.x` like the others.

The Node library carries eess-py's engine too (clause 16: one library carrying every dialect); task 1
measures what that adds to it.

## The proof

There is no stock eess-py to record from, so every expected answer is Python's own, recorded by a
recorder under `native/conformance/record/py/`, as the spike's oracles did. No expected answer is
written by hand, and none is re-recorded from native. One exception, decided by
[spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md): the verdict (red or green, and the finding's kind) of each break-class rule case is
written by hand and reviewed, as new behaviour ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 7), because the reference evaluator
and the engine share the rule semantics a recorded answer would only repeat.

| what                  | oracle                                                                                                                                                                                                                              | where it runs                                     |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| valid or not, and why | `ast.parse` on CPython 3.12, 3.13, 3.14 and 3.15 (each grammar eess-py claims)                                                                                                                                                      | committed cases; the wide job on 3.12 and 3.15    |
| the facts             | `ast` and `tokenize` (`ast.get_source_segment` for annotation text)                                                                                                                                                                 | committed cases; the wide job                     |
| scopes and bindings   | `symtable`; how each name is looked up, from the compiled code (`dis`, never run; [spike 0693](../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md))                                                                       | committed cases; the wide job                     |
| resolution            | importlib's non-executing finders (`PathFinder._get_spec`) and `importlib.util.find_spec`, in the project's own venv                                                                                                                | committed cases on the fixture tree; the wide job |
| a rule's findings     | the reference evaluator (`rules.py`), the rule judged over CPython's facts in Python, plus one planted violation per rule kind ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 7) | committed cases                                   |
| the roots             | pytest itself: the paths it puts on `sys.path` at collection, read by a recording plugin                                                                                                                                            | the Python package's tests on fixture projects    |

**The committed corpus** is small enough to keep in the repository: Ruff's parser test resources
(565 files, 2.4 MB, MIT, licence kept), the spike's synthetic inputs (deep nesting, the four forms,
each cookie form) and its resolution fixture tree (a namespace package over two roots, a module
beside a same-named folder, a `.pyi`-only module, an `__init__.pyi`-only folder, a relative import
past the top). The runners replay these under `cargo test` as every dialect's do, with a
`known-differences.json` ratchet whose every entry names its record.

**The wide comparison** is the spike's, kept live: FastAPI 0.165.0, pydantic 2.14.4, Django 6.1.3,
attrs 26.1.0, all of Ruff 0.17.6's test resources, and, added on the owner's word on 2026-12-13,
LangChain at `langchain-core==1.9.4` (its `libs/`: optional dependencies behind `ImportError` and
`TYPE_CHECKING`, modules that import on first use through `__getattr__`, a monorepo of packages),
cloned at pinned commits, each with its own venv (`uv sync`, from task 28, which is the first to
need one), recorded with CPython 3.12.15 and 3.15.0 and compared with native in the same job: the
floor reads annotations otherwise than 3.14 on, which one version alone would not see (the
architecture review of tasks 17–19). It is too large to
commit (the recorded facts of Django alone are 26 MB), and recording it costs about two minutes.
Django's executing oracle runs with `DJANGO_SETTINGS_MODULE=test_sqlite` so its 428 test-package
imports are answered (finding 4135).

## CI

Path filters are job-level `if:` on the `changes` job's outputs, as `ci.yml` does for every native
job; `changes` gains a `py` output (`packages/py/`, `native/crates/eess-py-native/`,
`native/conformance/record/py/`). Each job joins the `needs` of the `native` summary check, so the
one required check covers them. Times are estimates from the spike's builds and the run of
2026-12-12 on this repository (`native-test` groups 4 to 8 min, `native-platforms` builds 7 to 13 min,
smoke jobs under a minute).

| job                                  | runs when        | what                                                                                                                                                                                                                     | estimate                               |
| ------------------------------------ | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------- |
| `native-test (py)`                   | `native`         | a fourth matrix group, `cargo test -p eess-py-native`: the parse, fact, scope, resolution and rule cases (no stock checkout needed)                                                                                      | 4 to 6 min                             |
| `native-lint`, `coverage`            | `native`         | unchanged; the new crate joins clippy, the quality ratchet, cargo-deny, the notices check and the coverage baseline                                                                                                      | + about 1 min each                     |
| `py-tests (3.12)`, `py-tests (3.15)` | `native` or `py` | `eess-binding` built for linux-x64 (`binding-quick`), `eess-py` installed beside it, pytest over `packages/py/tests` (builder, plan schema, environment, roots against pytest, terminals, command line), mypy `--strict` | 6 to 8 min each                        |
| `py-wide`                            | `py`             | the wide comparison: validity, facts and both resolution oracles over the six pinned corpora                                                                                                                             | 10 to 15 min (clones and venvs cached) |
| `py-no-node`                         | `native` or `py` | no Node on the image: the wheels installed from files into a venv; a Markdown, a Gherkin and a Mermaid rule in Python, and eess-py's dogfood rule, judged; fails if `node` is found                                      | 6 to 8 min                             |
| `native-platforms` build             | `native`         | as today, plus the `py3-none-any` `eess-binding` wheel and the `eess-py` wheel (built once, on linux-x64)                                                                                                                | + about 1 min                          |
| `native-platforms` smoke             | `native`         | as today, plus `eess-py` and the platform's `eess-binding` wheel installed from files into a clean venv on Python 3.12 and 3.15, one rule judged; the fallback wheel installed and its refusal read                      | + under 1 min each                     |

The longest job of a pull request stays `coverage` (26 min on 2026-12-12), so eess-py adds no wall
time to a pull request that touches `native/`; a pull request that touches only `packages/py/` runs
`py-tests` and `py-wide` (about 15 min).

```yaml
py-tests:
  needs: changes
  if: needs.changes.outputs.native == 'true' || needs.changes.outputs.py == 'true'
  name: py-tests (${{ matrix.python }})
  runs-on: ubuntu-latest
  timeout-minutes: 30
  strategy:
    fail-fast: false
    matrix:
      python: ['3.12', '3.15'] # the claim's floor and its highest (ADR-020 rule 5's reading)
  steps:
    - uses: actions/checkout@v6
    - uses: actions/setup-python@v6
      with:
        python-version: ${{ matrix.python }}
    - uses: ./.github/actions/rust
      with:
        cache-key: py-tests
    - run: pipx run 'maturin==1.16.0' build --profile binding-quick -o "$RUNNER_TEMP/wheel"
      working-directory: native/crates/eess-seam-python
    - run: |
        python -m venv "$RUNNER_TEMP/venv"
        "$RUNNER_TEMP/venv/bin/pip" install --no-index "$RUNNER_TEMP"/wheel/*.whl
        "$RUNNER_TEMP/venv/bin/pip" install -e 'packages/py[test]'
        "$RUNNER_TEMP/venv/bin/python" -m pytest packages/py/tests
        "$RUNNER_TEMP/venv/bin/python" -m mypy --strict packages/py/src packages/py/tests/typing
```

## Publishing

On a `v*` tag, `publish.yml` gains a `publish-pypi` job beside `publish`: it waits on
`native-platforms`, runs in the environment `release` (whose required reviewer is the release's
"go"), attests every wheel, and uploads by trusted publishing, with PyPI's attestations, skipping a
version PyPI already has, as the npm loop does.

```yaml
publish-pypi:
  needs: native-platforms
  runs-on: ubuntu-latest
  environment: release
  permissions:
    contents: read
    id-token: write # trusted publishing (no token)
    attestations: write # a build-provenance attestation per wheel
  steps:
    - uses: actions/download-artifact@v5
      with:
        pattern: native-*
        path: artifact
    - run: mkdir -p dist/py && cp artifact/*/out/wheel/*.whl artifact/*/out/py/*.whl dist/py/ && ls -l dist/py
    - uses: actions/attest-build-provenance@v3
      with:
        subject-path: dist/py/*.whl
    - uses: pypa/gh-action-pypi-publish@release/v1 # pinned by commit in the build task
      with:
        packages-dir: dist/py
        skip-existing: true
```

**What the owner sets up on pypi.org, once** (no secret, nothing on GitHub: the `release`
environment exists):

1. A PyPI account with two-factor authentication. Check that `eess-py`, `eess-binding`, `eess`,
   `eess-md`, `eess-gherkin`, `eess-mermaid` and `eess-crossvalidate` are free
   (`https://pypi.org/project/<name>/` answers 404); if one is taken, the owner picks the name and the
   build changes it in one place.
2. Account settings → Publishing → **Add a new pending publisher**, GitHub, for each of the seven
   names: **PyPI project name** `eess-py` (then each of the others), **Owner** `nielspeter`,
   **Repository name** `eess`, **Workflow name** `publish.yml`, **Environment name** `release`.
3. A pending publisher does not reserve the name; the first upload from the workflow creates the
   project. Unlike npm, no placeholder version is published by hand, so every version on PyPI comes
   from the workflow with its attestations.

Nothing is published by this plan's build until a release tag and the owner's go.

## Done

eess-py is done when all of these hold:

1. **The Python adopter's rule set** (finding 4125, step 5: nine numbered rules; twelve rule
   statements below, with rule 1's and rule 7's two halves and rule 4's subscript reads) is judged
   natively over the adopter's `backend/` with zero refusals, and every rule's findings equal the
   reference evaluator's over CPython's facts. The rules, with the adopter's module names replaced
   by their roles:

   ```python
   from eess_py import (calls, comments, except_handlers, files, functions, modules,
                        modules_named, project, references, variables)

   p = project(".", script_dirs=["scripts"])  # roots: ADR-026 clause 2

   # 1. public functions of the package are hinted; the tests are not
   functions(p).that().reside_in("app/**").and_().are_public().should().have_type_hints().check()
   functions(p).that().reside_in("tests/**").should().not_have_type_hints().check()
   # 2. the package never imports the scripts or the tests
   modules(p).that().reside_in("app/**").should().not_import(files("scripts/**", "tests/**")).check()
   # 3. only the database module imports the driver
   (modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
       .should().not_import(modules_named("psycopg", "psycopg_pool")).check())
   # 4. the environment is read only in the settings module, by call or by subscript
   (calls(p).that().reside_in("app/**").and_().do_not_reside_in("app/settings.py")
       .should().not_call("os.getenv", "os.environ.get", "os.environ.setdefault", "os.putenv").check())
   (references(p).that().reside_in("app/**").and_().do_not_reside_in("app/settings.py")
       .should().not_read("os.environ").check())
   # 5. no import cycle in the package; an import inside a function is excepted on purpose
   modules(p).that().reside_in("app/**").should().be_free_of_cycles(ignoring="deferred-imports").check()
   # 6. a broad except in the package is never silent
   except_handlers(p).that().reside_in("app/**").and_().catch_broadly().should().not_be_silent().check()
   # 7. the API contract has one home and one reader
   (modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/api.py")
       .should().not_import(modules_named("app.schemas")).check())
   (modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/schemas.py")
       .should().not_import(modules_named("pydantic")).check())
   # 8. settings fields are typed (pydantic-settings reads the hint)
   (variables(p).that().reside_in("app/settings.py").and_().are_class_fields()
       .should().have_type_hints().excluding("Settings.model_config").check())
   # 9. a `type: ignore` says why
   comments(p).that().are_type_ignores().should().have_a_reason().check()
   ```

   **What they find today.** The adopter's `backend/` has changed since the spike: 57 commits,
   108 files against 68, two new modules in the package. Measured on 2026-12-12 with the spike's
   prototype (rules 1 to 4) and with CPython's `ast` (5 to 9):

   | rule                              | at the spike (68 files)                  | today (108 files)                                                                                                                                                    |
   | --------------------------------- | ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | 1, the package's public functions | 266 findings                             | 328 findings (332 functions, 3 fully hinted)                                                                                                                         |
   | 1, the tests                      | 0 (299 functions, none hinted)           | 0 (562 functions, none hinted)                                                                                                                                       |
   | 2, 3                              | 0, 0                                     | 0, 0                                                                                                                                                                 |
   | 4, calls and subscript reads      | 6 and 4 (the reads need finding 4132)    | 6 and 4                                                                                                                                                              |
   | 5, cycles                         | 0 (one cycle, through a deferred import) | 0 (the same one)                                                                                                                                                     |
   | 6, silent broad handlers          | 0 of 15                                  | 1 of 20 (a deliberate one: its docstring says why)                                                                                                                   |
   | 7, the contract                   | 0, 0                                     | 0, 0                                                                                                                                                                 |
   | 8, settings fields                | not counted                              | 43 annotated, 1 not: pydantic's `model_config`, configuration and not a field, so the rule excludes it by name (the kernel reports an exclusion that stops matching) |
   | 9, `type: ignore`                 | none (the rule is vacuous)               | none (still vacuous)                                                                                                                                                 |

   Rules 1, 4 and 6 have findings, as they should. "Holds" means: judged with no refusal, findings
   equal to the reference evaluator's, and with the adopter's baseline (the kernel's) for rule 1's
   328, a waiver with its reason for rule 6's one, and rule 9 kept with the kernel's `expectEmpty`
   reading of a rule that may match nothing; then the run passes, and a violation planted for each
   rule fails it. The adopter's repository is not edited: the run is made on a copy, in the lab.

2. **eess's gates**: the whole chain of `validate`, the native jobs, `py-tests`, `py-wide` and the
   platform smoke on GitHub, green; every recorded case replayed with no unexplained difference;
   cargo-deny's licences and the notices current; the ratchets' baselines raised for the new crate
   by a deliberate edit; a mutation run of `eess-py-native` before the release, as for every crate.
3. **The documents**: `docs/python.md` (getting started: install, a first rule, the roots and how to
   name a script folder, what eess-py declines and what to do), the README Packages row for `eess-py`
   and its PyPI README, `RELEASING.md`'s Python section, and the native README's "What lives where".
4. **[ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s rows** move from `pending` to `gated` as their mechanisms land.
5. **Python writes every dialect, with no Node** (amendment, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)). Besides the Python
   adopter's nine rules, a Markdown rule (eess-md), a Gherkin rule (eess-gherkin) and a Mermaid rule
   (eess-mermaid), each written in pure Python, run in a venv on a machine image without Node: the
   `py-no-node` CI job (task 90), green, with the absence of `node` asserted by the job and a planted
   violation of each rule failing it. The Python builders write every recorded eess-md case's plan
   again, equal to the recorded one, and one plan per eess-gherkin and eess-mermaid builder method
   (task 82); and
   [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)'s rows that this plan builds move from `pending` to `gated`.

## Tasks

Each task is about an hour, ends green on its own, and says what it proves. Tasks 3, 52, 93, 95 and 98 are
spikes time-boxed at two hours that bring a design back for a decision before their build tasks
start. Tasks are built on the branch `eess-py`, a commit each, and reviewed there in groups of two to five tasks; nothing of eess-py merges into `main` until the plan is done, and then as one merge (the owner, 2026-12-12).

The amendment of 2026-12-12 appends sections G and H (tasks 75 to 91) rather than renumbering, so
the numbers already cited (tasks 1 and 2 are built) keep their meaning. Order: section G comes
before section E's builder tasks; tasks 81 and 82 take the place of tasks 53 to 55; task 84 comes
before task 58.

### A. The engine crate and its parser (10 tasks; finding 4125 estimated 2 days)

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | proves                                                                                                                                                                                                  |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | `eess-py-native` with Ruff's seven crates vendored (patch 1, standalone manifests), licences shipped, `Cargo.lock`, notices; parse one file                                                                                                                                                                                                                                                                                                                                                         | builds `--offline --locked`; `cargo deny` licences pass (the spike's lock, resolved against today's kernel, 85 packages, passed against `deny.toml` on 2026-12-12); the library's size before and after |
| 2   | patch 2: `get-size2` out of the vendored crates (finding 4133)                                                                                                                                                                                                                                                                                                                                                                                                                                      | the lock's crate count and the cold build time, before and after                                                                                                                                        |
| 3   | **spike, 2 hours:** the stack guard, Ruff's `stacker` feature (three crates) against a depth guard patched into the parser (none), on the seam pool's stack                                                                                                                                                                                                                                                                                                                                         | a design brought back: the three inputs of finding 4126, the deepest input each survives, crates and build time                                                                                         |
| 4   | build the chosen guard; CPython's limits (200 brackets, 100 indentation levels, 150 nested f-strings) as syntax findings; deeper input declined by name                                                                                                                                                                                                                                                                                                                                             | finding 4126's inputs answer as CPython's recorded cases say, with no abort                                                                                                                             |
| 5   | the three forms Ruff accepts and CPython refuses (finding 4127) as checks after the parse                                                                                                                                                                                                                                                                                                                                                                                                           | cases recorded on CPython 3.12 to 3.15                                                                                                                                                                  |
| 6   | `\N{…}` names checked against the host's Unicode version, from a table recorded from each interpreter's `unicodedata`                                                                                                                                                                                                                                                                                                                                                                               | a name newer than the host's Unicode is the syntax error CPython reports                                                                                                                                |
| 7   | the grammar of the host's version (3.12 to 3.15, through Ruff's target version; 3.15's `lazy` imports among it), type parameters' defaults (PEP 696, 3.13 on) and its `__future__` features among it ([bug 0692](../bugs/0692-eess-py-accepts-an-unknown-future-feature-cpython-3-14-refuses.md)), and the errors CPython's symbol table and compiler raise after parsing ([bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)); any other version declined by name | validity cases recorded on each of the four interpreters agree                                                                                                                                          |
| 8   | encodings (decision 3): UTF-8, BOM, cookies, an ASCII body under an ASCII cookie, a NUL byte; other codecs declined                                                                                                                                                                                                                                                                                                                                                                                 | each cookie form answers as CPython's recorded case                                                                                                                                                     |
| 9   | the parse recorder (`record/py/parse.py`) and the committed corpus (Ruff's parser resources, the synthetic inputs)                                                                                                                                                                                                                                                                                                                                                                                  | recorded on four interpreters, reproducibly                                                                                                                                                             |
| 10  | the parse runner (`tests/parse_cases.rs`) with its `known-differences.json` ratchet, and a chosen difference pinned in `decided.json` once [bug 0691](../bugs/0691-a-decided-answer-cannot-cite-this-repositorys-records.md) lets a pin cite this repository's records                                                                                                                                                                                                                              | every case replays; a planted difference fails it                                                                                                                                                       |

### B. The facts (11 tasks; finding 4125 estimated 4 to 5 days)

| #   | task                                                                                                                                                                                                                                                                                                                   | proves                                                                                                                                           |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| 11  | the five facts of the spike (imports, definitions, calls, `__all__`, comments), ported                                                                                                                                                                                                                                 | unit tests; the spike's fact shapes kept                                                                                                         |
| 12  | the facts recorder (`record/py/facts.py`, from the spike's) and runner                                                                                                                                                                                                                                                 | every committed file's facts equal CPython's                                                                                                     |
| 13  | `references`: each dotted name loaded, as written, with line and column (finding 4132)                                                                                                                                                                                                                                 | recorded from `ast`; the subscript reads of rule 4 are facts                                                                                     |
| 14  | `variables`: annotated and plain assignments at module and class level (finding 4137)                                                                                                                                                                                                                                  | recorded from `ast`                                                                                                                              |
| 15  | `except` handlers: the type as written, broad or not, the body's shape (passes, continues, returns a constant, re-raises, calls) (finding 4137)                                                                                                                                                                        | recorded from `ast`                                                                                                                              |
| 16  | type parameters (PEP 695) and `type` aliases (finding 4137)                                                                                                                                                                                                                                                            | recorded from `ast` on 3.12 to 3.15                                                                                                              |
| 17  | scopes, 1 of 3: module, class and function bindings; a class body's names hidden from its methods                                                                                                                                                                                                                      | recorded from `symtable`                                                                                                                         |
| 18  | scopes, 2 of 3: `global`, `nonlocal`, comprehensions, `lambda`, annotation scopes                                                                                                                                                                                                                                      | recorded from `symtable`                                                                                                                         |
| 19  | scopes, 3 of 3: a call's and a reference's qualified name through the binding CPython's compiled code reads ([spike 0693](../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md)); a `*` import, a relative `from` (task 24 fills it) and a name imported twice declined by name; a call's span left to task 43 | rule 4 reads an import as the import whatever else binds the name, and a local alone as none; each lookup and decline has a case on each version |
| 20  | the wide comparison script (`record/py/wide.py`, with the native example `examples/wide.rs`): clones at pinned commits, CPython 3.12.15 and 3.15.0, compare; the venvs come with task 28, the first to need one                                                                                                        | runs locally in about a minute and a half                                                                                                        |
| 21  | its first green run over the six corpora                                                                                                                                                                                                                                                                               | the spike's 8,636 files and 448,059 facts agree again, now with the new facts too                                                                |

### C. Resolution (8 tasks; finding 4125 estimated 3 to 4 days)

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | proves                                                                                                               |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| 22  | the request: `environment` and `roots` ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clauses 1 and 2) and `eess-py` in `eess-plan-1.schema.json`; the version's builtin names (`dir(builtins)`) among the environment, which clause 1 does not list yet: its amendment is owed and decided with clause 6 at the merge into `main` (the architecture re-review of task 19)                                                                                                                                                                                                                                                                   | the seam's schema tests accept it; an older library declines `dialect-not-in-this-binding`                           |
| 23  | the seam's `py` feature, the dispatch, `version()` naming `eess-py`; each eess-py request judged on a thread of its own with an explicit stack (2 MiB), whatever thread the host calls from and whatever `RUST_MIN_STACK` says, so the depth guard has the budget it was measured with ([spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md)); a panic inside the vendored Ruff code is the host's fault answer, not an abort: the host libraries are built to unwind (the `binding` profiles, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 15), only the command lines abort, as every dialect's do | a request reaches the engine through `judge`, from Node's and Python's libraries                                     |
| 24  | the resolver, ported: the three finders in importlib's order, namespace portions, submodules in the parent's locations, cached listings; it fills a relative import's `qualified`, which task 19 declines as `relative-import`, from the binding import (the architecture review of tasks 17–19)                                                                                                                                                                                                                                                                                                                                                                              | unit tests on the fixture tree                                                                                       |
| 25  | standard-library modules by name (decision 1)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | `os.path`, `collections.abc`, `msvcrt`; `from os import path` stays a file question                                  |
| 26  | the resolution recorder (`resolve.py`: the non-executing oracle and the executing one, `executing`) and runner, on the fixture tree                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | every fixture import as the non-executing oracle answers, and as the executing one but where a listed cause says why |
| 27  | meta-path finders and `.pth` import lines declined (finding 4136); dynamic imports and `__main__` declined                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | a fixture with a strict editable finder declines by its name, never "not found"                                      |
| 28  | resolution in the wide job, both oracles                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 33,151 imports agree up to the named causes                                                                          |
| 29  | Django's executing oracle with its settings and optional drivers (finding 4135)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | the 446 imports it could not answer are answered                                                                     |

### D. Rules on the facts (21 tasks, task 92 added after the review of tasks 33 to 37, task 93 after that of 38 and 39, tasks 94 and 95 after those of 40 and 41, and task 96 after the trial on a workspace; finding 4125 estimated 1 week)

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | proves                                                                                                                                                                                                                                                                                                                                                             |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 30  | the rule in the request (`id`, `subject`, `that`, `should`, `because`, `severity`); an unknown subject, filter, condition or option refused by name                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's refusals, each with a case                                                                                                                                                                                                                                    |
| 31  | the reference evaluator (`record/py/rules.py`): a rule judged over CPython's facts, in Python, never shipped                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | its answers on the spike's prototype rules equal the spike's                                                                                                                                                                                                                                                                                                       |
| 32  | the rule cases: a planted violation for each rule kind ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 7)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | each case fails when its violation is removed                                                                                                                                                                                                                                                                                                                      |
| 33  | `functions()` and `have_type_hints` / `not_have_type_hints`, the receiver rule; a condition written before `.should()` refused by name or counted by its phase, in the engine and the evaluator, and the evaluator writing each finding by its rule, file, element, line and message, as the runner compares them (the re-checks of tasks 30–32)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | rule 1's cases                                                                                                                                                                                                                                                                                                                                                     |
| 34  | the four options (`*args`, `__init__`'s return, exactly `Any`, public only); `Args::Options` names its keys and their types, so an unknown key is refused by name (the re-checks of tasks 30–32)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | the spike's counts on pydantic with and without them                                                                                                                                                                                                                                                                                                               |
| 35  | the filters: `reside_in`, `do_not_reside_in`, `are_public`, `are_methods`, `are_async`, `have_decorator`, `are_class_fields`; a `reside_in`, `do_not_reside_in` or `project(ignore=…)` glob that matches no file is the kernel's dead-glob finding with its on-disk diagnosis, carried in the answer ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) points 7 and 9; the reviews of tasks 30–32: no task held it)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | cases per filter; a dead selector glob and a dead `ignore` glob each a `breaks` case                                                                                                                                                                                                                                                                               |
| 36  | `modules()` and `not_import` / `only_import` with `files()`, `modules_named()`, `stdlib()`, `third_party()`; [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 7's findings for a target that names nothing, which the rule cases' `verdict_kind` tells from a cause as `target`, with one sabotage row that reds a hand-written verdict (the reviews of tasks 30–32); decided 2026-12-15 (the fix round of tasks 30–32): the walk does not follow a symbolic link to a folder and says so (walked there, left out with its count, or outside), since a file has one identity, its real path, and following one into the walked tree double-counts it and splits a cycle's nodes; an import resolved through a folder link maps to the walk's file where its canonical target is walked, and is otherwise a disclosed cause, never "outside the project" and never a pass (measured: one folder link to a package in the wide job's six projects, its target walked); `MadeValue` one or more of the four factories, checked as such; the rule's sentence carrying its target; a hand verdict carrying the `leftOut` its green rests on (the re-checks of tasks 30–32)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | rules 2, 3 and 7                                                                                                                                                                                                                                                                                                                                                   |
| 37  | imports a rule cannot judge (unresolved, optional, dynamic, declined) as undecided causes; `select`, refused until then, judged once a subject left undecided can be refused ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 6; the reviews of tasks 30–32); an unreadable folder a cause only where the path filters admit its path, as the spike says, where tasks 30–32 refuse the rule wherever it is, with a case for each ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | an unresolved import of the project is a finding ([spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md)'s first fail-open)                                                                                                                                                                                                         |
| 38  | `be_free_of_cycles(ignoring="deferred-imports")`: an import inside a function, or `lazy` as written or named in a literal `__lazy_modules__` (3.15)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | rule 5; the deferred cycle is found when not ignored; a cycle through a folder link found, by task 36's file identity (the re-checks of tasks 30–32)                                                                                                                                                                                                               |
| 39  | `calls()` `not_call` and `references()` `not_read`, through the scopes; a decline a cause only where some origin could match ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 4, through each resolution's `imports`); a plain alias (`alias = os.getenv`) followed and an opaque local kept as written, as eess-ts's `global_name` does, or the difference recorded with its reason; `builtins.open` and an unbound `open` one key, matched against the version's builtin names (task 22); whether a call never evaluated (`lookup` null) counts, and that a name rebinding a builtin at module level is read as a local; re-exports, receivers and defaults (`def f(getenv=os.getenv)`) named in its docs as not followed; an executing oracle for `qualified` (`sys.monitoring` call events on a committed runnable fixture) among its proof (the reviews of task 19)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | rule 4, both halves                                                                                                                                                                                                                                                                                                                                                |
| 40  | `except_handlers()` `catch_broadly` (judged from a handler's `catches` through the bindings in scope of task 19, so `from x import Exception` is not the builtin) / `not_be_silent`; each of `catches` holds its place, so the name resolves as a decorator's does; `except ERRORS:` where `ERRORS` is a tuple that an assignment gives is a cause, for which names it holds is not read, and not a pass: reading it was built, passed silent broad handlers twice, and came out (the reviews of tasks 40 and 41; task 95)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | rule 6                                                                                                                                                                                                                                                                                                                                                             |
| 41  | `variables()` `have_type_hints`, deciding whether names bound by `for`, `with` and `:=` at module or class level are variables (the facts leave them out); `comments()` `are_type_ignores` / `have_a_reason`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | rules 8 and 9                                                                                                                                                                                                                                                                                                                                                      |
| 42  | the kernel's report for eess-py: violations, `examined`, a vacuous rule, a declined file as a cause; `leftOut` printed (paths from the working directory, counts, linked packages) and eess-py's own diagnosis after the kernel's zero-loaded text; the left-out counts bounded, running out a finding and never a pass, as the family's bounded instruments do; the project walked and parsed once per rule, measured (the re-checks of tasks 30–32); what was not checked disclosed beside `leftOut`: a name that a rule asks for of a compiled module that is not the standard library's, and what is past the first attribute of a name; the causes of a cycle gathered once for the condition and not for each module (a chain of 2,000 computed imports took 790 MB); the graph of cycles, and the names asked for, built once for a project and not for each condition; `examined` said beside how many of the variables are asked for no hint (about 10,000 of 99,958 in the installed packages are members of enumerations or declared types); the kernel's words in a Python run, with 43; which environment the rules were judged in, said beside `leftOut` (its folder, and how many imports it holds nothing for), and that they need one with every package of the workspace installed, for on a uv workspace of twenty members the number of findings was the only sign of it (27 lines not judged in the environment of four of the members, and 3 in that of all) The family's mechanisms (the audit of eess-py against the family of 2026-12-18): the left-out counts and running out by eess-ts's `DiskSet` exhaustion moved into the kernel (its budget, its consumers, and `WalkExhausted` with a fixed identity, so the command line's dedupe gives one finding per instrument failure, [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) C3), used for the counts and for "ran out of what to look for"; the walk and the resolver read once through the kernel's door with stamps (task 98); what a green rests on said by the kernel's `finish_run`, which takes the run's notes from the run request, in place of `said_beside` patching the JSON report in the seam's `kernel/run.rs`, whose run then imports nothing of eess-py's. | [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md)'s receipt; rule 9 reported vacuous                                                                                                                                                                                                                                                                 |
| 43  | the kernel's formats (`plain`, `json`, `github`) and code frames for Python files, a call's span among them (task 19's); the kernel's words for a Python rule where they are TypeScript's (`.asSeverity('warn')`, "a `// eess-exclude` comment", `overrides: { id: 'off' }`); the steps named as Python writes them, in a finding as in the rule's sentence (the trial's: `do_not_reside_in("zz/**")` is said as `doNotResideIn('zz/**')`, `modules_named("openai")` as `modulesNamed('openai')`, and the advice is to write `.expectMissing('openai')`); and the fix of a cause, which is mostly about what cannot suppress it ("Fix the cause the message names, so the rule can judge this subject. This finding cannot be suppressed: not by …"), while what to do is in the message above it: the advice first; why an import that nothing holds is not settled by its name: the file or the folder of the project that bears the name (`.gen/absentlib.py`), which the message does not say (the trial's defect 1, and the enforcement review's R1: an environment with no marker, `__pypackages__/` or `.eggs/` in the tree is such a folder still); the cases are those of the set `workspace`, "a name nothing imports" The family's mechanisms (the audit of eess-py against the family of 2026-12-18): the kernel's formats as they are; code frames by the kernel's `code_frame::generate_code_frame_in` over the text the project read (each file's line breaks kept in `PyFile`, never a second read); the host's words given to the kernel at the point it builds a message, from a spelling table generated from the `native/api` descriptions ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3) and passed in the request, so `words::answer_in_python`, which rewrites every string of an answer the caller's own text included, is deleted and not extended.                                                                                                                                                                                                                                                                                                                                                                                    | the report cases                                                                                                                                                                                                                                                                                                                                                   |
| 44  | waivers: `# eess-exclude` read from the comments fact through the kernel's one exclusion parser ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)); a waiver that gives no reason reported, as the kernel does for the others (`comments()` holds none: the reviews of tasks 40 and 41), and its reason never taken for a type ignore's beside it; then "or waive it and say why" in `notBeSilent`'s fix, for 8 of the 40 silent handlers read say in a comment that they are meant The family's mechanisms (the audit of eess-py against the family of 2026-12-18): first an extension of [ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md), decided as one, for the kernel's one parser reads no `#` comment even with a mask: the dialect gives the comment's introducer and its mask, applied in place of the default one; then a `WaiverSource` over the text the project holds, as eess-md's `CorpusWaivers` and the seam's `GivenWaivers` are, never `DiskWaivers`; what comments waived counted by the kernel's `terminal` op on the run's handle (task 99). A finding names its file absolute since [bug 0788](../bugs/fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md), which the waivers' reading needs.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | a waiver inside a string is no waiver; `.excluding()` and `.expectAllExcluded()` judged in the rule cases, the runner handing the rule's exclusions to the kernel's filters: an exclusion that waives every finding, with and without the declaration (no eess-py finding an exclusion can remove exists before a condition gives one; the reviews of tasks 30–32) |
| 45  | baselines, as the kernel keeps them; `haveAReason`'s 616 findings of 635 in the five projects are why it needs one The family's mechanisms (the audit of eess-py against the family of 2026-12-18): the `run` request's own `filters`, `baseline` and `diff` (`native/crates/eess-seam/src/kernel/run.rs`) and the `terminal` op's options, on one handle per run; `baselineNotApplied` from the kernel's rule-file findings (task 101). The diff filter keeps an eess-py finding since [bug 0788](../bugs/fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md); before it, `--changed` would have dropped them all.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | rule 1's 328 findings behind a baseline; a new one fails                                                                                                                                                                                                                                                                                                           |
| 92  | `expectMissing(…)` naming an import that resolves to nothing (`expect_missing("MySQLdb")`), not only a target: its causes go, it is refused as stale where neither a target nor an import of the rule has the name, and it expires once the name has a module; built before task 42, whose report prints what is left (the enforcement review of tasks 33 to 37, its question 1); and a name that one environment lacks and another holds, declared once for both (21 of the 32 names that a workspace's rules forbid are in no environment, and one is in one of its two: its declaration is a finding in the one and its absence a finding in the other)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | a declared import is no cause; a stale and an expired declaration are each a finding; the causes of the seven packages counted again; one declaration holds in both environments                                                                                                                                                                                   |
| 96  | accepting one import that is made by a computed name (`import_module(module)` in a helper that each package's tests give a name): nothing the author can write settles it, and leaving the file out of the rule leaves its other imports unchecked too. The author names the place, never the module, and the declaration is refused as stale where nothing there imports by a computed name, as task 92's is; with it, two literals read as one name (`import_module(".server", "app")`). Beside task 92, whose shape it takes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | a declared place is no cause, and every other import of the file is judged; a stale declaration is a finding                                                                                                                                                                                                                                                       |
| 93  | **spike, 2 hours:** whether names are better settled from the name a rule asks for, backwards (the re-checks of tasks 38 and 39). Asked whether a read can be `a.b.c`, its parts are matched from the last, following each binding with the part of the name still left; the states are then (binding, parts left), which are finite, so a loop ends by itself and `TAKEN`, `READS` and `MOST` of `src/names.rs` go. It answers whether that gives the same verdicts on every recorded case, the random projects and the wide run, with fewer causes, and at what cost; nothing in the fix of those bounds speaks against it, and the last-part test they ended in is its first step. Before task 42                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | a measured answer, and the design brought back for a decision: [spike 0759](../spikes/0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md)                                                                                                                                                                                                              |
| 95  | **spike, 2 hours, beside task 93's:** what a name that holds a tuple of exceptions holds (`RETRYABLE = (ConnectionError, TimeoutError)`, `except RETRYABLE:`), which task 40 makes a cause: 13 of the 32 in 285 installed packages, 12 of them narrow. It was built and taken out (the commits b6aa65ee and 01c5a7e6, removed by the one after), for it passed silent broad handlers in two rounds of review: a list taken by a `*`; one module in two roots; what an object, a class or an installed package holds, taken by a `*`, a `+` or a `+=`; and its answer to those made causes of six narrow handlers that were green. Both tasks ask what a name can hold, so it starts from 93's design: what is not shown to be narrow is a cause, for each element by how it came there. With it, a name of two values, each broad, or that two `*` imports give alike, which is a cause, and a tuple beside an import of the builtin, which is said broad for certain. Answered by [spike 0759](../spikes/0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md): 11 of the 13                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | a design brought back for a decision. The set `handlers` holds the cases (`tuples.py`, `lists.py`, `either.py`, `perhaps.py`, `over.py`, `objects.py`, `open/narrow.py`, `rooted/`): each of the 13 settled, and no verdict green that Python says is broad                                                                                                        |
| 94  | `notExist`, the condition that nothing is selected, which eess-ts, eess-md and eess-mermaid have and eess-py refuses: "no broad handler here" (`exceptHandlers().that().catchBroadly().should().notExist()`) and "no type ignore in the domain" cannot be written without it, on every subject whose filters select (the product review of tasks 40 and 41). Before section G generates the builders, and before task 81 writes eess-py's description Built out of order: task 81 came first (the reviews of task 81). `should().expect_empty()` and `should().expect_non_empty()`, the engine's judged form of "nothing here" with no condition, are in eess-py's description since then; `not_exist`, the condition, is this task's still.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | a planted broad handler and a planted type ignore are each a finding; none is green, and examines what the rule looked through as the family's do                                                                                                                                                                                                                  |

### E. The Python packages (18 tasks, 3 of them replaced by section H, and task 97 added with tasks 50 and 51; finding 4125 estimated 1.5 to 2 weeks)

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | proves                                                                                                                                                                       |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 46  | `eess-binding` as a Python distribution: maturin mixed project, the loader as `eess_binding/__init__.py`, the extension as `eess_binding._native`; version stamped                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | the existing smoke and `test_predicates.py` pass against the installed wheel                                                                                                 |
| 47  | the `py3-none-any` fallback wheel                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | installed on its own, every request is refused by "no library for this platform", naming both                                                                                |
| 48  | `packages/py/`: the private manifest, `pyproject.toml`, `src/eess_py/`, `py.typed`, README, LICENSE; the README Packages row                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `check:spec`, `check:integrity`, `check:release`, lint and format pass                                                                                                       |
| 49  | the environment reader (`_environment.py`, from the spike's `env.py`): with a rule, `builtin_names`, and `named_stdlib_modules`, for the names its steps marked `names: "definition"` ask for ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1, proposed), as `record/py/rules.py`'s `NAMED_STDLIB_MODULES` reads them                                                                                                                                                                                                                                                                                                                                                                                                                | its values equal the interpreter's own, on 3.12 and 3.15                                                                                                                     |
| 50  | the roots, 1 of 2: the project folder, `src` layouts, pytest's `pythonpath` from `pyproject.toml`, `pytest.ini`, `setup.cfg`, `tox.ini`; and those of a uv workspace: each member that `[tool.uv.workspace]` names (`members`, less `exclude`), by its own build backend's layout, uv's own (`uv_build`: `module-root`, `src` where it is not given) among them                                                                                                                                                                                                                                                                                                                                                                                                               | each with its reason, on fixture projects; a uv workspace's roots are the folders that its editable installs put on the path                                                 |
| 51  | the roots, 2 of 2: pytest's prepend rule and the caller's script folders; the proof against pytest's own `sys.path` at collection; the test folders of a workspace whose packages are tested one at a time, which no run ever holds together: each package's a run of its own, so that one package's `conftest.py` is never another's (99 causes on a workspace of twenty members are none so, measured; the excuse that was tried instead passed forbidden imports)                                                                                                                                                                                                                                                                                                          | the derived roots equal pytest's on every fixture project and the spike's six; two packages' test folders, run apart and run together                                        |
| 52  | **spike, 2 hours:** what a hand-written Python predicate receives (an `ast`-shaped view of the facts, or plain records), measured on two rules                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | a design brought back for decision                                                                                                                                           |
| 53  | **Replaced** by tasks 81 and 82 (amendment, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)): the builder, 1 of 3, generated, not written by hand                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | —                                                                                                                                                                            |
| 54  | **Replaced** by task 81: the builder, 2 of 3                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | —                                                                                                                                                                            |
| 55  | **Replaced** by task 81: the builder, 3 of 3                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | —                                                                                                                                                                            |
| 56  | the terminals: `.check()` raises an `AssertionError` subclass with the kernel's report, `.warn()`, `.violations()`; one engine handle per project The review of task 81 (product, R3): the terminals, and `request()`/`plan()`, go on the `*Rule` classes only, so that a chain with no condition is a type error, as the builder's types claim; and a typed refusal of `RootsNotRead` beside them.                                                                                                                                                                                                                                                                                                                                                                           | a failing check reads as a failed pytest test with the report                                                                                                                |
| 57  | the command line, 1 of 2: `eess check <rules.py…>` (was `eess-py check`; in the `eess` distribution), rule files loaded with `importlib`, exit codes as the kernel's command lines The review of task 81 (product, R4): how a rule file is collected (a module-level `RULES`, or each rule bound at module level) is decided with pytest's `.check()` and written in the README before a team writes its file; the README's stand-in (`check.py`) is replaced by it. Until task 89 builds the `eess` distribution, the command ships with eess-py's package, as the console script `eess` (`python -m eess_py`), whose command it then becomes.                                                                                                                               | a refusal exits 1 with its name and no stack                                                                                                                                 |
| 58  | hand-written predicates and conditions, 1 of 2: called back through the seam's `Predicates` ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clauses 6 and 17), with the view task 52 chose                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | a caller's function judges; its exception is reported as the caller's                                                                                                        |
| 59  | hand-written predicates, 2 of 2: combinations (`and_`, `or_`, `not_`) compiled by the kernel                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | the kernel's recorded combination cases through the binding                                                                                                                  |
| 60  | the type-level tests: mypy `--strict` over `eess_py` and `assert_type` tests of the builder's chain The reviews of task 81: the 13 wrong chains the product review measured (mypy `--strict` and pyright reject 12, the 13th is task 56's) pinned as negative tests, and the arity the types do not hold (`have_decorator()` with no names type-checks).                                                                                                                                                                                                                                                                                                                                                                                                                      | a wrong chain does not type-check                                                                                                                                            |
| 61  | the fail-closed criteria of [proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md) that still apply, each as a test (Test inventory)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | each goes red on its fixture                                                                                                                                                 |
| 62  | the dogfood rule: `eess_py` imports only the standard library and `eess_binding`, judged by eess-py in `py-tests`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | a planted `import requests` in the package fails `py-tests`                                                                                                                  |
| 97  | a project's runs in eess-py's request (tasks 50 and 51; built before task 56): beside the roots every run shares, each run of pytest with its folder and the roots it adds (`Roots.runs`), additive in `eess-plan-1.schema.json`; the engine resolves a file with the roots of the run that holds it, one receipt per rule. Until then a request carries `Roots.together()`, where two runs' `conftest.py` make a cause, or one run's roots alone. Decided in the engine (the review of tasks 50 and 51): a file belongs to the longest run folder that holds it, one in no member's to the project's run; `examined` counts each subject once, in its own run; a refusal in one run is the rule's; a name only another run's folder holds says so, and never asks for a root | the workspace of the trial in one request per rule: the 99 `conftest` causes none, its 24 violations kept, and an import of another run's `conftest.py` never answered by it |

### F. CI, publishing, documents and the done run (12 tasks)

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | proves                                                                                  |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| 63  | `changes` gains `py`; `native-test` gains its `py` group; `native`'s `needs` gain the new jobs                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | a pull request touching only `packages/py/` runs the Python jobs and the summary passes |
| 64  | `py-tests` on 3.12 and 3.15 Its smallest form is built with task 81 (`py-tests (3.12)` in `ci.yml`: the wheel by `wheels.py`, eess-py's pytest with the roots' uv oracle, mypy `--strict`, the generated builder against its description); this task still owes 3.15 beside 3.12, the job's place in task 63's filter, its time as CI measures it, and the binding's own installed tests (`test_wheel.py`, `test_fallback.py`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | green, with its time                                                                    |
| 65  | `py-wide`, with its caches, `wide_rules.py` among what it runs (tasks 34 to 37; 4 min for both interpreters, each installed package as the project, 18 s, among it)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | green, with its time                                                                    |
| 66  | `native-platforms` builds the mixed and fallback `eess-binding` wheels and the `eess-py` wheel                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | `inspect-library.sh` passes on each platform's wheel                                    |
| 67  | `native-platforms` smoke: `eess-py` installed from files on 3.12 and 3.15 on each platform, one rule judged; the fallback's refusal                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | green on linux-x64, linux-arm64 and darwin-arm64                                        |
| 68  | `publish.yml`'s `publish-pypi` job (above), the action pinned by commit                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | read statically: it waits on `native-platforms`, runs in `release`, only at a tag       |
| 69  | `RELEASING.md`'s Python section; `.changeset/config.json`'s `privatePackages`; the version-stamp check                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `check:release` asks a changeset for a `packages/py/` change; a wrong stamp fails       |
| 70  | the ratchets: code-quality and code-coverage baselines take the new crate. **Coverage's was taken with tasks 38 and 39**, for CI runs on each group's pull request: 99.11% of lines and 99.33% of functions, where 100% was of the crate of task 1. With tasks 40 and 41, 99.16% and 99.38%. With the trial's fixes, 99.23% and 99.47%. It rises with each group from here, and never goes down again. Left, the lines that can decide an answer and that no test reaches, at e6973a68: a folder or file that cannot be read, or is met twice through a link (`project.rs` 293, 296, 329, 330, 656, 670; `resolve.rs` 703; `globs.rs` 79, 128; `resolve/stars.rs` 58); a list that is neither added to nor called (`resolve/stars.rs` 137, 139); a namespace package's folders on the path (`modules.rs` 1293 to 1298); a relative import past the top of a file with a name (`modules.rs` 683); all of a module whose source is not read, and of one that holds its own module of the name (`bindings.rs` 94, 324, 341)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `check` passes on the raised baselines, and each line named here has a case or is gone  |
| 71  | `docs/python.md` and its place in the VitePress sidebar, the limits of tasks 33 to 37's entries among it (a package's `__path__`); and those of tasks 38 and 39, as their entries list them; of tasks 40 and 41: the list in their entry, each with its example; "any call counts", with what it misses (866 broad handlers in the installed packages do no more than call: 47 call only a builtin that tells nobody, and 137 more nothing named like a log) and the difference from eess-ts's `noSilentCatch`, where `log.error("failed")` is red; `contextlib.suppress` named beside `notBeSilent`, for Ruff's SIM105 rewrites the one to the other (8 broad ones in the five projects, 125 in the packages; `notCall` forbids the narrow ones too, 15 and 345); `areClassFields()` as the form of the hint rule (240 findings against 734 without it), with attrs's `attrib(type=…)`, which takes no annotation beside it; `model_config`, 28 of the 56 findings in living code; `# TODO` is a reason, for whether one is good nobody can say; what else silences a checker and is no element (`# pyright: reportX=false`, `# mypy: …`, pyre's, pytype's, `# noqa`); that the rule of a project with no type ignore is red until `.expectEmpty()`, and red again when the first comes; and `.because()` in every example; from the trial on a workspace, each passed in silence, with an example: a library taken through another module (`from app.http import requests`), `importlib.resources.files("x")`, which imports `x`, a submodule used without an import of it (`import urllib`, then `urllib.request.urlopen(…)`), `sys.modules["x"]` and `getattr(importlib, "import_module")("x")`; that `notRead` forbids a name that is set or deleted through it too (`os.environ["A"] = "1"`), for Python loads it there; which environment the rules need; and that `expectMissing` follows the environment | `check:docs-code` runs its examples                                                     |
| 72  | the native README, `CLAUDE.md`'s "What lives where", the PyPI README                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `check:corpus` and `check:spec` pass                                                    |
| 73  | the done run: the rule set over the Python adopter's `backend/`, on a copy, against the reference evaluator                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | every rule judged, no refusal, findings equal; each planted violation fails the run     |
| 74  | the mutation run of `eess-py-native` (`code-quality/run.sh mutants -p eess-py-native`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | the surviving mutants are each killed or recorded                                       |

### G. The builders generated, once for every host (6 tasks, in eess; finding 6220)

Built before section E's builder tasks, so that eess-py's own builders are the generator's first
Python output ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clauses 2 to 4).
These six are eess's, done once: the eess-rs plan's Rust builders stand on them too.

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | proves                                                                                                                                          |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| 75  | G1: the description format and the extractor (from the spike's `measure.mjs` and `extract.mjs`), reading the TypeScript builders through the checker; `native/api/<dialect>.json` checked in for the kernel and five dialects **Not done; redone as a group of its own, with the format defined in a schema under `native/api/` first** (the architecture review of tasks 75 and 81, 2026-12-18). Built once, kept on the branch `eess-py-api-extract`, not merged: see its entry below. eess-py's preview does not depend on it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | every step class, entry and recorded function is described: 38 classes, 351 methods, 27 entries, 116 recorded functions as finding 6220 counted |
| 76  | G2: the drift gate, `check:api`: extract again and regenerate every host's builders, fail on a difference; in `validate` and CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | a planted builder method with no description fails it, and so does an edited generated method (two non-vacuity fixtures)                        |
| 77  | G3: the type vocabulary, 1 of 2: the kernel, eess-md, eess-gherkin, eess-mermaid                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | no parameter left as untyped data without a named reason                                                                                        |
| 78  | G4: the type vocabulary, 2 of 2: eess-ts (overloads, generic element types) and eess-crossvalidate                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | the same                                                                                                                                        |
| 79  | G5: the case replay: each recorded case's plan written back as the rule in a host language by its emitter, run, and its plan compared canonically; the TypeScript emitter first                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | the 71 eess-md and 193 eess-ts cases' plans equal through the TypeScript emitter; a planted change fails it                                     |
| 80  | G6: finding 6221's four parts in `eess-plan-1.schema.json` ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4): the regex as ECMAScript text, `source` optional and named, absent arguments, the refusals; then eess-py's `excluding()` takes a pattern, refused by name until then (the reviews of tasks 30–32); until then `model_config` takes a line for each class (27 in langchain-core), so patterns land before the plan is done The family's mechanism (the audit of eess-py against the family of 2026-12-18): the kernel's `recorded_rule::read_rule_steps` reads `{regex, flags}` and `silent()` into `filters::Exclusion` ([bug 0738](../bugs/0738-the-family-reads-the-shared-rule-steps-six-ways.md)'s fix), and no reader of patterns is eess-py's own. Since [bug 0788](../bugs/fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md) a finding names its file by its absolute path, as eess-ts's, so a file is waived by a pattern, as there. | the seam's schema tests accept a function with no `source` and refuse a regex the engine cannot read as written                                 |

### H. Python writes every dialect (11 tasks; finding 6220)

[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1: a Python project
needs only Python. Tasks 81 and 82 take the place of tasks 53 to 55, and run where they ran; task 84
comes before task 58, whose callbacks it carries.

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | proves                                                                                                                                                                                                                                                           |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 81  | the Python emitter and value runtime, 1 of 2: eess-py's description written as its source ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3), and eess-py's builder generated from it: `project()`, the subjects, `that()`, the filters, `should()`, the conditions, `because()`, `rule(id=…)`, `excluding()`; from then the description is the source of eess-py's API (clause 3) and `plan.rs`'s `STEPS` is checked against it, `steps.json`'s `subjects` and `steps` (each step's kind, subjects and arguments) compared and its `progress` not; the roots derived from `project(script_dirs=…)` by the runtime, a hook under its name (clause 2; the architecture review of tasks 30–32), each derived root sent as the working directory spells it, which the engine refuses otherwise (the re-checks of tasks 30–32)                                                                                                                                                                                                                                                              | the plans of rules 1 to 9 validate against the schema, and every condition of the request is emitted (tasks 53 to 55's proofs)                                                                                                                                   |
| 82  | the Python emitter, 2 of 2: the kernel's chain and the builders of eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate The review of task 81 (architecture, R1, R4, R6, R7): the runtime splits into the host's (`Chain`, `Made`, the value encoding, `_given`), which knows no dialect, and each dialect's hook (eess-py's `Project`, roots and `request()`); the emitter's parameter, entry and recorded-function layers are rewritten for the shared format of task 75 (overloads as `@typing.overload`, generics, callbacks, patterns, numbers as JavaScript writes them); a made value is branded by its family; internal record references are taken out of the emitted docstrings; eess-py's per-subject classes may be derived by the emitter from a step-once listing; eess-py's `Rule` refers to the kernel's description instead of restating it. The family's mechanisms (the audit of eess-py against the family of 2026-12-18): one terminal path in the runtime for every dialect, eess-py's included: the kernel's `terminal` op (task 99); the host's words from the descriptions (task 43). | task 79's replay in Python: every recorded eess-md case's plan (71, finding 6220) equal, canonically; for eess-gherkin and eess-mermaid, whose cases carry almost no plans, one plan per builder method recorded from their TypeScript builders first, and equal |
| 83  | the Python element views, emitted from the dialects' TypeScript interfaces as dataclasses The family's mechanisms (the audit of eess-py against the family of 2026-12-18): `Finding` and `Receipt` generated from the kernel's description of a violation and a receipt too, and a receipt without its evidence refused ([ADR-014](../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md)), never `examined` taken as 0.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | a caller's predicate reads `link.doc.rel_path`, typed, under mypy `--strict`                                                                                                                                                                                     |
| 84  | `judge_with`, `judge_texts` and `judge_texts_with` on `eess_binding.Engine` in `eess-seam-python` (finding 6223; the lab's 12-line patch, with tests)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | the seam's host call-back cases judged from Python; a caller's exception comes back as the caller's                                                                                                                                                              |
| 85  | the host-call dispatcher of the Python runtime: `test`, `evaluate`, `apply`, `columns`, `describe` and the other kinds the five dialects send                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | the spike's rule 2 (an eess-md rule with a caller's predicate) judged from Python: 2 findings, as from Node                                                                                                                                                      |
| 86  | the refusals of a host that is not JavaScript ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5): `mermaidParser()` refused by name; eess's native Mermaid grammar the default                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | the refusal fails the run with its name and remedy and starts no process; a Mermaid rule over a parse is judged by the native grammar                                                                                                                            |
| 87  | the generated `assert_type` tests of every dialect's Python builders, under task 60's mypy `--strict` With task 60's negative tests for eess-py, and a wrong chain in each other dialect, which needs task 75's format to say each step's kind.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | a wrong chain in each dialect does not type-check                                                                                                                                                                                                                |
| 88  | the command line, 2 of 2: `eess check` takes rule files of every dialect, one engine handle, one kernel report The family's mechanisms (the audit of eess-py against the family of 2026-12-18): the `run` op with no dialect's import in it (task 42's notes); the kernel's rule-file findings (task 101), an empty `RULES` sent as `builders: []` for the kernel to say; the run's `filters` passed through; the rules and the run on one engine handle.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | a rule file mixing eess-py and eess-md rules exits as the kernel's report says                                                                                                                                                                                   |
| 89  | the Python distributions of the kernel and the other dialects (`eess`, `eess-md`, `eess-gherkin`, `eess-mermaid`, `eess-crossvalidate`), pure Python, each pinning `eess-binding` exactly, versions stamped as eess-py's are                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | each installs from files into a clean venv beside `eess-binding`, and a wrong stamp fails                                                                                                                                                                        |
| 90  | the `py-no-node` CI job: a Python image with no Node, a venv, the wheels from files, and a Markdown rule, a Gherkin rule and a Mermaid rule written in Python run over this repository's own files, with eess-py's dogfood rule                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | green with `node` absent and the job asserting it; a planted violation of each rule fails the job                                                                                                                                                                |
| 91  | `docs/python.md` for every dialect: a first Markdown, Gherkin and Mermaid rule in Python, and what a Python host refuses                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | each example is run by the `py-no-node` job                                                                                                                                                                                                                      |

### I. Aligned with the family (6 tasks; the audit of eess-py against the family of 2026-12-18)

The audit read where eess-py built its own version of what the family has. Three of its items are fixed by
[bug 0787](../bugs/fixed/0787-eess-py-applies-a-projects-root-twice.md) (the root applied twice),
[bug 0788](../bugs/fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md) (a finding's file) and
[bug 0789](../bugs/fixed/0789-eess-py-fails-a-rule-for-an-unused-exclusion.md) (an unused exclusion); the tasks it
names are pointed at the family's mechanisms in their rows (42 to 45, 80, 82, 83 and 88). These are its items that no
task held. Each takes the family's mechanism; none adds one of eess-py's own. Four bugs recorded against eess-py are
rooted in the kernel and are to be fixed there, for every host (each record says so): [bug 0777](../bugs/0777-a-rule-that-examines-nothing-suggests-what-its-message-says.md)
(the kernel's suggestion), [bug 0781](../bugs/0781-a-run-whose-rule-file-did-not-load-says-1-of-0-rules-failing.md)
(`Check::found`), [bug 0783](../bugs/0783-a-line-eess-py-cannot-judge-is-of-kind-configuration-in-json.md)
(`format_json.rs`'s kind) and [bug 0784](../bugs/0784-a-rule-written-wrong-is-refused-as-not-ported.md) (a code on the kernel's
`Stopped::Refused`, which the seam's refusal names; every host names a refusal `rule-kind-not-ported` today).

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | proves                                                                                                                                                           |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 98  | the spike, two hours (the audit's items 1, 2 and 16): how eess-py's project, its walks and its resolver read the disk, and how a handle keeps a project. The family's mechanism: eess-ts's `Recorder` and `Fingerprint` (`native/crates/eess-ts-native/src/disk.rs`) moved into the kernel beside `stamp.rs`, every read of eess-py's through that door; `judge::Held` a kernel `BoundedMap` weighted by a project's facts, which hands a project out only while its fingerprint holds (bugs [0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md), [0717](../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md), [0718](../bugs/fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md) and [0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md), [spike 0726](../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md)); a resolver for each project, not each rule. Today a long-lived process (pytest's loops, a notebook) judges a project as it first read it, until `Project.clear()` | a file changed between two rules of one handle is judged as it is now, with no `clear()`; the opens of one run counted before and after                          |
| 99  | the terminals on the kernel's `terminal` op (the audit's item 6; task 56's `judge::terminal_answer` reworked): the `rule` op answers the evidenced receipt, the runtime's terminals send it to `{"op":"terminal"}` with the rule's context (`rule`: id, because, exclusions, `expectAllExcluded`) as every TypeScript host does (`packages/core/src/native-seam.ts`), on one engine handle per run, which the command line's `run` request uses too; `terminal_answer` deleted                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | a run's summary counts what comments waived; `.check()` takes a baseline through the `terminal` op's options, with no second implementation                      |
| 100 | the dead-glob diagnosis (the audit's item 8): the kernel's `glob_syntax::glob_text_fault(…, TextBase::RepoRelative)` and `repo_relative_correction` first, as eess-md calls them; one kernel helper that gives a text fault's cause and remedy, which serves eess-md's two copies of it (`corpus_rule.rs` and `corpus_load.rs`) and eess-py; the walk of the folders left out bounded by task 42's kernel exhaustion, never unbounded per dead glob                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `reside_in('/src/**')` says to write `src/**`, and `reside_in('../x/**')` names the parent segment, as eess-md's do                                              |
| 101 | the rule-file findings in the kernel (the audit's item 9; task 57's `words::rule_file_findings` reworked): eess-ts-native's `failure_or_violations`, `rule_file_truncated` and `baseline_not_applied` and the kernel's `cli::rule_file_contributed_no_rules` in the kernel's `cli.rs`, each with the host's words; eess-py sends an empty `RULES` as `builders: []` for the kernel to say                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | one rule file that throws, one with no rules and one that printed findings while loading give the same findings in eess-ts and eess-py, each in its host's words |
| 102 | a cycle's identity (the audit's item 22): `cycles.rs` gives each edge the kernel's `cycle-edge::from->to` identity, as eess-ts's `eval_rest` does, so the kernel's filters say when one exclusion absorbs several edges                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | an `.excluding()` that matches two edges of a cycle is named by the kernel's notice                                                                              |
| 103 | the selection's file (found building [bug 0788](../bugs/fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md)): `.select()`'s elements name their file by its absolute path, as a finding does, and as eess-ts's views carry theirs; the recorded selections compared as the report writes a file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | a selected element's file and a finding's file of one module are the same text                                                                                   |

### The total

99 tasks, about 103 hours of building (the spikes are two-hour boxes): the 74 accepted, less tasks
53 to 55, which tasks 81 and 82 replace, plus the 17 of sections G and H, tasks 92, 94, 95, 96 and 97, and the six of section I. Six of them (section G)
are eess's once, for every host: the eess-rs plan's Rust builders stand on them. Finding 4125
estimated five to six weeks of one person's calendar for the 74. The hour per task is the owner's sizing rule, not a measured
rate: with review, CI round trips (a native pull request takes 26 minutes at its longest job) and the
rework that a task's first try needs, one to two hours a task is the honest range, so 90 to 180
hours, about four to five weeks of one builder's days. It is lower than the spike's estimate because the
binding, the platform matrix and the publishing workflow exist since 1.0, and the parser, the facts
and the resolver are proven code to port. The builder (tasks 46 to 62) is the least measured part,
and where an overrun would come from; the generator (tasks 75 to 83) was prototyped for eess-md only
(finding 6220), and the type vocabulary of eess-ts (task 78) is the least known of it.

## Files changed

- **A–D:** `native/crates/eess-py-native/` (new: `src/`, `vendor/ruff/`, `tests/`), `native/Cargo.toml`
  (the exclusion of the vendored folder), `native/Cargo.lock`, `native/crates/eess-seam/` (the `py`
  feature and dispatch), `native/conformance/eess-plan-1.schema.json`, `native/conformance/record/py/`,
  `native/conformance/cases/py-parse/`, `py-facts/`, `py-scopes/`, `py-resolve/`, `py-rules/`,
  `packages/binding/THIRD-PARTY-NOTICES.md`, a changeset for `@nielspeter/eess-binding`.
- **E:** `native/crates/eess-seam-python/` (the mixed project, the fallback `pyproject`), `packages/py/`
  (new), `.changeset/config.json`, `README.md` (the Packages row), a changeset for `eess-py`.
- **F:** `.github/workflows/ci.yml`, `.github/workflows/native-platforms.yml`, `.github/workflows/publish.yml`,
  `native/ci/` (the Python smoke), `native/code-quality/baseline.json`, `native/code-coverage/baseline.json`,
  `RELEASING.md`, `docs/python.md`, `docs/.vitepress/config.ts`, `native/README.md`, `CLAUDE.md`.
- **G:** `native/api/` (new), `scripts/api/` (new), `package.json` (`check:api` in `validate`),
  `native/conformance/eess-plan-1.schema.json`, `scripts/nonvacuity/` (the gate's two fixtures),
  `.github/workflows/ci.yml`.
- **H:** `native/crates/eess-seam-python/src/lib.rs` (`judge_with`, `judge_texts`,
  `judge_texts_with`), `packages/core/python/`, `packages/md/python/`, `packages/gherkin/python/`,
  `packages/mermaid/python/`, `packages/crossvalidate/python/` (new), `packages/py/` (the generated
  builder), `.github/workflows/ci.yml` (`py-no-node`), `.github/workflows/native-platforms.yml`,
  `.github/workflows/publish.yml`, `docs/python.md`, changesets for each package touched.

## Test inventory

Every expected answer is recorded from Python (The proof). By kind:

- **Parsing:** every file of the committed corpus valid or not as CPython 3.12, 3.13, 3.14 and 3.15 say,
  with CPython's line and message; finding 4126's three inputs (201 brackets, 100,000 brackets,
  200,000 unary minus signs) answer without an abort; the three forms of finding 4127; a `\N{…}` name
  newer than the host's Unicode; each cookie form; a NUL byte; a grammar version outside 3.12 to 3.15
  declined by name.
- **Facts:** the five, `references`, `variables`, handlers, type parameters, as `ast` and `tokenize`
  give them; scopes as `symtable` gives them; the declines of finding 4131.
- **Resolution:** the fixture tree's 20 imports under both oracles; `os.path`, `collections.abc` and a
  Windows-only module by name; a meta-path finder, a `.pth` import line, `import_module(name)` and
  `__main__` declined by name.
- **Roots:** for each fixture project (src layout, flat, pytest `pythonpath`, nested test folders with
  and without `__init__.py`, a script folder), the derived roots equal pytest's own `sys.path` additions.
- **Rules:** a case and a planted violation per rule kind and option; rules 1 to 9.
- **[Proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md)'s fail-closed criteria that still apply,** each red on its fixture: an import of the
  project that resolves to no file is a finding; a relative import past the top-level package is a
  finding; an import under `try: … except ImportError` is an edge but not an unresolved finding;
  `importlib.import_module` with a literal is an edge, with a non-literal is counted as undecided; the
  `TYPE_CHECKING` flag is a fact a rule may filter on (decided per condition in task 36, with a case);
  `not_import` reds on an absolute, a relative and an aliased import and on `from pkg import submodule`;
  a selector that matches nothing is a finding; a misspelt target in `modules_named` that names no
  module is a finding ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s
  reading, where the kernel already holds it).
- **The packages:** the builder's plans against the schema; the environment against the interpreter;
  the terminals under pytest; the command line's exit codes; the fallback wheel's refusal; mypy
  `--strict` and `assert_type`; the dogfood rule and its planted import.
- **The generated builders (amendment):** the drift gate with a planted method and an edited
  generated method; every recorded case's plan written back through the TypeScript and the Python
  emitters and compared canonically; `judge_with` against the seam's host call-back cases; the
  spike's caller predicate judged from Python with 2 findings; `mermaidParser()` refused by name
  with no process started; a rule file mixing dialects; the `py-no-node` job with a planted
  violation per dialect.

## Out of scope

- **Whether an unused `.excluding()` fails** ([bug 0789](../bugs/fixed/0789-eess-py-fails-a-rule-for-an-unused-exclusion.md)): today every dialect, eess-py now among them, passes it with the kernel's notice (`filters.rs`). Whether it should fail is [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s question (Proposed), to be decided for every dialect and built in the kernel's filters, which already know which exclusions were unused; not eess-py's to answer alone.
- **Tier-2 types** (what a name is, aliases, generics, inference): refused by name until ty is stable
  ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).
- **The typing view of an import** (stubs first, PEP 561; finding 4134): no rule of the set needs it.
  It stays the lab's open record until a rule does.
- **Latin-1 and other codecs** (decision 3), and free-threaded Python, musl, Windows and macOS on
  Intel ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s platforms): refused by name.
- **A kernel module graph** for eess-ts and eess-py together ([proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md)'s ask B).
- ~~Python builders for the other dialects~~: removed by the amendment of 2026-12-12, which builds
  them (decision 4, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)). **A Rust host for eess-py** stays out: the eess-rs plan
  builds Rust's builders on section G's descriptions.
- **eess-ts's Python builders.** [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 asks for them, but they need eess-ts's
  syntax-only Python views and eess-ts's argument checks moved from TypeScript into the engine
  (clause 4) first; a project with TypeScript code has Node already. Section G describes eess-ts
  (tasks 75 and 78), so its Python builders are a plan of their own on this one, named in
  [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)'s row for clause 1 until it is written.
- **eess-py's TypeScript builders** (`@nielspeter/eess-py`), which [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 also
  asks for: the TypeScript emitter of task 79 writes them from eess-py's description; packaging them
  for npm is a plan of its own after this one.
- **A C ABI library** for Go, Java, C# or Kotlin hosts: its `unsafe` is the owner's decision when
  the first such host is proposed ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md), "Open, for the owner").
- **Cross-validation bindings with Python** ([proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md)'s ask D): a binding whose
  one side is eess-py's facts. Writing eess-crossvalidate's existing bindings in Python is in scope
  (decision 4).
- **Publishing**: nothing is published before a release tag and the owner's go.

## Progress

- [x] Accepted by the owner, with [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md); [proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md) moved to `promoted/`, naming this plan.
- [x] The amendment accepted by the owner, with [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) (2026-12-12, "merge #363").
- [ ] The seven pending publishers set up on pypi.org (the owner).
- [ ] A. The engine crate and its parser (tasks 1 to 10). Built on the branch `eess-py`, not on
      `main`: the code was merged unreviewed as #361 and #364 and taken back out by #366
      (2026-12-12); it lands when eess-py merges into `main`, the plan done.
  - [x] Task 1: the crate, Ruff 0.17.6's seven parser crates vendored (patch 1), licences shipped,
        `Cargo.lock`. Builds `--offline --locked`; `cargo deny` judges the seven crates' licences
        and passes (it skipped them while their manifests said `publish = false`, fixed with the
        review of 2026-12-12). The library's size before and after is not measured: no library
        links the crate until task 23.
  - [x] Task 2: patch 2, `get-size2` out. The crate's graph has 41 third-party crates, against the
        spike's 60 with `get-size2` (lab finding 4133), and the lock holds no `get-size` crate. The
        cold build time before and after is not measured on like terms: one cold debug build of the
        crate took 18 s at a load of 16 on 12 cores.
  - [x] Task 3, the spike: a depth guard of 100 levels, not `stacker`
        ([spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md)).
  - [x] Task 4: the guard (patch 3), CPython's three tokenizer limits, the decline
        `nested-too-deeply`, the nesting cases recorded on CPython 3.12, 3.13 and 3.14; the chains
        the parser builds in a loop, in expressions and in `match` patterns, count toward the guard
        (patch 4, [bug 0688](../bugs/fixed/0688-a-long-python-chain-aborts-eess-py-native.md),
        found by searching every place the parser builds one), with the chains cases. A flat chain
        CPython refuses as too complex is still judged:
        [bug 0690](../bugs/0690-eess-py-judges-an-elif-chain-cpython-refuses-as-too-complex.md), open.
  - [x] Task 5: the three forms of lab finding 4127 refused after the parse, as CPython words and
        places them, the forms cases recorded on CPython 3.12, 3.13 and 3.14.
  - [ ] Tasks 6 to 8: `\N{…}` names, the grammar of each version, encodings.
  - [ ] Task 9, partly built ahead: `record/py/parse.py` records the nesting, forms and chains
        sets; the corpus of Ruff's parser resources is not recorded yet.
  - [ ] Task 10, partly built ahead: the runner is `tests/parse_cases.rs`, with the known-differences ratchet and a check that a set's
        inputs and cases match one to one; it replays the corpus once task 9 records it.
  - Built ahead of section F: task 63's `native-test (py)` group (no `py` path filter yet) and
    task 70's baselines for the new crate.
- [ ] B. The facts (tasks 11 to 21).
  - [x] Task 11: the five facts of the spike (imports with their context, definitions, calls,
        changes of `__all__`, the comments a rule reads), ported to `src/facts.rs` with the spike's
        shapes; `facts()` beside `parse()`. Every recorded input that parses has its facts read on
        the 512 KiB thread. The spike's `decode` is task 8's, and its check of `__future__`
        features is a parse check, not ported here.
  - [x] Task 12: the facts recorder, `record/py/facts.py` (written anew, the spike's being gone;
        it gives the spike's answer for the sample task 11 was checked on), and its runner,
        `tests/facts_cases.rs`, sharing the parse runner's helpers (`tests/common/mod.rs`). What
        CPython answers is asked of it (text, positions, `co_qualname`, `symtable`'s class scopes,
        `type_ignores`); the import contexts, the kinds of change of `__all__` and the
        `eess-exclude` comments are eess-py's classification, written in both. The set
        `py-facts/facts`, 23 modules recorded on CPython 3.12, 3.13 and 3.14: 69 comparisons of
        576 facts, 66 identical and 3 known (a byte-order mark, task 8's); the runner checks the
        set reaches each kind of fact. The comparison found, and the reviews of 2026-12-12 found,
        each fixed: calls in source order; an `elif TYPE_CHECKING:` body; a `global` definition's
        qualname; `in_class` for a method under an `if` or `try` of a class; each imported name's
        own line; an `__all__` change eess-py does not read kept as `other`; CPython's own
        `type: ignore`. The committed corpus joins once task 9 records it.
  - [x] Task 13: `references`, each name or dotted name the module loads, taken whole (so
        `os.environ["HOME"]` reads `os.environ`, and `f().x` reads only `f`), as written, with its
        line and column; recorded from `ast` (a loaded `Name`, or a loaded `Attribute` whose chain
        ends in a `Name`) on the three versions: 72 comparisons of 1,134 facts, the same 3 known.
  - [x] Task 14: `variables`, each name an `=` or annotated assignment outside any function binds
        (each target, and the names of tuple and list targets), with its qualname
        (`Settings.model_config`), annotation as written, whether it has a value, and whether it
        is a class field (in a class's scope, not declared `global` there, asked of `symtable`):
        75 comparisons of 1,437 facts, the same 3 known. A class's fields inside a function, and
        attributes set on `self`, are not variables here.
  - [x] Task 15: `except` handlers, each clause with where `except` is, its type as written, its
        `as` name and whether it is `except*` (from `ast`), and eess-py's reading of it: broad
        (bare, or naming `Exception` or `BaseException`), the body's trivial shape (`pass` once
        strings and `...` are left out, `continue`, `break`, a constant `return`), and whether it
        raises or calls outside what it defines: 78 comparisons of 1,623 facts, the same 3 known.
  - [x] Task 16: type parameters (PEP 695) on each definition, and `type` aliases wherever they
        are, each parameter's name, kind (`typevar`, `typevartuple`, `paramspec`), bound or
        constraints as written, and default: 78 comparisons of 1,713 facts on the three
        versions, the same 3 known. A default (`T = int`) is Python 3.13's, a syntax error on
        3.12, so the recorded set has none until task 7 reads each version's grammar.
  - [x] Python 3.15 (the amendment of 2026-12-13): `PyVersion::Py315`; every set re-recorded on
        CPython 3.12.15, 3.13.16, 3.14.8 and 3.15.0 (3.14.8 gives what 3.14.4 gave; 3.15 refuses
        `elif` at 5,962, one fewer, [bug 0690](../bugs/0690-eess-py-judges-an-elif-chain-cpython-refuses-as-too-complex.md)); an import's `lazy` flag from CPython's `is_lazy`, and a
        version that cannot parse a source records its syntax error, so a `lazy` import is compared
        on 3.15 and is task 7's gap before it: 108 facts comparisons of 2,289 facts, and 296 parse
        comparisons, each difference known with its cause.
  - [x] The review of tasks 13–16 (2026-12-13), its findings fixed: a reference's `parts`, so a
        rule matches `os.environ` however it is written, and an augmented assignment reading its
        target (`os.environ |= …`); a handler's `catches` (each type named, as parts) in place of
        `broad`, which task 40 judges through the bindings in scope; a constant `return` as
        CPython's compiler folds one; the fields of a class inside a function; no annotation for a
        target in parentheses, as CPython keeps none; a type parameter's default recorded on 3.13
        on (3.12's syntax error, task 7's); seven surviving mutants killed by new inputs, and the
        reach check widened: 112 facts comparisons of 2,495 facts, 8 known.
  - [x] Task 17: scopes, 1 of 3 (`src/scopes.rs`): the module, class and function scopes, each
        name's use and resolution as `symtable` gives them (local, global, free, passing through
        a function between, a class's names hidden from its methods, a `global` anywhere entered
        in the module's table), the compiler's own scopes folded away. Two passes, as CPython's.
        116 facts comparisons, 30 known: the 22 new ones are task 18's (annotations, a generator
        expression's scope, type parameters). `global` and `nonlocal`, done here, get their own
        cases in task 18.
  - [x] Task 18: scopes, 2 of 3: `global` (entered in the module's table wherever declared) and
        `nonlocal`; lambdas and generator expressions as scopes of their own, named per version
        (`lambda`/`genexpr` to 3.14, `<lambda>`/`<genexpr>` on 3.15); list, set and dict
        comprehensions inlined (PEP 709), a name the scope around binds not marked read there; the
        compiler's type-parameter, annotation and type-alias scopes as hidden scopes, which resolve
        names and pass free ones through but are folded away; annotations read in the scope
        written in on 3.12 and 3.13 and in hidden annotation scopes from 3.14. Every scope
        comparison agrees with CPython on the four versions: 132 facts comparisons, 8 known (task
        7's and task 8's), none for scopes.
  - [x] Task 19: scopes, 3 of 3, rebuilt on [spike 0693](../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md) after the review of tasks 17–19 found the
        first build failing open. Each call and reference gains the scope it is in, how CPython's
        compiled code looks its first name up (`lookup`: `fast`, `cell`, `free`, `global`,
        `name`, `class_or_global`, `class_or_free`; none where the compiler never evaluates it),
        and what its dotted name names through the binding that lookup reads (`qualified`): an
        import's origin and the rest, whatever else binds the name too (`os.getenv` read before
        `os = None`, an `ImportError` fallback); the name itself when no scope binds it; nothing
        for a local alone, a method's receiver among them (`instance-attribute` withdrawn); or a
        named decline: `star-import`, `relative-import` (task 24's), `imported-twice`. The
        lookup is CPython's answer, recorded from `dis`; reading the import is eess-py's. Rebuilt
        with it: comprehensions merged as CPython merges them (only where the scope around has no
        entry), a class's names read through to the scope it falls back to, an import under
        `global`, the walrus in a generator expression, private names mangled, and annotations
        under `from __future__ import annotations` (in no table on 3.12 and 3.13). 160 facts
        comparisons, each agreeing with CPython but the 9 known (task 7's, task 8's, and
        [bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)'s); 37 sabotage rows each go red; the reach check now holds per version.
        The re-reviews of the rebuild (2026-12-13) found no design fault and three narrow
        fail-open shapes, now fixed with their cases: a class's fallback reads a `*` import's
        decline or an unbound name, not only an import; an import under `nonlocal` binds the
        function it names; annotations under `from __future__ import annotations` are in no
        table on 3.14 and 3.15 too. The recorder takes each lookup from the innermost code that
        holds one (from 3.13 the code around loads a name it closes over at its place), keys a
        fused load by its code, and searches the compiler's own scopes inside a function for a
        closure's binding. Each resolution gains `bound` and `imports` (tasks 24 and 39); names
        in code the compiler removed are listed (`removed`) and their lookup is not compared.
        The resolution policy is one file, `src/scopes/names.rs`. 184 facts comparisons, each
        agreeing with CPython but the 9 known; the sabotage matrix
        (`crates/eess-py-native/tests/sabotage.py`, about a minute) has 52 rows, each red.
  - [x] Task 20: the wide comparison (`record/py/wide.py`): six projects cloned at pinned
        commits (`clone` checks each commit), each `.py` and `.pyi` file recorded by the facts
        oracle in one process per CPU and read by the native example `examples/wide.rs`, compared
        as the cases runner compares. 10,405 files and about 1.43 million facts a version, in 81 s
        for 3.12.15 and 3.15.0 together. Recording it showed the recorder quadratic on large files
        (`ast.get_source_segment` splits the source on each call; the imports were walked for each
        read): now linear, the committed cases unchanged. Its first run, task 21's to make green:
        9,436 files agree on 3.12 and 9,521 on 3.15, 356 refused by both; the rest are compile-time
        errors eess-py reads ([bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)), 286 files whose scopes differ, the recorder failing on
        about 28, and a few lookups and a qualname.
  - [x] Task 21: the wide comparison green on 3.12.15 and 3.15.0: 9,753 and 9,839 files agree,
        356 refused by both, and none differs but the known kinds, each a later task's (task 7's
        grammars and compiler errors, [bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md), 295 and 209 files; task 8's encodings and NUL
        byte, 2). About 1.44 million facts a version, about two minutes for both. What it found
        in the engine, each now a case: a generator expression that is a call's only argument
        starts at the call's parenthesis; a `try`'s parts are visited as 3.12 and 3.13 on order
        them; a module's or a class's annotated assignments share one annotation scope from 3.14;
        a lambda or a comprehension in an annotation no table holds has no scope. In the
        recorder: a definition in removed code (no code, so no qualname, null and not compared),
        a type alias named as its class, a type comment CPython cannot read, an encoding
        cookie, a NUL byte, and annotations the compiler folds or removes. The sabotage matrix
        now builds in a target folder of its own (sharing the checkout's let a sabotaged build
        pass for the checkout's): 58 rows, each red.
        The testing review of tasks 20 and 21 (2026-12-13) found the "folded annotation"
        exemption leaving every annotation under `from __future__ import annotations` out of the
        comparison (27,000 facts on 3.12, 39,000 on 3.15), and a lambda or comprehension in a
        function body's annotation given no scope on 3.14 and 3.15, where CPython gives it one in
        the function's annotation scope. Both fixed with cases; a removed name's binding is now
        compared, only its lookup is not; the recorder's fused loads are matched by code and
        name; a removed definition's qualname comes from where it is written. What is not
        compared is printed and pinned: `what_the_comparison_leaves_out_is_pinned` for the cases,
        and `record/py/wide-expected.json` for the wide run, which holds each version's files,
        facts, kinds (the known ones among them) and exemptions, red on any change until
        `--update` records it; `compare` checks each project's pinned commit. The wide run: 0
        files differ, 1,519 and 1,630 lookups in removed code not compared, every binding
        compared. The sabotage matrix copies with fresh timestamps (a copy keeping the sources'
        took the last row's build for its own): 69 rows, each red.
- [ ] C. Resolution (tasks 22 to 29). Built in the order 24 to 27, then 22 and 23: the resolver
      first, so the request carries what the resolver proves it needs, and the seam, which every
      dialect shares, changes once.
  - [x] Task 24: the resolver (`src/resolve.rs`), written from importlib's finders (the plan's
        "ported" had no code to port: the spike's went with the lab): the built-in importer, the
        frozen importer (a frozen package's submodules among the frozen names, by
        `frozen_package_names`, the interpreter's `_imp.is_frozen_package`), and the path finder
        over the roots then `sys.path`, each folder as `FileFinder` reads it (a package's
        `__init__`, else a module, by the extension suffixes, `.py`, `.pyc`, else a namespace
        portion), a submodule in its package's locations, the folders read once and kept. A file's
        module by the longest root; a relative import from it; a path entry that is a file
        declined (`zip-path-entry`). `qualify_relative` fills the qualified name of what a
        relative import binds, which task 19 declined. Proven on the fixture
        (`cases/py-resolve`, recorded by `record/py/resolve.py` with `PathFinder._get_spec`, the
        plan's oracle: `find_spec` reads a namespace subpackage's parent from `sys.modules`): 180
        imports on 3.12 to 3.15 agree, 20 relatively bound names qualified as importlib resolved
        them, 4 bound twice declined; eess-py's own reading pinned in `tests/resolve_limits.rs`;
        16 sabotage rows of the resolver, each red (85 in the matrix).
  - [x] Task 25: the standard library by name, in the resolver (`stdlib`, only where no finder
        finds the module): `os.path` (frozen on 3.12 and 3.13, by name from 3.14),
        `collections.abc`, `json.decoder`, `msvcrt` on the fixture; `from os import path` and
        `from collections import abc` stay a file question (an attribute: `os` is no package).
  - [x] Task 26: the executing oracle beside the non-executing one (`record/py/resolve.py`,
        `executing`: `importlib.util.find_spec` in a process of its own for each import) and the
        runner's check of it: all 192 imports agree with both oracles but 16, listed in
        `cases/py-resolve/known-differences.json` with their causes (a parent package that raises
        when imported, finding 4135; a module a standard-library parent puts in `sys.modules`,
        decision 1); the list is exact both ways.
  - [x] Task 27: the declines of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3, each by name, never "not found": a module no
        file was found for while a finder of the environment's own is on `sys.meta_path`
        (`meta-path-finder`, by its class: an editable install's) or a `.pth` line runs code
        (`pth-import`); `__main__` (`main`); a submodule of a package whose `__init__` assigns its
        own `__path__` (`assigns-path`, read from its facts: `assigns_path`); a path entry that is
        a file (`zip-path-entry`, task 24); and the calls that import by a computed name
        (`dynamic_imports`: `importlib.import_module`, `__import__`). The environment's finders
        and `.pth` lines come from the host (task 22); pinned in `tests/resolve_limits.rs`. The
        sabotage matrix: 94 rows, each red.
  - [x] The review of tasks 24 to 27 (2026-12-13), fixed: the standard library by name answered
        a module whose top-level package a root holds (the project's own `calendar` package made
        `import calendar.missing` "stdlib", and both oracles wrote the same); the fixture did not
        hold the search order (a package before a module, `__init__`'s suffix order, extension
        modules before source, an early namespace folder against a later package or module,
        symlinks followed, a frozen submodule of a package on disk, each entry's index: each now
        a case, the recorder computing the index and writing a symlink's own path); the executing
        oracle left 28 `__pycache__` files in the fixture (removed; it runs with `-B`, and
        `the_fixture_holds_no_bytecode_an_oracle_wrote` guards it); `assigns-path` read only the
        project's packages and missed forms (now any package's `__init__` that names `__path__` or
        declares a namespace, by its source, fail-closed); the runner checks calls as well as
        references, and that a name bound past the top keeps its decline. Each resolution gains
        `origin` (`project`, `stdlib`, `third-party`) for the rules; a decline's reason is a closed
        set (`Decline`), each with its remedy. 248 imports agree with the non-executing oracle,
        and with the executing one but 22 listed with their causes; the matrix: 102 rows, each red
        (it copies links as links, and says which test each red row broke).
        Owed elsewhere: `frozen_package_names` joins the builtin names in task 22's [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
        clause 1 amendment (it cannot be derived from the frozen names: 3.14's
        `__phello_alias__`); the standard library by name answers `import json.decodr`, a typo,
        as `stdlib` (decision 1 by its letter: no folder holds it), which only the names the
        standard library installs without a file, sent by the host, can close: task 22's to
        decide with the amendment; the resolver keeps its listings in `RefCell`, one per request,
        which task 23's pool must hold (or share them `Sync`); the end-to-end proof of task 27,
        an environment read from an interpreter with a strict editable install, is task 49's (its
        reader reads the finders); a literal `import_module('a')` as an import edge is task 38's.
  - [x] Task 22: the request. `eess-py` in `eess-plan-1.schema.json`: `eess-py-environment` ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
        clause 1's data, `frozen_package_names` and an optional `builtin_names` among it, both owed
        to the clause 1 amendment decided with clause 6 at the merge), `eess-py-root` (a path and
        its reason, clause 2), and two requests, `facts` and `resolve`. The seam's schema tests
        judge them (two judged, one refused for a Python eess-py does not read, two declined for
        their shape). A library without eess-py declines it `dialect-not-in-this-binding`: the
        seam's generic arm, proven by its `eess-go` test (a test gated on the feature cannot run:
        the seam's dev-dependency on itself keeps the default features on).
  - [x] Task 23: the seam's `py` feature, in the default (the binding grows by Ruff's parser:
        `@nielspeter/eess-binding` minor, its notices regenerated, 191 crates); `src/py.rs`
        judges each request on a thread of its own with a 2 MiB stack, so neither the host's
        thread nor `RUST_MIN_STACK` decides the budget, the seam's shared pool unchanged. The
        owner said go (2026-12-13) to the panic risk as the row first stated it; the code shows
        none for the hosts (their libraries unwind, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 15), and the row now says so. A panic on eess-py's own thread
        was the fault answer but printed `thread 'eess-py' panicked` on the host's stderr and lost
        its place (finding 4159's silence held only for the calling thread and rayon's):
        `quiet::on_its_own_thread` runs the thread's work as the call's, and a planted panic on
        that thread (`{"dialect":"eess-py","op":"panic"}`, planted builds only) proves it in the
        seam's schema test, red without it.
        Proven through both hosts: `packages/core/tests/native-seam-py.test.ts` judges `facts` and
        `resolve` through the Node binding; `native/crates/eess-seam-python/tests/test_py.py`
        through the Python extension, its environment read from the interpreter that runs it (run
        here on 3.12 and 3.15; in CI a step beside `test_predicates.py` in the smoke's cells, which
        are 3.12 and 3.14 until task 67 makes them 3.15). The seam's kernel cases need stock eess
        (`native/eess-stock`), absent here; CI has it.
  - [x] Tasks 22 and 23 after their review (testing and devops). Fixed: the request's own thread
        and its stack were unfalsifiable; `tests/seam/py.rs` now runs its test binary again with
        `RUST_MIN_STACK` at 64 KiB and judges [spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md)'s deepest input from a thread that size
        (red with the thread removed, red with its size left to `RUST_MIN_STACK`). The
        environment's parsing was checked on three values; the recorded resolution cases
        (`cases/py-resolve`, every Python) are now judged through `judge`, every field of every
        import, with the dynamic imports and a relative name `qualify_relative` must qualify.
        Each answer a file can have (facts, a syntax error at its byte offset, `not-utf-8`,
        `nested-too-deeply`, `not-read`) and each refusal (no `environment`, `roots`,
        `version_info`, `sys_path`; a `version_info` that does not start with two numbers, which
        was judged as "Python 0.0"; Python 3.11) is asserted by name, and the version read is the
        one named (a module annotation's lookup: `name` on 3.12, `global` on 3.14). Nine
        sabotage rows of `py.rs` and `quiet.rs` (the thread, its size, `sys_path`, the frozen,
        standard-library and suffix lists, the version, `qualify_relative`, `package`) each go
        red in its own test. The Node and Python proofs assert the answer's structure; the
        Python one holds under `python -O`. Before 3.14 eess-py still reads a t-string, which
        CPython refuses: task 7's, as the parse cases record. Deferred, each to its owner: a
        judged refusal (`{"judged":true,"refused":…}`) fails the run in the host, tasks 56 and
        57; the release text, task 69 (the kernel ships 1.0.1 only to carry the new library,
        which it pins exactly, and the binding's 1.1.0 changelog must say what the thirteen
        `none` changesets of eess-py's crate describe, now that a library links it); the wheel
        ships Ruff's licences, task 66; the smoke on 3.15, an eess-py request in
        `smoke-requests.json` and `test_py.py` at the glibc floor, task 67; the CI build time
        Ruff adds, measured from the first run, task 63; the clause 1 amendment
        (`frozen_package_names`, `builtin_names`) with the merge, as task 22 says. This code
        has not run in CI: no pull request exists from `eess-py` before the one merge. The library's growth, measured
        on linux-x64 in the `binding` profile: 18,488,264 bytes without eess-py, 20,164,680 with
        it (+1.68 MB, +9.1 %; under `gzip -9`, 7,692,107 to 8,469,827, +10.1 %), every adopter's
        download, eess-py used or not; in the changeset. The owner accepted it (2026-12-13): eess-py
        stays in the default build.
  - [x] Task 28: resolution in the wide job, both oracles (`record/py/wide_resolve.py`, the native
        half `crates/eess-seam/examples/judge.rs`: the seam's own `judge`). `venvs` makes each
        project's venv per interpreter (`uv sync --frozen`, Django editable); `compare` reads each
        venv's environment as the host will (clause 1: the finders and `.pth` lines that run code
        among it), resolves every import with eess-py and both oracles, and holds the counts to
        `wide-expected.json`'s `resolve`. 26 projects: FastAPI, pydantic, attrs, Django (roots `.`
        and `tests`), and each of LangChain's 22 locked libraries; Ruff's resources are lint
        fixtures, not resolved. On 3.12 and 3.15, 7,364 files and 53,665 imports each (the
        spike's 33,151 superseded): every import as the non-executing oracle answers but where
        eess-py declines by name (3.12: 2,734 by Django's editable finder and setuptools'
        `_distutils_hack`, 246 by coverage's `.pth` line, 106 submodules by `assigns-path`, 1
        `__main__`; 3.15: 345, 218, 106, 1), and as the executing one (13,119 and 14,607
        distinct imports) but where a named cause says why: a parent that raises when imported
        (finding 4135; Django's unconfigured settings 994 on each, task 29's), `os.path` on 3.15
        (decision 1), one file not UTF-8 (task 8). On 3.15, 20 of the 26 locks do not install
        (pydantic-core 2.41, cffi, jiter, tiktoken, ormsgpack and pyarrow have no 3.15 wheel and
        do not build; onnxruntime none at all): those projects are resolved in a bare venv, the
        interpreter alone, their raising parents counted apart. Times: eess-py 3 to 7 s for all
        53,665 imports; the executing oracle 686 s on 3.12, 233 s on 3.15; the whole of both, 16
        min; the venvs 1.8 GB a version. Red when planted: `in_roots` answering false makes
        27,543 imports differ. The wide job found four places where the oracle did not yet mirror eess-py's classification as tasks 24 to 27 decided it (SCHEMA.md's "eess-py's classification"), and none where eess-py differs from CPython's answer:
        the search entry was the first that contains the file, wrong where entries nest
        (Django's `tests` in `.`; pydantic's editable `pydantic-core/python`), now asked of
        `PathFinder._get_spec` one entry at a time; the module name ignored eess-py's rule that
        a part of the path must be a name; a `ModuleNotFoundError` for another module, which a
        parent imports, read as "not found"; and a submodule whose package raises read as none.
        The fixture's recorder and the wide job's are now one oracle (`resolve.py`'s `ORACLE`
        and `EXECUTING`, taking roots, path and folder): re-recorded, the fixture's answers are
        byte-identical on all four Pythons but the executing answer of `broken.child`, which now
        names its `ImportError`; `SCHEMA.md` says the three rules. Measured, for their owners:
        354 files no root names, as a part of their path is not a name (Django's
        `0002_*.py` migrations, which Django imports by `import_module`, and pydantic's
        `pydantic-core/`), so their 167 relative imports resolve to nothing, checked against the classification only and never asked of the executing oracle, task 51's to weigh
        with pytest's prepend rule; `assigns-path` read by the word declines 106 `from` imports
        of a package that only reads its `__path__` (`importlib`, `django.core.management`),
        failing closed as task 26 decided. The CI job is task 65's.
  - [x] Task 29: Django's executing oracle as its test runner imports (finding 4135). Its venv
        holds the optional drivers `tests/requirements/` lists, each installed on its own: all
        but `mysqlclient`, which needs the MySQL client library this machine lacks. The oracle
        runs Django's imports with `DJANGO_SETTINGS_MODULE=test_sqlite`, and before a test
        package with `runtests.py`'s setup (its seven apps, `CONTRIB_TESTS_TO_APPS`, the package
        as an app, `django.setup()`), as a prelude `resolve.py`'s `EXECUTING` now takes (none for
        the fixture, whose answers re-record byte-identical). On 3.12, Django's imports the
        oracle could not answer fell from 1,071 (994 unconfigured settings, 73 missing drivers,
        4 by design) to 659: GeoDjango's 655, which raise `ImproperlyConfigured` without the GDAL
        and GEOS system libraries no venv installs (named apart; any other
        `ImproperlyConfigured` is red), and `tests/sphinx/testdata`'s 4, a package written to
        raise if imported. The settings alone left 247 test packages' models raising
        `AppRegistryNotReady`, which the setup answers. A prelude that imported Django before
        deciding put `collections.abc` in `sys.modules`, which 3.15's `find_spec` then gave as
        frozen (31 imports): it imports nothing unless it sets up. The whole of both versions
        now takes 23 min (the executing oracle 878 s on 3.12, 481 s on 3.15), past the CI
        table's 10 to 15 min for `py-wide`: task 65's to fit. Row 29's criterion, the imports the oracle could not answer answered, is met but for GeoDjango's 655, which need GDAL and GEOS on the machine (task 65's to install on the runner, or to keep named), and the 4 written to raise. With the drivers installed, imports declined for Django's editable finder fell from 2,734 to 2,470 on 3.12 and from 345 to 81 on 3.15: what they imported is now found. Counts in `wide-expected.json`'s `resolve`; both versions 0 imports differ.
  - [x] Tasks 28 and 29 after their review (testing and devops). Fixed: an executing error is a
        named cause only where the parts it left answered agree with eess-py (a module answered
        otherwise, beside a submodule that raised, was filed as "a parent raises": a planted row
        went green); `os.path` is known only in its shape (frozen against `stdlib`); GeoDjango by
        the message GDAL's and GEOS's absence gives (the oracle now records an error's first
        line), any other `ImproperlyConfigured` red; "not UTF-8" only where the bytes are not; a
        submodule eess-py declines is left out of the executing comparison rather than
        substituted. The executing oracle runs with `PATH`, `HOME`, `LANG`, `LC_ALL` and `TMPDIR`
        of the operator's environment and the project's settings, nothing else. Django and its
        extras resolve as PyPI stood on 2026-12-14 (`--exclude-newer`; the installed versions
        unchanged); each venv carries its fingerprint (the interpreter, uv, the lock or the
        requirements, the commit, the date) and `compare` refuses a venv made from other inputs;
        a venv is made bare only where uv says the lock cannot install (no wheel, a build that
        fails), any other failure stops `venvs`; the bare projects and the extras that did not
        install are held by name. Counted, where they were not: Ruff's 3,032 files, 7 files in
        no project, 167 relative imports that name no module; "imports asked of the executing
        oracle" for what was misnamed "answered". `--only` refuses a name that is no project;
        `--no-executing` and `--only` write their report apart and are refused where `CI` is set.
        The fixture gains the three cases the four oracle fixes lacked (a `sys.path` entry inside
        a root, `root_a/vendored`; a module no import statement can name,
        `app/migrations/0002_x.py`; a package raising `ModuleNotFoundError` for another module,
        `needs_missing`), and its runner requires a difference listed as a raising parent
        (finding 4135) to be the executing oracle's error: each fix reverted, re-recorded and
        replayed goes red. The re-recording changed no earlier answer but for the message now
        beside 8 executing errors. Recorded again: every kind as before; the counts above added.
        Deferred, each to its owner: task 65, the job itself (a full run is about 266 CPU
        minutes, some 40 to 67 min on a 4-vCPU runner, past the table's 10 to 15: the executing
        oracle's answers depend only on the environment, so caching them under the venv's
        fingerprint, sharding, or the executing oracle on 3.12 alone; GDAL, GEOS, MySQL's and
        memcached's libraries installed or kept named, and which host is the reference; the job's
        `permissions: contents: read`, `persist-credentials: false`, no secrets, caches saved
        only from `main`; uv and the interpreters' patches pinned, `UV_PYTHON_DOWNLOADS=never`;
        one cargo profile for both examples (`wide.py` builds `--release`), `cargo fetch` first;
        the reports uploaded on failure; the 60 s timeout sized on the runner; the repository's
        cache budget); task 63, the `py` path filter gains `native/crates/eess-seam/` and the
        workspace's Cargo files, through which the wide job now resolves; task 51, the 167
        relative imports and Python's identifier rule, which is XID's where eess-py's `is_name`
        takes Unicode alphanumerics (`x²` is a name to eess-py, not to Python). Residual, each
        failing red, never green: the prelude finds Django's `tests` as the second root, and
        sets Django up for Django's docs' `import sphinx`, which `tests/sphinx` shadows under
        these roots; `EXECUTING`'s own standard-library test still reads a root by containment;
        `assigns-path` is declined unconditionally (task 26's decision); where neither side
        parses a file, eess-py's reason is not compared.
- [ ] D. Rules on the facts (tasks 30 to 45).
  - [x] Task 30 split, as it defines eess-py's part of the plan format (a versioned public interface,
        [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3): [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) brought back the design, reviewed by the architecture
        and enforcement lenses (round 1 blocked it: the interpreter's data inside the plan, and five
        green paths; round 2 settled both, the remaining points written into the spike for tasks
        36 to 45). Its decisions supersede this plan's sketch of the request (the layout table's
        `rules` field, task 30's field list): the family's `op: "rule"` with the environment and
        roots beside the plan.
  - [x] Task 30: the rule in the request, as [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) decided. The seam's `rule` for eess-py, through
        `recorded_rule_with` (the family's `recorded_rule`, handed the whole request), on
        eess-py's thread and stack; the environment and roots beside the plan. In the kernel:
        `recorded_rule::read_rule_steps`, the one reader of the steps every builder shares
        (`that`, `and`, `should`, `andShould`, `because`, `rule`, `excluding` texts only,
        `expect*`), `null` refused, eess-py its first user; and `file_walk::walk_marked`, a walk
        that decides on a folder by its path and reports what it does not walk. In
        eess-py-native: `project.rs` (`project({ root, scriptDirs, ignore })`, the walk by
        Python's markers, each file read to facts or to why it has none) and `plan.rs` (the
        subjects and `STEPS`, the one table of which subject reads which step, written out as
        `steps.json`; the rule's sentence; its receipt through the kernel's `evidenced`, with
        `leftOut`). Judged now: `modules()` with `resideIn` and `doNotResideIn`, enough for the
        kernel's assertion-less finding, the misplaced-filter advice and the zero-loaded finding
        on an empty walk; every other subject and step is refused by name with the task that
        judges it, a file with no facts and an unreadable folder refuse the rule until task 37
        reports them as causes, and `select`, `satisfy()`, a `scriptDirs` entry no root holds and
        a Python eess-py does not read are refused. The schema gains `eess-py-rule` and
        `leftOut`. Proven: the kernel reader's reason precedence and refusals, the marked walk,
        the leave-out decision (a hidden package kept; the claim also named a package `build`
        and a stub package `venv`, which held no marker and so could not fail: corrected after
        the review, below), each refusal by name, the rule's receipt and its schema; five sabotage
        rows (misplaced filters ignored, `doNotResideIn` read as `resideIn`, `sourceEmpty` never
        set, a declined file judged, a package left out by name) each red, the second only after
        the test's project gained a third file outside `app/` (run by hand: only the first and
        fourth were committed, with tasks 31 and 32; the second and third are committed after
        the review, below, and the fifth stands as its two package rows). Here the kernel's and gherkin's
        recorded replays fail as they do at HEAD: stock eess (`native/eess-stock`) is absent, and
        5 kernel cases (`walkFiles`, `generateBaseline`) differ on this machine before and after
        this change alike.
  - [x] Tasks 31 and 32: the reference evaluator and the rule cases ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 12).
        `record/py/rules.py` judges each rule of a set in Python: whether each file reads is
        CPython's answer (`ast.parse` by each interpreter); the walk, its own picomatch globs, the
        filters, `examined`, `leftOut` and the kernel's outcome for the rule's shape are eess-py's
        semantics written from the spike, apart from the engine's code. `tests/rule_cases.rs`
        replays each rule through `plan::judge` and compares the receipt and the verdict of the
        kernel's own `terminal::check`. Three sets: `shape` (every rule shape task 30 judges: no
        `should`, no condition, a misplaced filter, each selector and a negated one, zero examined,
        `expectEmpty` and `expectNonEmpty` (not `expectAllExcluded`, which nothing eess-py finds
        yet can show: task 44's; the claim said each `expect*`, corrected after the review), an
        empty walk, the caller's `ignore`, a package named `build`, a venv named
        `env`, a hidden folder, three kinds of link), `declined` (a syntax error and a file not
        UTF-8 refuse a rule only where its filters admit them), and `breaks`: [spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md)'s
        variants and its corrections and the spike's own, 18 cases whose verdict (red or green,
        and whether a condition, a cause or the kernel's configuration finding reds it) is written
        by hand, each `pending` on the task the engine refuses it for (36, 39): the runner fails
        once one is judged until its `pending` goes and its verdict holds. On four interpreters:
        60 rules judged and compared, 20 refused by name, 72 pending. `node_modules` is left out
        of the fixture (the repository ignores it); the seam's own test holds that marker. The
        spike's prototype counts and the lab's pydantic counts, which tasks 31 and 34 cited, went
        with the lab: these cases are the proof in their place. SCHEMA.md gains `eess-py-rules/1`;
        `tests/sabotage.py` gains four rule rows (misplaced filters ignored, hidden folders
        walked, a step pointing at the wrong task, a declined file judged), each red.
  - [x] Tasks 30 to 32 after their review (architecture, testing, enforcement; 2026-12-15). The
        two blocks: the leave-out unit test now gives each package a marker it overrides
        (`build` and `venv` holding `pyvenv.cfg`, a hidden package and a hidden stub package),
        and the `shape` fixture gains `.pkg/` and `.stubs/`, so dropping the package rule, or
        reading `__init__.py` alone, reds the unit test and the rule cases (48 then, 76 once the
        `shape` set grew) (two sabotage rows,
        `rule: the package rule dropped` and `rule: a stub package not a package`); an
        unreadable folder has its tests, the kernel's `a_marked_walk_reports_a_folder_it_cannot_read`
        and the seam's `a_folder_the_walk_cannot_read_refuses_the_rule_by_name` (the refusal
        names the folder and task 37), each red with its branch removed, each failing rather
        than passing where a folder of mode 000 can be read (as root); the eess-py half, which
        only the seam test held, gains the crate's own `a_folder_the_walk_cannot_read_refuses_the_rule`
        and a sabotage row after the re-check.
        The walk and its refusals (enforcement F1 to F3, F5; architecture F6; testing F-6): a
        folder the rule names, a `scriptDirs` entry or a request's root under the project's, is
        walked whatever marks it, and so is each folder on the way to one, whose other contents
        stay left out by its marker (disclosed as entered only toward a named folder); a named
        folder behind a link, or a root that is not there, refuses the rule by name, never only
        `leftOut`. This amends [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 3: the caller naming a folder is evidence
        that outranks a marker. A link to a folder is disclosed with the count of the `.py`
        files behind it (following no further link) and whether it links a package; a count
        left out holds a link to a file, as the walk would keep it (the evaluator no longer
        counts by `rglob`). A refusal names its path from the working directory, and the runner
        matches it in backticks. `select` names task 37, `excluding()` with a pattern task 80;
        tasks 35 (the dead-glob findings of the spike's points 7 and 9), 36, 37 and 80 carry
        what had no task. The `breaks` verdicts gain `target` (point 7's finding of its own
        message: the misspelt and the renamed target, which said `config`), "dynamic" is a
        `cause` (point 8, task 37; it said a violation of task 38), and three cases: a hidden
        script folder the caller named (red, violation), a file in a hidden folder and a venv
        the caller did not name (green: not the project's source by Python's markers,
        disclosed), an empty root under `expectEmpty` (red, config). Proven: the hand-written
        `a_folder_the_rule_names_is_walked_whatever_marks_it`, the `shape` cases of a named
        hidden folder, a folder on the way, a root a venv marker would leave out, a root behind
        a link and one not there, and five sabotage rows, each red. A `scriptDirs` existence
        check was dropped here as unfalsifiable; the re-check found the case it missed (an entry
        outside the project's root), and it is restored, below. 88 rules judged and compared, 28 refused by name, 84 pending.
        The runner and the evaluator (architecture F7, F8; testing F-1 to F-5, R-1, R-2;
        enforcement R6): the runner sends each rule as the seam reads a rule request, through
        `plan::rule_request` (the request's environment, Python and roots read by the new
        `request.rs`, which the seam now calls too), with each interpreter's recorded
        environment, and hands the receipt behind the answer to the kernel's terminal: it
        rebuilds nothing of the answer. A set is whole as the other py runners check it (each
        CPython claimed, every rule answered on each, at least one rule), and `rules.json` and the
        fixture are pinned by digest (`inputs`), so an edited fixture or plan is not replayed
        against a stale answer. Every finding is compared: the kernel's by kind, the misplaced
        advice matched by its own words and an advice none of the three `unrecognised`; any other
        by file, element and line against the evaluator's `findings` (none yet). A pending case
        must be refused naming "task N judges it", a refusal's path matches in backticks, every
        `breaks` and every pending case carries its verdict, and `compared` and `refused` are
        asserted apart (no `pending > 0`). The evaluator reads each file as CPython does
        (`ast.parse` of the bytes, so the byte-order mark and the coding cookie are CPython's),
        with decision 3 on top; a new set, `encodings`, holds a BOM, a UTF-8 cookie, an ASCII
        cookie over ASCII, and a latin-1 cookie, which the engine judges until task 8: its four
        answers are the set's `known-differences.json`, citing task 8, a ratchet that fails once
        they agree. `shape` gains `expectNonEmpty` over a selection, `.should().that()`, a glob
        naming a hidden package, and two `ignore` globs over one folder. Proven, each broken by
        hand and red: an edited fixture byte, a stray finding, the cookie file declined (the
        ratchet), and `a_verdict_is_read_by_the_kind_of_what_reds_the_rule` (`verdict_kind`, a
        garbled advice). `sabotage.py` gains task 30's two rows that were run but not committed,
        runs the crate's unit tests and the kernel's `file_walk` and `recorded_rule` tests too,
        and holds five kernel rows; the reader's `null` row survived until the kernel's test
        gained a dialect step given `null`. 100 rules judged and compared, 32 refused by name, 84
        pending, 4 differing by task 8's cause.
        The schema and the step table (architecture F1, F3): `eess-py-rule` requires
        `environment` and `roots` but where `describe` is true, as the engine does (the seam's
        schema test sends a rule without each, declined for its shape and invalid, and a
        description without both, valid; red with the schema as it was). Each step in `STEPS`
        says what it takes (`args`: none, one glob, names, one made value, an options object),
        and `read_step` reads a step's arguments by it, before whether it is judged, so a step
        written wrong is refused for its arguments (a sabotage row reading every step's as a glob
        is red); `steps.json` writes eess-py's API (`subjects`, `steps`) apart from the build's
        `progress`, and task 81's row says the description becomes the source
        ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3), `STEPS` checked against its API part. The kernel's reader says
        it is eess-py's subset of the family's, whose migration, with the assertion gate written
        three times, is [bug 0738](../bugs/0738-the-family-reads-the-shared-rule-steps-six-ways.md); the marked walk passing over an entry it cannot read
        (and a left-out count too low) is [bug 0739](../bugs/0739-the-marked-walk-passes-over-an-entry-it-cannot-read.md). `node_modules`' reason no longer says
        it holds no source beside its count. Residual, each recorded where it is owned: the
        dead-glob findings (task 35), `select` and the narrower unreadable folder (task 37),
        `excluding()` patterns (task 80), `.expectAllExcluded()` (task 44), `verdict_kind`'s
        first sabotage row and `target` (task 36), the runtime deriving the roots from
        `project()` (task 81); `leftOut` paths stay relative to the project's root while findings
        and refusals are relative to the working directory, and the zero-loaded message is
        TypeScript's, both for tasks 42 and 57, which print them; a link to a file is counted for
        itself and for its target where both are walked; a request with `roots: []` is accepted;
        whether a link to a package is walked is a decision brought back with this review, not
        taken here.
  - [x] Tasks 30 to 32 after their re-check (2026-12-15: the enforcement lens blocked task 36 on
        three items; the testing and architecture lenses blocked nothing). A `scriptDirs` entry
        outside the project's root, spelled `../tools` or absolute, refuses the rule by name, as
        one that is no folder does (restored), and `plan::judge` compares the entries with the
        roots as the walk does (`.` and `..` applied); a root under the project's root sent by
        another path than the working directory's (a link, a real path) is refused by name
        rather than read as outside and left out by its marker; the walk leaves out what lies
        beside the way at every level, not only beside the nearest folder on it (two levels
        under `.github` in `shape`); the behind-a-link refusal's remedy names
        `project(root=…)`, which the unit test applies; a link to a folder is disclosed by where
        its target lies: walked under its own path (no count), left out (counted), or outside
        the project (uncounted, so a link to a large tree is never walked to count it); a null
        in `excluding()` is the kernel's never, not task 80's not-yet; only the two path filters
        are read as path filters. The runner identifies a finding by its rule and message too,
        a listed known difference holds the engine's whole answer (another difference behind
        the same cause fails), the matrix runs `--no-fail-fast` and names every test a row
        reds, and the evaluator calls a file whose first lines are not UTF-8 `not-utf-8`, not a
        syntax error. Proven: the hand-written `a_folder_the_rule_names_is_walked_whatever_marks_it`
        (each new refusal, two levels beside the way, the three link disclosures, the remedy),
        `a_folder_the_walk_cannot_read_refuses_the_rule`, the `shape` cases of a script folder
        outside the root, two levels beside the way and an ignore glob over a hidden package,
        `declined`'s refusal under a project root, and eight more sabotage rows. The decision on
        a linked package, the resolver's file identity through a link, `Options`' keys, a
        condition before `.should()`, printing `leftOut` and bounding its counts are on tasks
        33, 34, 36, 38, 42 and 81. Residual: a root under the project's reached through a link
        inside it still takes the behind-a-link refusal; the sabotage copy once reported a row
        as surviving from a build Cargo did not redo, red when run again (a false survival,
        never a false red). The enforcement lens's second re-check (279941be) found nothing blocking and
        three messages that refuse rightly but say the wrong thing: a relative working directory
        refuses every rule naming an empty root; a `scriptDirs` entry sent by another path is
        refused as not among the roots rather than as N2's other path; a link to a folder whose
        files are partly left out still reads "which the walk enters there" (those files have
        their own entries). Each for the task that prints the run's explanation (42, 57).
  - [x] Task 33: `functions()` with `haveTypeHints` and `notHaveTypeHints`. A rule is judged in its own
        module now (`src/judge.rs`, `plan.rs` reading the plan): the subject's elements over the
        facts, selected by the kernel's own three-valued membership (`eess_kernel::undecided`,
        [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 2), a file with no facts an element only a path filter can decide, then each
        condition (`src/hints.rs`). A function is hinted where each parameter but its receiver, and
        its return, has an annotation; one partly hinted fails both conditions, each finding naming
        the places. The receiver is a method's first positional parameter, whatever its name, but for
        a `staticmethod`'s, the decorator's name read through the scopes (the project's own
        `staticmethod` makes no static method; one a `*` import may rebind is read as written, so its
        first parameter is asked for its hint). One finding per function, on its first decorator's
        line ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 10). `notHaveTypeHints` takes no option
        until task 34 decides them. A condition written before `.should()`, or after a second
        `.that()`, is refused by name, in the engine and the evaluator. `STEPS` names, for each
        subject a step is not judged on yet, its task (`pending`; `steps.json`'s `progress` too): one
        task a step could not say that `haveTypeHints` on `variables()` is task 41's.
        The facts gain, for each definition, `decorator_names` (each decorator's dotted name once its
        calls are taken off, where its reference is) and `first_line` (CPython's `co_firstlineno`),
        recorded again on the four interpreters with no earlier answer changed, and equal on the wide
        job's projects (9,753 files the same on 3.12 and 9,839 on 3.15, 0 differing, as before).
        The evaluator reads CPython's facts (`facts.py`'s oracle, run by each interpreter) and writes
        each finding by its rule, rule id, file, element, line and message, which the runner compares
        whole. Proven: the `hints` set (17 rules: rule 1's two halves, each kind of parameter,
        receiver and static method, a filter after `.should()`, `expectEmpty` and its expiry, the
        three refusals of a condition's place, a project under a root), 4 `breaks` verdicts, and the
        seam's `a_functions_type_hints_are_judged_through_the_seam`; each new case red on the commit
        before. Sabotage: 14 new rows (`hints:`, `facts:`), each red, and the five rows the move
        touched, red again. Measured ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 13): one
        rule over Django's 2,922 files takes 1.07 s (`quick` profile, one thread, 5 rules in 5.37 s),
        nearly all of it walking and parsing every file again for each rule, task 42's to weigh.
        Residual: a method made static by an assignment (`f = staticmethod(f)`) is read as having a
        receiver; a `lambda` is no element.
  - [x] Task 34 (its fourth option, `publicOnly`, taken out again by the review below: `arePublic()` of
        task 35 says it): `haveTypeHints()`'s four options, each a flag, `false` the same as leaving it out:
        `ignoreStarArgs` (`*args` and `**kwargs` are not asked for a hint), `ignoreInitReturn` (a
        method `__init__`'s return is not), `refuseAny` (an annotation that is `Any` and nothing else
        is no hint: by its last part, read through the module's imports, a string annotation's text
        among them; an `Any` the module defines is its own), and `publicOnly` (only a function no name
        of whose path starts with an underscore, a dunder's excepted, and defined in no function).
        With none given the reading is the strict one, every annotation a hint. The names are the
        build's decision ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) left them open), after the family's `ignoreTypeImports`; in
        Python they are `ignore_star_args` and so on. `notHaveTypeHints` takes no option: none of the
        four makes it stricter, and `arePublic()` filters. `Args::Options` names each step's options
        and what each takes (a flag, or one of given texts: `beFreeOfCycles`'s `ignoring`, read now,
        judged by task 38), so an unknown option and a value it does not take are refused by name, and
        `steps.json` lists them; the options given are in the rule's sentence. `examined` counts the
        elements some condition judged, so `publicOnly` over private functions alone examined nothing,
        which is the kernel's finding and not a pass. Proven: 13 rules added to `hints`, 5 `breaks`
        verdicts (one planted violation beside each option), the table's unit tests; each red on the
        commit before; 21 sabotage rows (`options:`), each red.
        The counts, on pydantic 2.14.4's package (`record/py/wide_rules.py`, new: each rule judged by
        the engine through the seam's own `judge` and by the evaluator over CPython's facts, the
        receipts compared whole and the counts held in `wide-expected.json`'s `rules`), the same on
        3.12 and 3.15, with no finding differing:

        | rule over `pydantic/**` | examined | findings |
        | ----------------------- | -------- | -------- |
        | no option               | 1,908    | 57       |
        | `ignoreStarArgs`        | 1,908    | 54       |
        | `ignoreInitReturn`      | 1,908    | 31       |
        | `refuseAny`             | 1,908    | 586      |
        | `publicOnly`            | 1,361    | 44       |
        | the four                | 1,361    | 339      |

        Its tests under `notHaveTypeHints`: 4,652 examined, 2,230 findings; Django's package under
        `haveTypeHints`: 9,622 and 9,622. The lab's own counts went with it (tasks 31 and 32's
        entry), so these are the first held. The run takes 48 s for both interpreters.

  - [x] Task 35: the filters, and the dead globs. `arePublic` (task 34's reading of public, variables
        too), `areMethods` (every function in a class's scope, a static method among them),
        `areAsync`, `areClassFields`, and `haveDecorator(...names)`: a decorator, its calls taken
        off, is named as the scopes and imports name it (`src/names.rs`, which task 39 reads names
        through too): `functools.cache` holds of `@cache`, `@memo` imported as it and
        `@functools.cache`; `property` and `builtins.property` are one name; a name the module binds
        itself is read as written (`name.setter`) and after the module's own (`app.deco.login`). A
        name a `*` import may bind, one imported from two places, one imported past the top-level
        package and a decorator that is no name (`@decorators[0]`) leave the function undecided
        ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), only where what they may name is asked for and no other filter decides: refused
        until task 37. A name that is no dotted name (`'@cache'`) is refused by name, for every step
        that takes names. `variables()` is a subject now, with its filters and no condition (task
        41's), so `areClassFields` has its cases.
        The dead globs ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) points 7 and 9; `src/globs.rs`): a `resideIn` glob that matches no
        Python file the walk kept is why the rule examined nothing, the kernel's dead-glob finding,
        which `terminal::evidenced` now makes from the receipt's `dead_glob`, carried in the answer
        (`deadGlob`; `undecided` too, for task 37); a `doNotResideIn` or `project({ ignore })` glob
        that matches none leaves nothing out, whatever the rule examined, so it has a kernel finding of
        its own words (`vacuity::dead_exclusion_violation`: the dead-glob one says "examined zero
        units", which would be false). A negated glob is read as the other filter's. Each says why:
        files the project's `ignore` or a left-out folder holds, with their count and the folder's
        reason; a link it names; files that are not Python; a folder named where files are matched,
        with the glob to write; a hidden name `*` passes over; a glob written from the working
        directory; or no such path. `.expectEmpty()` declares a selector that matches nothing, as in
        the family, and never a dead exclusion; a project with no Python file is the kernel's
        zero-loaded finding alone. No other dialect's answer changes: none sends a `dead_glob`
        through `evidenced`, and the two fields are left out where a receipt has neither.
        Proven: the `filters` set (59 rules: each filter, each way a decorator is named, each
        diagnosis), 4 `breaks` verdicts (a dead selector; a dead `doNotResideIn` and a dead `ignore`,
        each the only thing that reds its rule; a decorator a `*` import may bind, pending on task
        37), the kernel's `a_dead_glob_is_said_for_the_generic_finding_of_nothing_examined`, the
        seam's `a_dead_glob_is_a_finding_carried_with_its_diagnosis`; each new case red on the commit
        before, but the four that hold what does not change (a dead selector declared empty or
        non-empty, a negated selector that matches files, a project with no Python). Sabotage: 31 rows (`filters:`, `globs:`), each red. On the wide job's projects
        (`wide_rules.py`), 4 rules of the filters over Django and LangChain's core agree with the
        evaluator on 3.12 and 3.15, examining 281, 181, 71 and 13 functions.
        Residual: a decorator reached through an assignment or a re-export (`cached =
functools.cache`, `from app.compat import cache`) is named where the project binds it, not
        followed: whether a plain alias is followed is task 39's, for every name alike.

  - [x] Task 36 (what an import names and whose a file is were decided again by the review below):
        `modules()` with `notImport` and `onlyImport`, and their targets `files(…)`,
        `modulesNamed(…)`, `stdlib()` and `thirdParty()`, one or more of them, each read and refused
        by name (`src/targets.rs`; a negated `files` glob and a glob given to `modulesNamed` among the
        refusals), and all in the rule's sentence. What an import names (`src/imports.rs`) follows
        [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 11: the module it resolves to and the submodule of a `from` import; one finding
        for each import, on its own line, naming the import as written, the module, its file and the
        target. A file has one identity, its real path (decided 2026-12-15): an import reached through
        a link to a folder is the file the walk read, by its path and by every module name the roots
        give it, so `modulesNamed('myapp.infrastructure')` finds an import of the same file through
        `myapp.infra`; one behind a link to what the walk does not read is not known, never outside
        the project and never a pass. Decided here, each with a case: an import under
        `TYPE_CHECKING`, in a function or under `except ImportError` counts as any other; an
        import of `__future__` is the compiler's and no dependency; a file the walk read is the project's even
        where the interpreter's path holds it, so `thirdParty()` never names it; `onlyImport` asks
        that every module an import names is allowed, the package of `from app import db` among them
        ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 11 read as written).
        A target that names nothing is a finding of its own words (point 7): a `files` glob that
        matches no file the walk kept, each glob on its own, with task 35's diagnosis (files the walk
        left out among it); a `modulesNamed` name no root and no path folder holds. `.expectMissing(…)`
        declares a name missing on purpose; it is a finding once the name has a module, and refused
        where no condition names it. These findings say nothing of a project with no Python file,
        which the kernel does.
        No commit judges an import it cannot place: until task 37 such an import, and a target eess-py
        declines, refuse the rule by name, as a file with no facts does.
        The evaluator resolves through importlib's finders (`resolve.py`'s oracle, over the case's
        roots and path) and writes the semantics apart. `rule_cases.rs` reads `target` as a kind of its
        own, a green verdict must say what was left out (`leftOut`), and the hand-written verdicts are
        checked by a test of their own, `the_verdicts_written_by_hand_hold`, against the engine alone:
        144 held. Proven: the `imports` set (75 rules: rules 2, 3 and 7's shapes, each form of import,
        each target, links, namespace packages, two roots, optional imports, each target fault and
        refusal), 15 of the `breaks` cases now judged and 10 added (one more pending on task 37); each
        new case red on the commit before. Sabotage: 32 rows (`imports:`, `targets:`), each red, 9 of
        them by a hand-written verdict too.
        Residual: a name another module re-exports (`app.compat.db`) is named where it is imported
        from, not followed (task 39's).

  - [x] Task 37: what a rule cannot judge is a cause: a finding nothing suppresses, made by the
        kernel's constructor for undecided subjects, one for each cause in a rule. What an import names, whose
        a file is, how an optional import is settled and the recommendation brought back are as the review
        below left them, not as this entry has them. The refusals tasks
        33 to 36 gave in its place are gone; a commit for each task was enough, since until this one an
        import that could not be placed refused its rule.
        Subjects, which the receipt's `undecided` counts: a file with no facts (a syntax error on its
        line, with the parser's words; bytes not UTF-8; nested too deeply), an element `haveDecorator`
        cannot judge, and a folder that cannot be read, only where the rule may select a file in it:
        each path filter is asked of what the folder may hold (`locked/*.py` may select there, where
        `locked` itself does not match it), and the project's `ignore` too. The folder is in `leftOut`
        wherever it lies, and a glob that may match in it is not called dead.
        Elements, on the line of each: an import that resolves to nothing ([spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md)'s first fail-open),
        one eess-py declines (a finder of the environment's own, a `.pth` line that runs code,
        `__main__`, a package that sets its own `__path__`), one that goes past the top-level package,
        one behind a link to what the walk does not read, and each read of `importlib.import_module` or
        `__import__`, called or handed on, whatever it is imported as. A cause is the finding unless a
        target names the import by name, which is a violation of `notImport`; a name `onlyImport`
        allows does not mend an import that resolves to nothing. An import under `except ImportError`
        is settled by its name against `modulesNamed` and `stdlib()`, and is a cause where `files()` or
        `thirdParty()` asks where it comes from ([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 11). `from m import x`, where `m` is
        found, sets its own `__path__` and holds no `x`, is a cause only where the submodule `m.x` would
        decide: `from importlib import import_module` was one in every rule, since the word `__path__`
        is in `importlib`'s source.
        A target eess-py declines is a cause too, with `.expectMissing()` as its way out, where
        [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 7 said "disclosed": setuptools' finder is in most environments, and a
        misspelt target would pass in each.
        `.select()` hands back each element by name, file and line (eess-py's host holds no list to
        index), and refuses a selection a rule would report on: a subject left undecided, by the
        kernel's `refuse_undecided` ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 6), and a glob that matches no file, but for a
        selector declared empty.
        Proven: 33 rules added to `imports`, 8 to `declined` and 10 selections to `filters`; the 7
        `breaks` cases pending on this task judged and 3 added, two of them beside setuptools' finder
        (184 hand-written verdicts hold; `a call through an alias` alone is pending, on task 39); the
        crate's `a_folder_the_walk_cannot_read_is_a_cause_where_the_filters_admit_it` (8 rules, a case
        each way) and `a_glob_is_asked_of_a_folder_that_cannot_be_read`; the seam's
        `what_a_rule_cannot_judge_is_a_cause_beside_its_findings`,
        `a_selection_is_handed_back_by_name_file_and_line` and its schema, with the two answers' shapes.
        Each
        new case red on the commit before, but three that say what is no cause (an optional import and a
        declared target beside another finder, a `*` import of a module without `import_module`).
        Sabotage: 23 rows (`undecided:`, `select:`), each red. On the wide job's projects
        (`wide_rules.py`), 9 rules of imports over FastAPI, pydantic, attrs, Django and LangChain's
        core agree with the evaluator on 3.12 and 3.15, causes among them, their counts held apart.
        **Brought back, not decided here:** an import that resolves to nothing is a cause for every
        target, as [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 11 pins. Measured on 7 packages of the wide job (1,353 modules, 3.12): a
        rule that forbids a name gives 202 such causes and one that forbids the tests 251, of which 1
        and 2 name a module some file of the project could be (a missing root); the rest are packages the
        environment does not hold (mypy, MySQLdb, `annotationlib` before 3.14), whose own name already
        says they are neither the name forbidden nor a file of the project. Recommended: where no
        walked file could bear the import's name, its name settles it against `modulesNamed` and
        `files()`, by [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 4; the project's own broken import and a missing root stay causes.
        Residual: a call of `exec`, `runpy` or `spec_from_file_location` is not read as an import; a
        literal `import_module('a.b')` is a cause and not yet an edge (task 38's); a file only CPython's
        compiler refuses is judged ([bug 0694](../bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)).
        Fixed on reading it again, before any review: where a found file lies was kept by its path alone,
        and a `modulesNamed` target was placed as the project's whoever's it was, so a package installed
        inside the project's folder passed `notImport(thirdParty())` once a target had named it. The
        place is kept for whose the file is now, and a file's names come from the file alone: one the
        project and the interpreter's path each hold by a name of its own answers to both. Six rules added
        to `imports` (114 now), four of them red before, and two sabotage rows.
        The whole matrix was run on the commit of this task: 249 of 249 rows red in 33 min, 12 of them one
        row, "a link to a folder followed", which walked the machine's temporary folder from a unit test
        whose link led there, and back into itself, until it was stopped at 19 GB. The test's link leads
        to a folder of its own now, and the row ends in seconds. The rows the fix touched, run again on it:
        each red.

  - [x] Tasks 33 to 37 after their review (2026-12-15: the architecture lens blocked on one finding, the
        enforcement lens on four, the testing lens on two). Six of the seven were false greens of one
        class: an import or a target the engine believed it had resolved, wrongly, never became a cause, and the
        evaluator shared the belief, so the comparison could not see it. So the oracle came first.

        **The evaluator asks CPython.** `record/py/rules.py` reads a package's bindings from CPython's symbol table,
        what an import is found as from importlib under every order of the roots, and a dotted name of the standard
        library from the interpreter's own; and it runs each import statement of a fixture in each interpreter,
        stopping the recording where Python does otherwise than it reads (1,557 runs on each, over the sets
        `imports`, `identity`, `breaks` and `filters`). Against the engine as it stood, 107 of 432 rules differed
        on 3.12, 51 of them green where the evaluator was red; every blocking finding was among them.

        **The modules have one owner** (`src/modules.rs`, with `src/bindings.rs`: what a module's source binds).
        A file is its real path: every path and every name the roots, the interpreter's path and the project's
        links give it are its own, for an import, a decorator's name and a rule's name alike, so a decorator
        imported through a link or another root is no longer dropped. Whose it is is asked of where it lies (the longest root
        or path entry that holds it), never of its first name: a third party's module in a namespace package the
        project shares, or beside a folder of the project's with the same name, is the third party's. What is behind a link the walk does
        not read is a cause for `thirdParty()` and `stdlib()` too (decided 2026-12-15); a file the project's
        `ignore` leaves out is the project's, whoever finds it; what a venv in the project holds is installed.

        **What is not resolved is said.** `from m import x` is an import of nothing where `m` is a namespace
        package with no module `x`, or the project's own package that neither binds `x` nor holds it (an
        annotation alone, a stub, and a failed `from . import x` bind nothing; what a module's `__getattr__` or a `*`
        import that is not read may give is a cause where it decides). `from m import *` names the submodules
        `__all__` lists or the `__init__` imports, and is a cause where which is not read. A folder with no Python in it,
        under the name of a package that is not installed, is no answer to whose the import is. `importlib.__import__` is
        an import made by name. A dotted target under the standard library's name is dead where no folder holds
        it and Python itself puts none there (measured on the four: `os.path`, `collections.abc`,
        `pyexpat`'s and `xml.parsers.expat`'s two, `typing.io` and `typing.re` on 3.12, `math.integer` on 3.15).
        An import is resolved under each order of the roots that loads its own file, so a relative import, and an
        absolute one of its own package, is its own root's whichever is given first; where the answers differ it
        is a cause naming the files. Measured before it was kept: none of the seven packages below has one, nor do
        their whole projects (5,324 modules).

        **Question 1, decided: the narrow version.** An import that nothing holds is none of what
        `notImport(modulesNamed(…))` forbids, under the enforcement review's six conditions, each with a case that
        is a false green without it (`identity`, "a name nothing has" and after): each name forbidden lies
        outside the project or is declared missing; the import is absolute and no finder or `.pth` line may serve it;
        nothing in the project's folder (ignored, left out, a link, a stub, an extension) could be imported by its
        first part, and every folder was read; nor could anything in what is forbidden; `onlyImport` settles nothing; and the
        namespace package's missing module is a cause first. Every other unresolved import stays a cause, one under
        `except ImportError` among them, which its name settled before: the code handles the absence, and says
        nothing of what the module is. Measured again on the seven packages (1,353 modules, 3.12), counted as the
        entry of task 37 counts them: forbidding the tests gives 251 causes, as it did, and forbidding a name 215, where
        it gave 202. Of those 251 a name settled 49 before, each under `except ImportError`; it settles 36 now, every
        one in the three environments with no finder and no `.pth` line that runs code, and none in the other four
        (coverage's and setuptools' lines, Django's editable install), where condition 2 keeps each. So the narrow version
        helps little where the environment holds one of those, and declaring an import is task 92's.

        **Question 2, decided: the submodule alone.** `from m import x`, where `m.x` is a submodule and `m` binds no
        other `x`, names `m.x` alone for `onlyImport`; where `m` binds one (a definition, an assignment, an import of
        something else, a `*` import that gives one, a module's `__getattr__`) or is not read, it asks for both, and
        `notImport` always does. A `*` import is read through to what it gives, so one that does not bind `x` is none. This
        changed the recorded answers of four rules of `imports` and one of `breaks` (`onlyImport` names the submodule,
        or passes where only the package was not allowed); `docs/python.md` (task 71) says it, with the forms.

        **The vocabulary.** `publicOnly` is gone (`arePublic()` is the filter; a condition no longer selects
        its own subjects, so `examined` is what the filters selected). `steps.json` says the four made values,
        `project()`'s options, which made values each condition admits, and what a step's names name, each read by
        the reader from the same table ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 2).

        Proven: the set `identity` (190 rules over 8 projects and what they have installed: each blocking finding's shapes, a
        namespace package shared with what is installed, a link from there into the project, a link to a link, to an `__init__` and
        of the project's root, the six conditions, the bindings); 119 verdicts written by hand, each red one now
        with the file, the line and the words of every finding (they told a colour and a kind before); the finding's
        advice, reason and documentation compared; `tests/rule_laws.rs`, six laws asked of the engine alone over the
        recorded projects (two conditions apart and together, the order of targets and of roots, a target nothing
        imported is, modules one at a time, two imports of one file), which caught one fault of this round's own, a file
        a linked folder of the project holds; `record/py/random_rules.py`, projects and rules made at random, the
        engine against the evaluator, the evaluator against Python and the laws again, in CI's `py` job: it found
        eleven faults of this round's while it was written, none of which a recorded case held. 127 sabotage rows
        written, 54 gone with their code (325 now). A fixture holds no empty folder any more (one, untracked, was in the recorded
        digest, so a fresh checkout was red), and the recorder refuses one; the folder that cannot be read is made by
        the crate's own tests.

        **Documented, and its limits:** a name a file has by a link, or under any root, allows it as it forbids it
        (`onlyImport(modulesNamed('app'))` allows what `app/vendored` links to), and so does a path: one reading for
        both. A linked file is judged as two modules. `from m import *` with no `__all__` also takes what another
        module loaded before it. A root that holds a module of an installed package's name (`tests/redis/`) answers for
        it, as Python does with that root first, and so does a script's neighbour for a script whose folder
        `scriptDirs` does not name, and so does the installed copy of a project whose source folder is a package itself
        (`src/__init__.py`), for a file the copy does not hold, in `src/` (`src/other.py`) or out of it (`tests/`): such a file is
        laid out as `proj/tasks.py` beside `proj/celery.py` is, where the installed one is meant. Only the roots are tried in other orders, never the interpreter's path. A folder of the
        project with an installed package's name, the package not installed, is the project's (`docker/entry.py`), as
        Python reads it there. What an installed package does to its own `__path__` without naming it is not asked, nor what a module's own
        `__getattr__` sets by a name it computes. A name a
        module binds only under an `if` or a `try` is read as bound, but where a package sets its `__path__`. A target inside an
        installed package is read for the names it holds, and one of its folders that cannot be read, or lies behind a link, is
        not said. A module that puts a folder on `sys.path` itself, and an import of a misspelt module of the
        standard library (its by name, [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 4), are read as if nothing were wrong. A module's `for` or `with` that binds the name of a submodule its `__init__` imports
        is not seen. What a module re-exports is still not followed (task 39).

        Residual, each with its task: a dead name in `haveDecorator` is silent (39); subjects dispatched by their text with a
        default (38, with `beFreeOfCycles`); one finding for a file judged under two paths (42); a brace with one dead
        half (42); `select` beside `expectNonEmpty`, and over no Python at all (56); the selection's schema, its two lists in
        one (56); a digest of the findings beside each wide count, and `wide_rules.py` and the random comparison in `py-wide` (65); `getattr(importlib,
        'import_module')` and a module's own alias of it, `sys.modules['a.b']`, `pkgutil.resolve_name`,
        `__builtins__.__import__` and `importlib` held as a class's attribute (39, which took the alias and the two functions; the trial found
        `getattr(importlib, 'import_module')` and `sys.modules['a.b']` passing still, and they are limits now, for 71); the files parsed twice, by the walk and by what
        an import reaches (42); a verdict by hand for the sets `filters`, `hints` and `declined` (65). The assertion gate [bug 0738](../bugs/0738-the-family-reads-the-shared-rule-steps-six-ways.md) names is in
        `src/judge.rs`.

  - [x] Tasks 33 to 37, what the re-checks of that round found (2026-12-15: each lens read the repaired
        engine again. Architecture blocked on one finding, enforcement on three, testing on one, which is one of
        enforcement's others). All five were false greens the engine and the evaluator shared, and each has a case that
        was green before and a verdict written by hand.

        **What Python found is not always what the code means.** An installed copy of the project answers for a file
        of its own where a root is not given (`pip install .`, then a rule over the source): the import is not known, and says
        which file and to give its root. It asks of files only, and not under a root that is given, where Python
        looked and took the other: measured on the five projects, a folder with no `__init__` counted as one made
        nine false causes in FastAPI (`docs_src/opentelemetry/`), so it does not. A package of the project that
        replaces its `__path__` may hold another file of the name first; one that adds to it, only where a
        folder that is no package lies between, which the random comparison found. A name a package binds is
        what is imported, whatever its path holds: eleven causes fewer in Django. `from os import path` names `os.path`. A name a plain module binds nowhere
        is an import of nothing. A target whose folder holds no Python is dead. An extension and the source beside it are one module.

        **A second look by two lenses** (architecture and enforcement, the same day) blocked on two findings, both of
        the repair itself: a name a package binds only under `try` or `TYPE_CHECKING` hid the installed submodule, and
        a file that no order loads was asked of too few orders. Fixed with them: five ways of writing a `__path__` read
        wrongly; a package that takes an installed one's path, against `thirdParty()` and that one's name; a source folder that is a
        package itself (`src/__init__.py`); a plain module whose names are not read, beside a file of the project of that
        name; `onlyImport(thirdParty())` where the project bears the name; and a decorator from any of these, whose function a
        filter dropped without a word.

        **A third look** (enforcement, the same day) found no false green of that commit's, and one false cause that blocked: an
        installed package was not known wherever a package of the project has a module of its name, which is the layout
        Celery documents for Django (`proj/celery.py`). A file of the project in a package now stands in for an installed module only where
        the installed package holds the importing file too, so is a copy; the hand verdict of `src/other.py` changed with it, from a
        cause to the limit above. With it: a package that only reads its `__path__` gives what it binds, and a name that
        is deleted again (`del`, `except … as`) settles nothing. The wide run could not see the first, for none of its rules
        asked of such a module: it has one now for each module of a project named as what is installed beside it (10 on 3.12, 6 on 3.15). Before
        the repair two of them, in `langchain_core`, had 11 such causes; now none has. The causes they hold, 98 on 3.12, are of other imports: a module
        that is not installed, beside a `.pth` line or a finder that may serve it (83), and an `import_module` or `__import__` (15).

        **A package's own `__path__`, from the tree** (2026-12-16). The re-check found a false green the repair had opened, and the third of
        its kind: `iter_modules(helper.more(__path__))` read as a read, because what a package does with its path was decided by matching
        the text of lines. It is read from the parse now (`src/own_path.rs`): a few forms are known to read the path or to add to it, and
        every other replaces it, so a form nobody thought of is a cause and not a pass. On the code before, 15 of the 61 new hand verdicts
        were wrong, six of them green; two more were causes there for a word on their line, and fall under the first limit below. With it, from the same re-check: a name bound in a tuple or a list is bound; a `del` in a function or a class
        is of its own name; and `from . import x` is no other binding of `x`. The same habit was looked for everywhere: an annotation that is `Any` was read by its
        text (`r"Any"`, `"A" "ny"`, `"\x41ny"` and one over several lines passed `refuseAny`), and is read by its tree.

        What may change the path without naming it (`exec`, the module's names as a whole, the module itself, a `*` whose `__all__` is not read)
        is taken to add to it: a module the package's own folder holds is the one found, and one it lacks is not known. It replaced the path
        at first, and the five projects showed no harm, but for an `__all__` summed from other modules' lists (`django.db.models`, 29 causes a
        rule: such lists are followed now) and a module's own `__getattr__` (`pydantic/__init__.py`, 944 causes a rule: not asked of the names
        it computes). The enforcement lens then took each of 285 installed packages as the project: 45 of them gained 20,753 causes, every
        one false, for a line like `__locals = locals()` (`httpx`, `trio`, `sqlalchemy`). Now 705 stay, in 12 packages: 452 for a module in a folder that is
        no package, under a package that reads `sys.modules` (`setuptools`, `chromadb`), and 253 for a name no folder holds (`zmq`, `psutil`, `filelock`). Reading
        `sys.modules.pop('x')` and `assert __spec__` as harmless would take 306 of them; recorded, not built. `wide_rules.py` takes
        each installed package as the project now (18 s), so the next such rule shows it.

        Limits, for `docs/python.md` (71) too. A change of the path that does not name it and puts a folder before the package's own is not seen:
        put together as it runs (`'__pa' + 'th__'`), given by a `*` from a module whose `__all__` is not read, even where that names it
        (`sorted(['__path__'])`), or by way of `__globals__`, a frame, `builtins` under another name, or the package's own name as a
        text (`sys.modules['app']`). Nor is one made outside the package's `__init__`: by a helper given its name (`grow(__name__)`), or by another
        module, its own among them (`app.__path__.insert(…)` in `app/grower.py`). What a module's own `__getattr__` sets by a name it computes
        is not read. Of an installed package only a change that names its path is asked, by an alias or a helper too, and not what a `*` import gives it. Whose a name of it is is then not known
        (`thirdParty()`); a rule over `files()` is a cause only for `import ext.x` where no folder of its own holds `x`, and takes `from ext import x`, and
        an `x` of its own, for the installed package's. Asking
        the rest would make 41 of the 306 packages installed for 3.12 not known (the folders with an `__init__` at the top of the
        environments; by their metadata, and over both Pythons, they are 358 distributions), `httpx`, `openai` and `trio` among them, and add 5 causes on the five projects.

        Over the real projects the resolver still finds every import as importlib does (3.12 and 3.15, 0 differ), and declines 52 names
        for a path where it declined 106: `django.core.management` only reads its own (`find_commands(__path__[0])`), and the 52 are of
        `importlib`.

        What an answer turns on is kept with it: a module looked up a second time forgot that the order of the roots decided it, so the second
        condition of a rule could try fewer orders than the first. And two readings that differ only in why a module is not known are two: one
        missing under one order stood in for one not known under another. The random comparison found both.

        Left, with tasks: an installed package that holds one file at the importing file's path taken for a copy (39): 11 false causes in three of 14
        installed packages, only where the rule asks about that folder; asking that it hold most of the package's files is the
        fix to measure. And for `docs/python.md` (71): in a project folder with no `__init__`, `proj/celery.py` makes `import celery` not known,
        since a script there does import its neighbour.

        **Every order of the roots, and said where not.** Up to three contested roots were all tried and a fourth
        was silently not, where the family's bounded instruments say that they ran out. What decides is now a question per name (the first part of it that is a
        module of more than one root), answered by the first root of those that hold it, so one question needs each of
        its roots first and two need each pair, the file's own root in each place among them; three or more over more than three roots are a
        cause that says so. `src/resolve/orders.rs` compares it with all 120 orders of five roots in its own test, which
        found two orders missed while it was written. Fifty test folders that share `helpers.py` and `conftest.py` (1,100 files) take 2.1 s where they took 4.3 s, and 1.0 s where they took 23.8 s with every file name shared. A filter asks a decorator's name under the same orders, and is undecided where an import is.

        **The random comparison** makes four roots, packages that set their path, builds beside sources and
        `os.path`; compares causes and advice too; asks the law of one file, by importlib's answers; and is red
        where too little was run. It found seven faults of the engine's more: an extension read as source, a name declined in
        one order and found in another, a package further up that sets its path, the folder that is no package under one that
        adds to its path, a submodule looked up without its order being asked of, a folder with no Python under one root
        hiding the module under another, and such a folder called dead where a package over it adds to its path. The set `identity` has 276 rules now, 66 more verdicts are written by hand, and 371 sabotage rows
        hold it all.

        **For task 38, first:** what an import depends on becomes a method of `Named`, so a cycle reads the
        same answer a rule does; an edge of `Thing::Module` is certain, one of `May` or `Perhaps` possible, and an import not known in a
        cycle leaves it undecided; a call's literal argument and a literal `__lazy_modules__` are no facts yet; and a
        module's import of itself is no cycle.

  - [x] Task 38: `beFreeOfCycles`, with `ignoring: "deferred-imports"` (`src/cycles.rs`).
        **One reading of what an import depends on.** `Named::depends_on()` (`src/modules.rs`) says it for `notImport`, `onlyImport` and
        the cycles: each thing it may load, certainly or perhaps, and whether the import only runs it (`from app import b`
        runs `app` and depends on `app.b`). The three read one answer, and a law holds them to it: each import on a cycle leads back by imports
        that `notImport` forbids, and the packages those run.
        **The oracle red first.** Python's own load of each module (`record/py/wide_loads.py`: which import statement ran while which module was
        loading, on the sources as they are) is compared statement by statement. Read naively, with the package of every import as an edge, 126 statements
        were false on four packages. The engine's are Python's: Django 206 of 206 on 4,242 imports, fastapi 37 of 37, pydantic 2 of 2, attrs and langchain-core none of none.
        And each module of each fixture is imported alone by every Python: where that raises `partially initialized module`, a cycle must go through it.
        **Decided.** A cycle is judged for each module selected and over the whole project: one finding for each import of it
        that leads back, with the shortest way. A link that is not known and may close one is a cause at that link, once for a rule, in a
        module that is not selected too, for the fix is there. **An import under `if TYPE_CHECKING:` is no link**, with the option or
        without (the architecture review): it never runs, it is the usual repair of a cycle, and eess-ts leaves type-only imports out too; `else:` and `if not TYPE_CHECKING:` count, and
        `notImport` and `onlyImport` count all three. 649 of pydantic's 651 findings with the option were by those. No option to count them: if an adopter asks, it is eess-ts's `ignoreTypeImports: false`.
        **A package that Python runs on the way is a link** (the enforcement review), but one over the importing module, which is running already: `from app.db.base import Base` runs
        `app/db/__init__.py`, and a cycle through it raises `ImportError`. So a package that re-exports its own module stays green. A package that is not installed and that the
        project does not hold imports nothing of the project.
        **A literal `import_module("a.b")` is an import**, for all three conditions, where the text is its one argument, by whatever name `notCall` finds it (through an assignment, and the project's own re-exports); one of a computed name,
        and `pkgutil.resolve_name`, stay causes. The facts gained `text` of a call, `eager` of an import (3.15's bytecode says it) and `lazy_modules`.
        **A cause says what helps**: a cycle is asked of the whole project, so leaving the module out of the rule does not, and the words say to write the import, or to make it in a function and ask with the option.
        **Unlike eess-ts**, on purpose, for `docs/python.md`: it is asked of modules and not of slices; an import in a function counts by default, where eess-ts leaves `import()` out; and the words show the way round.
        **Limits**, for `docs/python.md` (task 71): a `lazy` import used as its module loads, and a function called then, are left out by the option; a package with a `__getattr__` and a submodule of the name gives the submodule; a
        compiled module with no source imports nothing; a module that imports a name of itself (`from p.a import X` in `p/a.py`) fails in Python and is no cycle; `from typing import TYPE_CHECKING as TC` and `if TYPE_CHECKING and x:` count, as does a literal
        `import_module` under `if TYPE_CHECKING:`, each a finding that can be waived, and a constant of the project's own of that name does not; an import in a class's body is read as binding the module's name, which gives a cause
        where a submodule has it; a file that `ignore` leaves out is still followed. A package that `extend_path` spreads over two roots, where both hold a module of one name, passes a cycle or a forbidden import in silence ([bug 0746](../bugs/0746-eess-py-passes-a-cycle-through-a-package-spread-over-two-roots.md), of task 36's reading). Until task 7, `lazy import` is read on
        3.12 to 3.14, where Python refuses the file (`cycles/known-differences.json`, six answers). A name that a module may take away again (`del`) is a
        cause, 29 of them in `oracledb`. Of 285 installed packages taken as projects, with the option, 11 give a cause, 1,526 in all, 1,363 of them in the code that `debugpy` carries with it; `notImport` gives 8,001, 4 more than before: one that a literal import settled is gone, and five are of `import_module` by another name.
  - [x] Task 39: `notCall` and `notRead`, through the scopes (`src/names.rs`, rewritten; `src/defined.rs`).
        **What runs the oracle.** The set `calls` is a project Python runs: `sys.monitoring` says what each call calls and the bytecode what each read
        reads, by identity, and the recorder's evaluator must say the same, with a list of what is missed. `record/py/random_names.py` makes
        projects that run, of every way a module gives a name another name, and asks the same of them. It found five silent greens that the hand-written cases
        had not; reading the code for their like found two more, and a sabotage row that survived an eighth: a name re-exported by a module that binds it twice; a name a `*` import gives beside an import or an assignment, read here and taken by
        another module; a name that a `:=` in a comprehension binds; a name followed once though more was taken of it the second time; one past the first 64 names.
        And a name imported past the top-level package by the module it is taken of; and, under too many orders of the roots, a name
        called by another name than the one asked for; and a name that a function imports for its module, under `global`. Run again with the builtins among them, they found a ninth: a builtin's
        name that the module of a `*` import binds only where a condition holds. Reading the lines no test reached found a tenth: a name that a module
        lists in its `__all__` and serves by its `__getattr__`, as one that loads its parts when they are asked for does, may be from anywhere, and is a cause where the rule asks for it by its last part.
        **Decided.** An alias (`get = os.getenv`) is followed, as eess-ts's is, through pairs, `:=`, `global` and `nonlocal`; an opaque local is
        read as it is written. **Re-exports are followed** through the modules of the project, over this task's row, which had them
        as a limit: [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md)'s point 7 asks what a name names, and `from app.compat import getenv` passed silently. `notRead` matches what is taken of the
        name too (`os.environ.get` reads `os.environ`); `notCall` does not. `builtins.open` and `open` are one name. A call that is
        never evaluated counts: it is written to be one. A name bound by an import is certain whatever else binds it ([spike 0693](../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md)); of any other two, each is a cause where the rule
        asks for it. A name a module binds beside a `*` import that gives it too is a cause, for their order is not read.
        **How far a name is followed** was bounded three ways (256 names, 512 assignments, four parts of a loop), each wrong in both directions once (both re-checks); task 93 took the bounds out, and its entry
        says what took their place. **A builtin's name that the module binds only where a condition holds** may be the builtin: a cause. Bound by
        a statement that always runs, it is the module's (task 39's row). **A bare decorator is a call** (`@lru_cache`): Python makes it, and `sys.monitoring` says so. The name a rule asks for is followed through the
        project's own modules too: `app.old`, which `app` takes from `app.legacy`, is `app.legacy.old`; where it may be either of two, a call of one is a cause. A dotted name of a module of the project that has a builtin's
        name (`format.run` of `format.py`) is the module's.
        **A name that names nothing is dead**, for `notCall`, `notRead` and `haveDecorator`, and `.expectMissing()` declares it; what it declares is none of what an absent package gives. What the standard
        library's modules hold, the interpreter says: `named_stdlib_modules` of the environment, with `builtin_names`, both required of a rule, a wrong shape refused, and a module left out a cause
        ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1, an amendment proposed there; the host reads them in task 49). `datetime.now`, `logging.warnn` and `hashlib.md55` name nothing, and
        `re.DOTALL` does: every name of 624 modules on 3.12 and 702 on 3.15 is asked by the wide run, 0 said wrongly (`record/py/wide_names.py`). A name of a platform's own module (`winreg.OpenKey`) is dead on the others, where a rule declares it:
        a team on both platforms branches in the rule. What a compiled module of somebody else's holds is not known, and is disclosed by task 42.
        **On real code**, no cause for the environment, `open`, `print`, `eval`, `time.sleep` and `subprocess.run` rules on
        pydantic, Django, attrs, fastapi and langchain-core (37,355 calls and 113,459 reads in Django alone); grep found no real one the engine misses. The wide run judges
        these rules too, on 3.12 and 3.15. Of the installed packages taken as projects, 98 causes fewer: 70 of a module built beside its source, which is
        that module now, and 91 of a literal `import_module`, less 62 of those that name what is not installed, and one `resolve_name` more.
        **Run at random**, 1,600 projects of each kind: 111,636 calls and reads as Python ran them, none otherwise; and of 9,600 rules of imports and cycles one
        differed, in the reason of a dead target ([bug 0744](../bugs/fixed/0744-eess-py-says-a-dead-target-by-one-order-of-the-roots.md), from task 36, fixed after it). The first such run found a false cause of
        a cycle, where a module hides a folder of its name, and a cause said of a compiled file and not of its source; each has its case.
        **Limits**, for `docs/python.md` (task 71), each green, with an example: an object's attribute (`self.get`), a parameter and its default, what a list or a dict holds, `getattr`; a name given by an expression
        (`g = os.getenv if x else y`, `with … as g`, `for g in …`, `match`, a starred target), and a call of one (`(f if x else g)()`, `import_module("os").getenv()`); a name in a string (`x: "list[Any]"`, `cast("Any", x)`); the standard library's second names (`io.open` and
        `open`, `posixpath.join` and `os.path.join`); what a third-party package hands on (`shutil.os.getenv()`); a builtin called above the statement that rebinds it; and that two imports of one name (`try: import simplejson as json`)
        are a cause that nothing waives. From the re-checks: a wrapper taken by `getattr(w, "load")(…)`, which is an alias of `import_module`, is silent, for the assignment is followed and says nothing more, where a wrapper handed to a call or a list is a cause;
        `try` and `except ImportError` that both bind a builtin's name, or an `if` whose last `else` raises, are read as binding it perhaps, a cause whose words are not right there (1 call in 15,552
        installed files); `_open = open` beside the module's own `def open` is the module's; `notCall("p.f")`, where `p` takes `f` from one of two modules, is a cause at a call of either by its own name. Whether an `import_module` is handed on is told by its line: `c.z = r = import_module` and then `c.z(…)` is silent, and so is `r = 1; (r := import_module)(…)`, where an assignment in a function, under `global` or
        over several lines is a cause though the call is read (3 such assignments in 15,552 files); to ask the statement's own targets is right in each, and whoever next opens `src/imports.rs` does it. A function's own alias of `import_module` is a cause where it is assigned, beside
        what the call finds. `examined` counts the bare decorators. `notCall` takes the exact name, `notRead` what is under it too, as eess-ts's `call` and `access` do.
        **Recorded answers that changed** in tasks 38 and 39. `py-facts`: 51 inputs, every value as before but `catches`, whose names now hold their place (for task 40), with the fields `text`, `eager`,
        `lazy_modules`, `aliases`, `imported`, `opaque` and `decorator` added, and a call for each bare decorator; three inputs new. `hints`, `declined` and `encodings`: none. `breaks`: `dynamic`, a cause to a
        violation (a literal `import_module`); `a call through an alias`, judged now; `a decorator a star import may bind`, a cause to a violation (the module the `*` takes is
        read and binds no `staticmethod`). `imports`: the four rules that met a literal `import_module`, each cause to
        what the import is, and a computed one's causes in the new file `computed.py`; one rule new. `filters`: two `*`-import decorators, a cause to a violation, and
        `a selection a filter leaves undecided`, edited to a decorator that still is. `identity`: one, a new finding beside the old, `yaml.deco` names nothing; one rule new ([bug 0744](../bugs/fixed/0744-eess-py-says-a-dead-target-by-one-order-of-the-roots.md)'s); four of its rules declare the name they ask for missing, with the answer as before; its
        `uses_dynamic.py` computes its names now, so what it proves stays. `shape`: two rules of what is not judged yet, moved to task 41's subjects.
        **Left, each with its task**, from the two reviews: task 42 takes the causes of a cycle gathered once and not for each module, the graph and the names asked for built once for a project, a cycle's way shortened past
        some length and said to be (a ring of 3,000 modules writes 3,000 steps each), and a remedy in the words of a `*` import's cause. Whoever next changes `bindings::binds` or `defined::holds` makes them one: both
        say whether a module binds a name. Whoever next opens `src/modules.rs` moves `Named`, `Depends` and `Takes` to a file of their own.
  - [x] Task 40: `exceptHandlers()`, with the filter `catchBroadly` and the condition `notBeSilent` (`src/handlers.rs`).
        **In one sentence each.** A handler _catches broadly_ when it is a bare `except:`, or names the builtin `Exception` or `BaseException`, alone or among others, by whatever
        name. A handler is _silent_ when nothing it runs raises, calls, or uses the exception it caught.
        **What runs the oracle.** The set `handlers` is run by Python: each function is called with one that raises, for an exception that no handler names among others, and
        the instructions Python ran say which handlers it came into and what each did. Read naively, by the text of the type and the shapes of a body that task 15 holds
        (`pass`, `continue`, `break`, a constant returned), 29 of the 66 handlers entered were wrong; as built none is, but the two it lists, each of an object's attribute. `record/py/random_elements.py` makes projects
        that run of every way a module gives an exception a name, and bodies that tell and do not.
        **Decided.** What a name names is task 39's answer (`Modules::candidates`), so a re-export, an alias, a closure and a `*` import are followed, and a class of the project's called `Exception` is the project's.
        **Silent is what a handler does, and not the shape of its body**, over this task's row, which had the shapes: `value = None`, `return default` and `import json` swallow an error as `pass` does, and were
        green. Of 34 such handlers read, drawn from 272 in real code, each lost the error without a word. It is eess-ts's `noSilentCatch` ("must reference the caught error") with Python's two other
        ways of telling, `raise` and a call that reads the exception by itself (`log.exception("…")`). **Any call counts**, for it may log: of 30 that call and use nothing, 10 logged nothing (`getattr(…)`, `dict()`). An `assert` raises; what a
        function defined in the handler does, it does later; a class's body, a default and a decorator run there. One path of several is enough. A docstring or a comment that says why is no answer: a waiver is (task 44).
        **A name whose value nothing says may be broad**: a tuple, a parameter, an expression, a call, and what is taken of one by a `*` or a `+`. It is a cause, and its first words are that it does not matter once the handler logs the exception or raises it again, for then the rule passes it
        whatever it catches ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 4) and counts it as examined: two of the 285 packages could be made green no other way. Else it says to name the exceptions in the handler itself. With `.expectEmpty()` what is selected decides, and it is a cause.
        `select()` refuses it. The facts gained `value` of a name, `values` of a module, and `within` and `uses` of a handler. A class of the module's own beside the builtin by the same name (`if …: class Err(ValueError)`, `else: Err = Exception`) is one of two, and a cause.
        **Reading a tuple that has a name was tried, and came out.** The first review found it as a cause in 13 of 32, 12 of them narrow. It was built in the fix round, and passed silent broad handlers that had been causes, in two rounds: a list by a `*` (`RETRYABLE = [ConnectionError, Exception]`, `except (*RETRYABLE,):`) and a module that two
        roots hold; then, turned round so that any other form is not known, what an object holds, taken apart (`except (*self.errors, TimeoutError):`, `E += self.errors`), where the same answer is right for one class (`Site.DoesNotExist`) and wrong for several. By then it also made causes of narrow handlers beside a `*` import. The limit set for it was reached;
        task 95 takes it up with task 93, from the cases kept in the set `handlers`.
        **A `*` import of the standard library gives no `Exception`**, but `builtins`' own: the wide run asks each module of it on each Python. Of any other module that is not read it may, and the cause says to import each name.
        **`contextlib.suppress(Exception)` is no handler**: it is a call, which `calls().notCall("contextlib.suppress")` forbids, whatever it suppresses.
        **On real code.** The five projects have 235 broad handlers and 32 silent ones, the same as an `ast` script that shares nothing with the engine finds, and over the installed packages too, line by line, but for 6 handlers that a `*` import leaves open; 3 causes, each in pydantic: a tuple, and a parameter twice. Over
        them and the installed packages taken as projects (4,214 examined, pydantic's and attrs's in both), 1,127 findings and 35 causes: 28 of a value or an expression, 6 of a `*` import of a module that is not there, and one of a name assigned either of two. The comparison that took the tuples out gave each of the 285 packages the answer it had before them, 1,095 findings and 32 causes. Of 40 findings read, 14 of the five projects, all 40 swallow
        the error without a word; 8 say in a comment that they mean to, which a waiver is for.
        **Limits**, for `docs/python.md` (task 71), each green, with an example: what an object holds (`except self.errors:`; `Site.DoesNotExist`, 24 silent in Django, is one such, and is right); a tuple, or another name for `Exception`, that an installed package
        defines (`except lib.ERRORS:`); a name that a module of the project hands on by its `__getattr__`; a call that tells nobody (`return dict()`, where `return {}` is red); `_ = error`; a `raise` in a handler that Python or the code swallows again (a `finally` that returns or continues, a `try` inside it); `[error for error in xs]`
        under `as error`; a generator that is returned and never run. Red, though something is told: `errors += 1` and `failed = True`, which a waiver answers (44). A name for `Exception` in a tuple in a tuple, which Python refuses to catch, is a cause. What a class holds could be read
        where it assigns it (28 handlers in the packages are written `except self.x`): not built.
  - [x] Task 41: `haveTypeHints` and `notHaveTypeHints` of `variables()` (`src/variables.rs`), and `comments()` with `areTypeIgnores` and `haveAReason` (`src/comments.rs`).
        **In one sentence each.** _A variable has a type hint_ when some statement of its module or its class annotates the name. _A comment gives a reason_ when words are left once the instructions to tools are taken off.
        **What runs the oracle.** The modules of the set `variables` are imported, and `typing.get_type_hints` says which names have a hint, `issubclass` which classes are enumerations, and the objects which names hold a
        declared type. Whether a name is annotated in its scope is `symtable`'s answer, on 10,405 files: none differs. A comment made at random is made with a reason or without one.
        **Which names are variables:** those an assignment binds at a module's top or in a class, as the facts had them. What a `for`, a `with`, a `:=`, an `except … as`, a `match` or an import binds is none: Python takes no
        annotation there. `x += 1` binds nothing new, and a name that only a function makes, by `global`, has no statement to annotate. Each name of `a, b = 1, 2` is one, for `a: int` on a line above is an annotation.
        **A name is asked once for its scope**, where it is bound first, and has a hint if any statement there annotates it: a second annotation is an error to mypy.
        **Asked of none**, for nobody can annotate it: mypy 2.5.0 and pyright 1.1.414 were given each with an annotation, and mypy refuses a `TypeVar`, `ParamSpec`, `TypeVarTuple`, `NewType`, `namedtuple`, `NamedTuple`, `TypedDict` or `Enum` that a call makes ("Cannot declare the type of …")
        and both refuse an enumeration's members. So these are not asked: a class that has one of `enum`'s for a base, or a class of the project that is one, is an enumeration. Nor are `_` and the dunders (`__all__`, `__slots__`): their types are Python's or a library's,
        and in a dataclass an annotated one is a field. Where a name may be one of these or not it is asked, so that what is not known is a finding a waiver can answer and never silence; where it may be either of two that both are
        (`typing`'s and `typing_extensions`'), it is not. An unannotated name of a dataclass is asked: without a hint it is no field, which is the mistake the rule is for. An alias of a type (`Json = dict[str, Any]`) is asked: `Json: TypeAlias = …`.
        **An option that says nothing of a variable is refused by name** (`ignoreStarArgs`, `ignoreInitReturn`); `steps.json` says which subjects an option reads on. With the last of the subjects judged, the table's `pending`, and `progress` beside it, are gone.
        **Which comments:** `# type: ignore`, as CPython reads one, and the same of `pyright:`, `ty:` and `pyrefly:`; after another `#` in the comment too, as pyright reads one. One comment is one
        element, whatever it holds. **A rule says which comments it means**: without `areTypeIgnores()` it is refused by name, so that a kind read later changes no rule (the product review). What silences a whole file (`# mypy: ignore-errors`, pyrefly's) is none: each was run, and neither
        tool reads it with a reason beside it; nor is a waiver, which is its own rule's (44). **What is no reason:** the codes, in brackets or after a blank (`type: ignore [misc]`), and what instructs another tool (`noqa: E501`, `pragma: no cover`, `pylint: disable=…`), by the words that the tool knows, so `# mypy: false-positive` is one: of the 8,400 type ignores in real code that give no reason, 264 hold such an instruction, another checker's or codes after a blank.
        Words before the instruction count, and so does a ticket's number. **The line above does not**: 971 of 8,484 have a comment there, and of 22 read 6 were about the ignore. A rule with no such comment examines nothing and is red until `.expectEmpty()` says so ([ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md)); its report is task 42's.
        **On real code.** The public class fields of the four typed projects (1,805) give 240 findings: of 50 read, over them and 15 installed packages, all 50 can be annotated. Of 45 module variables read, 29 are plain values and 16 aliases of a type, which an
        author may not mean to ask. Of type ignores, 616 of 635 give no reason in the five projects, and 8,400 of 8,610 over all; each of the 81 forms of text they have was read, and none holds one.
        **Limits**, for `docs/python.md` (task 71): an enumeration whose base another package defines (`django.db.models.TextChoices`, `StrEnum` of a backport) is asked, which type checkers refuse: a finding that can be waived; a name annotated in one branch of an `if` has a hint in both; a hint in a comment (`x = 1  # type: int`) is none; an attribute set on `self` is no variable; a `NamedTuple`'s constant has no remedy in the words, for `ClassVar` fails there; Ruff's UP040 asks for `type Name = …` where the words say `Name: TypeAlias = …`, for a name written the new way cannot be raised, caught, called or subclassed, and the old way always runs; `# noqa` and the other linters' comments are none of
        `comments()`; words that are no reason count as one (`# type: ignore  # TODO`); a reason on the line above is not read, a finding that can be waived.
        **Every remedy is tried** ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 2), for the reviews found four that break the code or clear nothing: the set `remedies` makes each in a copy of the fixture as its finding words it, the finding is gone, the code still loads in Python, and mypy 2.5.0 accepts it where the rule is
        about types. 51 of them, those of tasks 33 to 39 among them. Two of task 36's did not hold, of a package that sets its `__path__` ("import the module by the folder it lies in", "by their full names"), and say now what does. Not tried: those for an environment that is wrong (a finder, a `.pth` line, an archive, no standard library), a link, and too many roots.
        **Proven**, both tasks: the sets `handlers` (36 rules), `variables` (13), `comments` (8) and `remedies` (28), 70 of them with verdicts by hand; two laws in `tests/rule_laws.rs` (one file as all, in any order of the roots; a broad handler reads the name that makes it so). The random projects say of each handler whether what it catches
        may be unknown, and stop on any other: with that they found two needless causes (one module taken by `*` twice; `TypeVar` through a module's `*`), each shared by the engine and the evaluator. Planted again, 15 of the review's 21 faults are caught by them, 8 before.
        **Recorded answers that changed** in tasks 40 and 41. `py-facts`: every input has the fields above; one value changed, of a handler that defines a class whose body raises and calls, which Python runs there; and four inputs are new. `filters`: one rule, the hints of class fields, was not judged yet and is.
        `identity`, `imports`, `calls`, `filters`, `breaks` and `encodings`: words alone, the path that a target matched, the remedies above and that of a `*` import. `shape`: the subject not judged yet is gone, and the condition not judged yet is `satisfy()` now (task 58). `imports`: three answers show the other folder of a package ([bug 0747](../bugs/fixed/0747-eess-py-names-a-folder-with-no-python-as-what-an-import-found.md), fixed with
        these). The wide facts are 6,692 more on 3.12 and 6,802 on 3.15: the lists of names given a value, and 255 comments of other type checkers.
        **Left, each with its task:** a silent handler that is meant is waived by task 44's comment; "no broad handler here" is task 94's; the limits of both go to `docs/python.md` (71).
  - [x] Tasks 93 and 95, two spikes run as one (2026-12-17): [spike 0759](../spikes/0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md).
        It recommended building both. The owner had the names built at once (below); what a tuple holds (95) waits, and is a group of its own or nothing.
  - [x] Task 93, built (`src/names/`, `src/settle.rs`).
        **In one sentence.** Whether a name is one that a rule asks for is settled backwards from that one, its parts matched from the last, over the names that the source has, so a loop ends by itself and no bound cuts a name short: `TAKEN`, `READS` and `MOST` are gone. What is left is a count of work, not of a name: past 4,096 sets of what is left of the names asked for, the rule has one cause (after the reviews, below).
        **How it is laid out.** `ways.rs` reads what gives one name what it is, in the module that binds it: its imports, the `*` imports, its assignments, the builtin. `walk.rs` follows that and answers two questions: which of the project's modules a name may be, with its classes and its gaps, whatever is asked for;
        and whether it is one of the names asked for. `sought.rs` is what a rule asks for, which the project's modules may take from elsewhere, as nodes of the same walk. `reasons.rs` reads the words of a cause from the settled answers, and `meant.rs` is what the rules ask.
        `settle.rs` answers questions that turn on one another: an answer only grows, what was given less is asked again, nothing is kept until nothing changes, and what waits is on the heap.
        **For task 42.** What is kept splits in two, and each is held by one value. `Kept` (in `Modules`): the nodes, what each leads to and what it is whatever a rule asks for, once for a project. `Asked`: the names a rule asks for and what was answered of them, once for a rule. Another condition over the same reads of Django adds less than 0.1 seconds to 2.2. Nothing is shared
        today, and sharing is not yet a small change (the architect's review, question 4): the seam sends one rule in each request, so the rules of a project would come in one;
        `named_stdlib_modules` holds what one rule's names need, and moves to the rule; and an `Asked` means something with one `Kept` only, so it takes its lifetime.
        **Where the build differs from the spike.** The spike needed a second pass, because "for certain" turned on "found": whether a doubted way counts against a name is now said of each way where it is read, so every answer only grows and one pass settles it. And the names asked for are followed as nodes
        too, where the spike kept the older code with its bound for that side.
        **Four defects of the older code**, each a case that was red on it: a package that uses what it takes from its own module was green (real in jieba and fqdn); what a package binds by the name of its own module was not seen (`from .x import x`); a module that nobody finds was a cause and, through a
        re-export, green; and 800 assignments in a row ended the process. A chain of 100,000 is followed on a thread of 512 KiB, in 3 seconds, and so is one of 2,000 modules.
        **Decided.** A read that is one of several names is a finding where each is asked for, whichever it is, and a cause where only some are. An import is what a name is, whatever else binds it ([spike 0693](../spikes/0693-how-eess-py-proves-what-a-name-resolves-to.md)). A name that is assigned here and that a `*` import gives too is a cause, and
        not a finding as before: which comes last is not read. What a package binds by the name of its own module is what the name is, and what is taken of the module may be. A name asked for by its own name is it, whatever it is given.
        The words of a cause name what is written where the ways part (`` `node` is assigned `node.next` and `tree` ``), and of several reasons the first by its words.
        **A law restated** (`several_names_are_found_where_each_is_whatever_their_order`). It said that a rule of several names finds what a rule of each does, as surely. Of `read = os.getenv` and `read = os.environ.get` a rule of either name does not know; one of both does. So where each alone is a cause it may now be a finding, but only
        where two of them are causes there, and nowhere else. `what_is_called_is_read` asks for a finding as sure or surer: of `node = os.getenv` and `node = node.f`, a call may be of another, and a read is of `os.getenv` or what is in it. Neither leaves out a file any more; nine that were written to run out of a bound were left out for their time.
        **The evaluator** (`record/py/names.py`) is another method: forwards, from each name to every thing it may be, of which it keeps what the names asked for begin with.
        **Every verdict that changed.** Of the recorded rules, 15 answer otherwise. In two a cause is a finding now (either of two names, both asked for); in six, seven causes are gone (each was a bound that ran out, and Python holds no such function there); six differ in words; and one examines the files added.
        In 285 installed packages judged as projects, with 202,793 findings, 31 reads and calls answer otherwise: 16 were green, 11 of jieba's that are findings and 5 of fqdn's that are causes; and 15 were causes and are findings, debugpy's 12 and tornado's 3 (`os.path` or `sys.argv` by either way). 44 more differ in words. In the five wide projects none of 22,320 differs, and no count of the wide run.
        Over 1,600 random projects the older engine and this one were asked the same, and Python what it holds: of the causes that are findings now and that can be asked about at a module's end, 676 hold what is asked for and 9 another thing. Each of the 9 is a name that the module imports and assigns too, or is given from one: an import decides it (above), where something else not known had made it a cause.
        No finding became green on the recorded rules, the packages or the random projects; the architect's review then built one that the walk made (B1, after the reviews, below).
        **How it was proven.** 38 more rules with a verdict written by hand: 36 in `calls`, one in `variables`, one in `handlers`. 136 rows of the sabotage matrix on the new files, each seen red, as are 87 older ones on what asks them; writing them found 25 that no case held, which is what most of the new rules are for, and one fault: a package that serves names by its `__getattr__` and has a module of the same name was green
        in the first commit, in the engine and the evaluator alike, where the older code had a cause. It is a cause again, for Python asks the package first. The laws, 1,600 random projects of each kind, and the wide run on 3.12 and 3.15 agree.
        **What it costs.** Django's 16 rules take 28.9 seconds where they took 31.7, the reads a sixth less (2.2 for 2.7); memory is up a tenth for them (629 MB for 567). The walk, what is asked for, the words and the settling are 960 lines of code, and all of the names 1,800 where they were 1,050; the evaluator is about as long as it was.
        **Found beside it:** [bug 0765](../bugs/0765-eess-py-takes-a-module-whose-own-import-fails-for-one-a-star-import-takes.md), a module that cannot load, taken by a `*`; and [bug 0766](../bugs/0766-eess-py-calls-a-name-dead-that-a-package-gives-the-name-of-its-module.md), `notCall("pkg.run")` said to name a module where the package gives `run` the function. Both are older than this task.
        **Limits**, for `docs/python.md` (task 71): a name that is imported and bound again further down is what the import says, at every read, and so is what another name is given from it; a name that two `*` imports bind, or a `*` import and a builtin, is a cause even where the rule asks for each.
        **After the reviews** (2026-12-18; the architect's and the enforcement reviews of this task). Each finding was red first, by Python, and has a case and a sabotage row. Where the evaluator held the same belief it was corrected first.
        A package that binds the name of its own module to the module _and_ to something else (`from . import kinds`, and `import enum as kinds` under an `if`) is either; the walk had said the something else for certain, a false green that this task made (an enumeration's members were no longer asked for hints) and false findings.
        An `__init__` that reads one of its own modules by the name an import of it gave (`from .legacy import x`, then `legacy.old()`, as PyYAML's does) is that module; it was green, before this task too.
        A `*` import that is not read, beside the module's own binding (`def getenv`, then `from os import *`), may give the name: a cause, where it was green.
        **Decided anew:** an import is what a name is whatever else binds it, but where every import of the name is in a `try` that catches `ImportError`. Then the definition or the assignment beside it, or the builtin of that name, may be it too: a cause. It is the accelerator idiom (`def loads`, then `try: from _speedups import loads`) and the fallback (`except ImportError: get = os.environ.get`); two hand verdicts that said the import for certain now say a cause. In the 285 packages it changes seven places: six of distro's decorators (`cached_property` of `functools`, or the class distro defines where that import fails) and one read of cffi's.
        **An answer only grows** now holds everywhere: a name asked for by its own name is read before any other way is asked, so the call of `os.getenv` above a loop no longer decides what `c()` is. `settle` asserts the claim at each change in every test (`debug_assert`), and a test asks a loop of the module's own names in both orders.
        **What is counted.** Each rule may look for 4,096 sets of what is left of the names it asks for; the most that any rule of the five projects and the 285 packages needs is 20. Past that, one cause for the rule names the names asked for and what was too large: a loop of the project's own that takes a name it asks for apart two ways doubles the sets at each step, and 18 steps had taken 9.5 GB and ended the process. `haveDecorator` says it of each function it judges after that. No name is cut short.
        **No abort.** Every recursion over the input was looked for. Made iterative, each with a test at a depth of 20,000 or more: the bases of an enumeration (`is_enumeration`; 20,000 classes ended the process), a chain of `*` imports (`binds_past` and `star_binds` in `bindings.rs`; 20,000 modules ended it; nothing of a chain is kept, so a long chain is slow, the limit below), whether a module of a `*` chain holds a name a rule asks for (`holds` in `defined.rs`), and a `__path__` put together from other modules' lists (`resolve/stars.rs`). The parser's guard refuses what nests deeper than 100 (attributes, calls, operators, lambdas, comprehensions, indentation), by name. Left: a source of several gigabytes runs out of memory as it is read, and a cycle of 20,000 modules names every module in each of its 20,000 findings ([bug 0767](../bugs/0767-eess-py-names-every-module-of-a-long-cycle-in-each-of-its-findings.md)).
        **Gaps are shared** between the names that have the same: 400 modules nobody finds, given to one name and on through 3,000 more, take 23 MB where they took 146.
        **A new word for a binding cannot pass:** what the scopes write of how a name is looked up and what binds it is read by one exhaustive match (`Binding` in `ways.rs`); another word is a cause, and a test reads every word the scopes and the resolver write from their source. The evaluator stops its recording on one.
        **The evaluator and the engine now differ** in this: the engine counts the sets of names it looks for and stops at 4,096, which the evaluator, reading forwards, does not need; that is held by a unit test, not by a recorded case.
        **Python sees what both believe.** `random_names.py` makes, in half of its projects, one of the shapes above, either way at random: the package's two bindings, the `__init__` that uses its module, the `*` beside a definition, the import that may fail, a namespace package. Each of the four fixes taken back from the evaluator, one at a time, turns 300 such projects red against Python (52, 15, 69 and 28 rules), and with none taken back they are green.
        **The law** of several names asks each name left out too: where a read that each name alone leaves a cause is found for certain by all of them, it is not found for certain without any one of them, for it may be that one. A third value is seen where a rule asks for it (`three.py`).
        **Limits**, for `docs/python.md` (task 71): an import under an `if`, or in a `try` whose handler catches `Exception`, everything (a bare `except:`) or nothing named `ImportError` (`contextlib.suppress`), beside a definition, is still the import; a module's `__getattr__` beside a binding that may fail, or that returns a module named as a submodule, is not read (green); a name asked for that one order of the roots re-exports is found under every order, for what is asked for keeps no order (the case "a name asked for that one order of the roots re-exports"); an import in a class's body that fails, a `*` of a module that is still loading in a cycle, and the `del` of a name a `__getattr__` serves are not read; where something else imports a package's submodule after the package bound its name to another, the name is the submodule.
        **After the re-checks.** The architect's re-check found no false green. What binds a name is now carried as a value (`Binder`) that the scopes give and the walk matches without `_`, so a new kind stops the build; the test that read their words is gone. Running out of what to look for is a cause at every door that asks a name: `notCall`, `notRead`, `haveDecorator`, the enumerations and declarations of `haveTypeHints`, and the functions that import by name, each as one cause for the rule, each with a test (`judge.rs`). `catchBroadly` asks for the builtins' `Exception` and `BaseException`, which no project shadows, so it cannot run out; it says so all the same. A submodule loaded after its package bound the name is [bug 0768](../bugs/0768-eess-py-reads-a-packages-name-of-its-module-as-what-it-binds-after-the-module-is-loaded.md).
        The enforcement re-check found a false green that the fixes made: the answers kept of a chain of `*` imports (`star_said`, `bindings.rs`) turned on what was asked before. A kept answer had read the asking module's own file whole, and was used again where that module is the one asking, and has run only down to the import that asks. Narrowing the key closed the reviewer's first project and not the class (the second re-check: 9 of 10,800 rules still answered otherwise alone than among all), so the cache is gone and nothing of a `*` chain is kept. Without it, the reviewer's projects (12,000 rules of `notCall` and `notRead` over 6,000 projects, each asked whole, of each file alone and of each name alone) answer alike whole and alone; with the cache of 0db1e3f2, 7 rules differ and 3 find other places. The three files of the second re-check are a case (`cyc3?.py`), green under that cache and a cause now. A law holds the whole class: in every random project, of CI's step and of the comparisons, each file asked alone answers as among all (`random_rules.py`, `alone`), for the rules of names and, of four files of each project, the rules of imports; an answer refused is not counted as asked. A cache planted to keep what the asking module said of itself turns it red: 3 rules of 300 random projects, and two laws of the crate (`modules one at a time`, 6 of 6,899; `several names`). The narrower hole of 0db1e3f2 was not met by 360 random projects; the reviewer's projects are what showed it. The sabotage rows that the merge of `eess-py` and these changes touch, 58, are each red. The claim that an answer only grows, and the code that checks it, exist only in a build with debug assertions, where every test asks it; the coverage's build has none of it. The final run of 1,600 random projects met a project that its own generator makes wrong, older than this task: [bug 0770](../bugs/0770-eess-py-s-random-projects-of-names-can-make-one-that-python-cannot-run.md).
        **Limit:** a chain of `*` imports is followed again for each name each module asks of it, so it costs the square of its length: 1,000 modules take 2.6 seconds, 2,000 take 11.5 and 5,000 take 85 to 123 (it took 0.3 with the cache). The count of what is left to look for (4,096 sets) does not see it, since it counts the names walk, not the modules a `*` import follows: such a chain is a long wait, never a cause. On the five projects the cache saved nothing: their 72 requests give the same bytes with it and without, in 39.9 and 40.1 seconds for Django's 16, 11.1 and 11.1 for pydantic's 14, and within 0.2 seconds for the other three.
        An `__init__` that takes `*` of its own module, which gives nothing, and then reads it by its name (asyncio's idiom) was green in the engine and not in the evaluator: it is its module now in both, a case, and a shape of the random projects.
        **What the enforcement review's random projects show now** (its generators, on the same seeds: 6,700 projects, `fz` 21 and 22, `fp` 31 to 33). 12 calls that Python made of what is asked for are green, where the review found 34; each is green on this task's first build too. The four read are a `*` of a package that is still loading, and a class's binding read from a method (R6). The findings where Python called something else are 420 outside lambdas and comprehensions (which the oracle cannot tell apart), 422 on the first build; by the source of each, 130 are of a name imported and bound otherwise, 203 of a name bound otherwise only, 76 imported only and 21 neither, most of them read while a module is still loading. None is new; what the review's runs called 41 is the same count after its own filter.

  - [x] The trial on a workspace (2026-12-17): the engine over a uv workspace of twenty members, its rules on imports beside the check the
        workspace has, each with what it says of 67 planted lines. It missed nothing that check finds, and its false alarms would have made the first run
        red for nothing anybody could act on. Fixed as one group, for one set of recorded answers holds them.
        **Whose a file in the project's folder is.** Condition 3 of question 1, that nothing of the project's bears the import's first part, was asked of every
        file and every folder under the root. So a package in the `.venv` that uv makes, a file in `node_modules` and a Git branch's name each made an import not known. What lies in a
        venv (`pyvenv.cfg`) or a conda environment (`conda-meta/`, a marker the walk had not), in `node_modules` and in a version control's own folder (`.git`, `.hg`, `.jj`, `.svn`) is none of the project's now, wherever it lies, but for a folder of it that the rule names
        as a root and for a package, which the walk reads. What is hidden, ignored, behind a link, compiled, or in a folder that cannot be read counts as before, for there the first reviews found false greens: each has its
        case beside those of the trial. And a folder bears its name only where something in it could be imported, or is a link: `docs/redis/` with a page in it, and mypy's cache, which holds a folder for each module it
        read, say nothing of `import redis`. A cycle asks the same of the same files.
        **Two test folders with a `conftest.py` each: tried, and taken out.** `from conftest import ONE` is not known where another root's `conftest` has no `ONE`, and nothing here changes that. The order of the roots is real: pytest 9.2.0, run as `pytest a/tests b/tests` in its default mode, gives the test in `a` the `conftest` of `b`,
        for it loads both before it loads a test, and Python raises `ImportError`; run as `pytest` it gives each its own. An order under which Python raises imports nothing, so it was excused where another order finds the import. That took two rounds of review to take out again, for the excuse is as good as the claim that the file finds the import, and no reading of one file shows it.
        The first version took another order's word: three false greens (a file under no root of its own; a name that the other order may give and does not; two names of one statement, each under another order). The second asked that the file be shown to find it when Python runs it from its own folder, with everything it runs on the way, and each excused import was run by Python: two more.
        _What pytest has loaded before:_ `a/tests/pkg/{__init__,db}.py`, `b/tests/pkg/__init__.py` and `c/tests/pkg/db.py` with no `__init__`, which `c/tests/conftest.py` imports; `from pkg import db` in `a/tests/test_a.py` under `notImport(files("c/tests/**"))`. `pytest a/tests c/tests` gives the test `c`'s `db`, for `pkg` was loaded while only `c/tests` was on the path, and no order of the roots shows it. _A script in a package:_ `a/h.py`, `b/h.py`
        without the name, and `python a/app/run.py`, which takes `a/app/h.py`. An order that raises is a cause again, for `notImport` and `onlyImport`; the cases of both rounds stay in the set `workspace`, each with its verdict as a cause.
        **The better way is task 51's:** the test folders of one member at a time, with that member's own roots, so that there is no second `conftest` to ask of. Tried on the workspace: 99 causes of the rules that cover its tests, for 28 imported names on 11 lines, are none when each member is judged with no other member's test folder among the roots, and the 24 violations stay. The message of such a cause says so now, with what each order finds
        ("it is `a/tests/conftest.py` or `b/tests/conftest.py` (which binds no `ONE`), by which root comes first"): leave the other folders that hold one out of the roots, or set `project(root=…)` to a folder that holds one.
        **Words.** `from lib import X`, where `lib` is found and has no `X` that can be read, says so with the file, and no longer that the environment lacks `lib.X`; where the orders of the roots differ, what each is, and of one that raises the file Python ran last and what that lacks; of a module that is no package no finder is asked, for Python asks none. `notRead` says that a name is used: `os.environ["A"] = "1"` loads `os.environ` as a
        read does (the bytecode is `LOAD_ATTR`), so it is found, and the words are true of it. A violation of a target of more than three names says the one that the import is ("modules named 'openai', one of 16").
        **Time.** Its 13 rules, each judged by itself, took 1.8 s on a quiet machine and take 1.1 s (2.2 and 1.3 at a load of 17); without the folders of installed packages they take 1.0 s, before and after. Those folders were read up to three times for each rule: for the names an import
        is settled by, for the files that were not kept, and for the count that `leftOut` gives. Now the names come from what the walk read, and the count is made without the paths. What is left is the walk and the parse of the project itself, once for each rule, which task 42 shares.
        **Proven.** The set `workspace` (88 rules, each with a verdict by hand), 67 of them wrong on the code before (12 a false cause, the others by their words), as were the 2 rules added to `remedies`; two tests of the crate, for what git stores none of (`.git`, `node_modules`, a compiled file, a folder that cannot be read); 35 sabotage rows written and 7 that this changed, run with the others of the same code (65 rows), each red (735 now); two survived at first, a conda environment on the interpreter's path and [bug 0761](../bugs/fixed/0761-eess-py-says-why-a-name-is-not-known-by-another-of-its-names-than-the-evaluator.md)'s own, and each has a case now that holds it. The random projects hold a venv, a folder of packages, a version
        control's folder, a folder of notes, and test folders with a `conftest.py` each, not all of them roots. @RANDOM@ The 297 projects of the two reviews, and 4,000 of the earlier ones, were judged before and after: none goes from a cause or a finding to green but for what lies in an environment, a folder of packages or a folder with no Python in it. Beside them, [bug 0760](../bugs/0760-eess-py-tries-no-more-orders-of-the-roots-where-seventeen-test-folders-share-two-modules.md): from seventeen test folders that share two module names the orders are not tried, and it says so.
        [Bug 0761](../bugs/fixed/0761-eess-py-says-why-a-name-is-not-known-by-another-of-its-names-than-the-evaluator.md), an older one, is fixed with these: of two reasons why a name is not known, the engine and the evaluator say the first by its words. [Bug 0762](../bugs/0762-the-random-projects-of-names-make-one-python-cannot-run.md), older too and recorded: one random project of names in 1,600 is one that Python cannot run, and the comparison stops on it.
        **Recorded answers that changed.** One rule loses a finding, a false cause. `imports`: an `import thing` that only a venv in the project holds. The words alone: 8 of `calls` ("uses"), 24 of `identity`, one of `cycles`, one more of `imports` and 2 of `remedies`. A law of `tests/rule_laws.rs` was said too strongly, for it had met no such shape: two targets may forbid for certain what each alone leaves to the order of the roots (one forbids one package's `conftest`, the other the other's). It says so now, and what it does not check; it holds with no order excused too.
        **A cycle that was passed over is found:** `a.py` says `import b.sub`, and `b.py`, which is no package, says `import a`. Python runs `b.py` before it says that `b` holds no `sub`.
        **On real code.** The workspace: 27 lines not judged are 11 in the environment it checks in (8 of a library that environment lacks, and one import by a computed name in three rules), and 3 as before in that of all its packages; with its tests 118 stay 118, the 99 above and 19 of computed names (126 in the first environment, where they were 142); the 24 violations are the same, and 58 of the 60 planted ones are found, as before. The five projects on 3.12 and 3.15, and the 285 installed packages taken as projects on 3.12: every count of findings and causes is as it was, so none of them has a
        shape of the trial's; 19 of `psutil`'s causes that blamed a package's `__path__` say now that the module found has no such name.
        **Limits**, for `docs/python.md` (task 71): the rows of tasks 42, 43, 50, 51, 71, 92 and 96 hold what the trial asks for beside this. A folder that a build fills with Python, and that holds none yet, says nothing of an import of its name: a rule on `files()` is a cause there as before, and one on a name outside the project passes, which is right, for what is generated is the project's.
  - [x] Task 44: waivers (`src/waivers.rs`; the kernel's `parse_lexed_comments`).
        **In one sentence.** `# eess-exclude <id>: <why>` waives the finding of the rule with that id on the next line, and `# eess-exclude-start <id>: <why>` to `# eess-exclude-end` the lines between, as `//` does in the other dialects.
        **Decided** ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)'s amendment of 2026-12-19, proposed, for the owner's acceptance at the merge into `main`): for a language the kernel cannot lex, the dialect lends it the comments its own lexer found, each with its line, and the kernel's one parser reads the same three directives after the language's introducer; no mask of the kernel's runs, and the HTML forms are not read. A masker could not do it: it is composed with the default the path chooses, which blanks a `.py` file whole, and the code-like default takes an apostrophe in a comment for a string and reads a docstring's later lines as code. A `.py` file read by its path alone still yields nothing (property 2, [bug 0419](../bugs/fixed/0419-a-waiver-in-a-gherkin-doc-string-suppresses-a-real-finding.md)).
        **Built.** eess-py's `WaiverSource` answers from the comments its held read already has (the facts keep every comment that names `eess-exclude`, from Ruff's tokens), as eess-ts's `ProjectWaivers` answers from its read: no second read, and `DiskWaivers` stays denied to the crate. What is said of such a directive is written with `#` (a waiver with no reason is told to write `# eess-exclude <id>: <why>`). The rest is the kernel's filters, unchanged: the reason-free promotion, the stale notice, the notice to a rule with no id. `notBeSilent`'s fix ends "or waive it and say why", and the words of a cause say that a `# eess-exclude` comment does not suppress it either.
        **Proven.** `packages/py/tests/test_waivers.py`, through `rule.check()` and `eess check` (15 tests, 8 red on the build before, the cause's words red on the build before them): a waiver above a finding, beside code, the three forms; inside a string, a docstring, an f-string, `bytes` and a region opened in raw bytes, none; another rule's id; no reason; unused; no id; a cause; the silent handler's remedy followed as written. `judge.rs` holds the same through the terminals; the kernel's own tests the class. The sets `handlers` and `remedies`, recorded again: the fix's words alone. 12 sabotage rows, each red once (24.7 min with the baseline, on a loaded machine).
        **On the trial project** (preview build `g1d1e8ea1`): its 3 failing rules are 3 causes on one line, an import by a computed name, and a waiver does not answer a cause ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md); the kernel's own words say a comment does not suppress one), so the waived copy stays at 3, with a notice that calls each waiver stale ([bug 0817](../bugs/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md)). Whether a reasoned waiver may answer such a cause is a decision for [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md), not taken here.
        **Left, each with its home:** what comments waived counted in the run's notice (task 99, as this task's row says: eess-py's terminals keep no run, so a waiver is silent where it works, as eess-ts's lone `.check()` is); the waiver's reason is said nowhere, in any dialect; the kernel's notice says "// eess-exclude" (task 43's words); `.excluding()`, `.expectAllExcluded()` and waivers in the reference evaluator's rule cases, whose remedies runner judges receipts before the filters (task 99, which hands the receipt to the kernel's `terminal` op); a reasonless waiver of one rule fails every rule with a finding in its file ([bug 0815](../bugs/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)); the rows of the sabotage matrix that no longer apply are fixed apart, with a check in CI that each row finds its text (this task's 12 each find theirs once); the limits for `docs/python.md` (71): a waiver beside code waives the next line, as `//` does; a comment in an f-string's field (3.12) is a comment.

- [ ] E. The Python packages (tasks 46 to 62).
  - [x] Task 46: `eess-binding` as a Python distribution. `native/crates/eess-seam-python` is a maturin mixed project: the loader, moved from `load.py`, is
        `python/eess_binding/__init__.py`, typed (`py.typed`, the extension's stub `_native.pyi`), and wraps the extension `eess_binding._native` (`#[pyo3(name = "_native")]`) instead of subclassing it.
        **The version** is `packages/binding/package.json`'s: maturin reads a version only from `pyproject.toml` or `Cargo.toml`, so the manifest says it, `npm run version-packages` writes it
        (`scripts/write-python-versions.mjs`, after `write-readme-status.mjs`) and `check:release` holds it equal (`scripts/lib/python-versions.test.mjs`, red on a planted wrong pin); `wheels.py` builds with
        `EESS_BINDING_VERSION` set to it, so the library's `version()` says it too, and refuses a wheel of this platform whose library reports another version, does not unwind or does not load, as `build:native` does.
        The licence and `THIRD-PARTY-NOTICES.md` ship in the wheel's `licenses/` (links to the binding package's; the wheel had none before), and maturin adds its CycloneDX SBOM.
        **Proven**, the wheel built as published (`--profile binding`) and installed from its file into a fresh venv on 3.12.15 and 3.15.0: `native/ci/smoke.py` (every case the same), `test_predicates.py`
        (6 tests, the differential among them), `test_py.py`, and `tests/test_wheel.py`: the installed package, not the source, with its library; the wheel, the library and the package one version (red with
        the package moved to 1.0.4); `PLATFORMS` the napi targets; the extension has what its stub says. **Measured** on linux-x64 at a load of 14 to 24 on 12 cores: the cold build 8 min 26 s, 1.7 GB at most; the wheel
        9,472,309 bytes, its library 21,438,144 unpacked; warm, 2.2 s. Tagged `manylinux_2_39` here, as this machine's glibc; CI builds it in the `manylinux_2_28` image. linux-arm64 and darwin-arm64 are CI's (task 66).
  - [x] Task 47: the `py3-none-any` wheel, `fallback/pyproject.toml` (hatchling): the same `__init__.py` and `py.typed`, no library, 5,728 bytes. The loader looks for the extension before it imports it, for
        the import's own error names the half-run package, not the missing library (the first try said so; `test_fallback.py` caught it). **Proven** installed alone on 3.12 and 3.15 (`tests/test_fallback.py`):
        `judge`, `judge_async` and an `Engine`'s are each `{"declined": "no-binary-for-this-platform", "detail": …}`, `Predicates` raises `Declined` by the same name, `version()` reads nothing; the detail names the
        platform found and the three shipped, in both words (a platform shipped whose wheel was not installed, and one not shipped). On Alpine (`python:3.12-alpine`, musl), pip given both wheels chose
        this one, and a request was refused as `linux-x64-musl: the release ships no library for this platform, only for linux-x64-gnu, linux-arm64-gnu, darwin-arm64`.
  - [x] Task 48: `packages/py/`: `package.json` (`eess-py`, 1.0.0, private), `pyproject.toml` (hatchling, Python 3.12 and up, `eess-binding==` the binding's version, written and checked as task 46's;
        a `test` extra of pytest and mypy), `src/eess_py/` with `py.typed`, README, LICENSE, `package-lock.json`'s link, and the README Packages row. Its tests are pytest's (`packages/py/tests`, the way the plan's
        py-tests job runs them); the binding's stay scripts any Python runs, as they were. Two gates had to learn of a package with no JavaScript: `check:integrity` skips `__pycache__` (the tests write it into
        `src/`; ignored by git now), and `lint` passes `--no-error-on-unmatched-pattern`, for ESLint stops on a folder all of whose files it ignores; a TypeScript package whose `src` is gone is still
        `check:integrity`'s red. **Proven:** `tests/test_package.py`, the installed version and pin, and the gates of this group's commit.
  - [x] Task 49: `eess_py/_environment.py`: `read(names)` and `for_rule(plan)`, one child interpreter, `sys.executable -I -B`, for no reading from inside a process gives `-I`'s path; the names a rule asks for
        are imported first, with only the modules `rules.py`'s reading imports, for what a package holds depends on what was imported before (`importlib.machinery`). `DEFINITION_STEPS` is `steps.json`'s
        steps marked `names: "definition"`, held equal by a test until task 81's description replaces it. **Proven** on 3.12.15 and 3.15.0 (`tests/test_environment.py`, 8 of the package's 14 tests): every
        value equals `rules.py`'s `environment_for` and, for the path, the finders and the `.pth` lines, which `rules.py` sets per case, `wide_resolve.py`'s reading; the names asked equal `rules.py`'s
        `defined_names` on every recorded plan; four planted faults (no `-I`, one more module imported first, importlib's own finders kept, a builtin dropped) each red. `tests/test_judged.py` sends a
        rule with what it read through the installed wheel: `notCall("os.getenv")` finds the call, a misspelt `os.getenvv` is the finding "names nothing", and the engine turns away an environment without
        `named_stdlib_modules`. The reading takes 25 to 37 ms.
        **What a person can do now:** install the two wheels from files (pip, `--no-index --find-links`, 0.67 s on 3.12 and 3.15; or `uv add` of their paths) and judge a rule written by hand as its
        plan, with the environment `eess_py._environment` reads: tried in fresh venvs outside the repository, the first import 0.08 to 0.11 s.
        **Left, each with its task:** CI builds the wheel with maturin alone, so its library's `version()` is not stamped there, and builds no fallback (66); the Python jobs (63, 64); `privatePackages` written out and
        RELEASING.md's Python section (69; `check:release` passes without them); the PyPI READMEs, whose links are the repository's (72); eess-py's version at its first release (69).
  - [x] Tasks 46 to 49 after their review (devops; 2026-12-18), its five findings fixed, each red first where it could be.
        **The pin is a dependency changesets knows:** `packages/py/package.json` depends on `@nielspeter/eess-binding` at its version, for without the edge a binding release moved the pin and left eess-py's
        version, a wheel of one version pinning two bindings. `version-packages` in a copy, with a binding patch: eess-py 1.0.0 to 1.0.1, its CHANGELOG "Updated dependencies", its version and pin written;
        `python-versions.test.mjs` holds the dependency equal to the pin (red before). **Lint** is `eslint 'packages/*/src/**' 'packages/*/tests/**'`, ESLint's own globs and no flag: the same 788 files as before,
        and a mistyped pattern exits 2 again. **`wheels.py` loads the wheel wherever it was built for this machine**, `--target` given or not (CI always gives one), by `rustc -vV`'s host, and refuses a wheel
        that holds anything but its files: built cold from a tree an import had written a bytecode cache into, the wheel held `__pycache__/__init__.cpython-314.pyc` and was refused (10 min 6 s at a load of 25);
        with `exclude` in `[tool.maturin]`, built again under `--target`, it was loaded and holds none (`tests/test_wheels_script.py`). **The refusal names an interpreter no library is shipped for**: abi3
        wheels install only on CPython with the GIL, so on a free-threaded CPython or PyPy pip and uv choose the fallback on every platform. On free-threaded 3.14.8 the platform wheel is "not a supported wheel",
        and reinstalling, by pip or uv, gives the fallback again: so the words say the interpreter is not supported, and name the one that is. Where the fallback was installed first on a platform the release
        ships, a plain install of the platform's is "already satisfied"; the words now give the command that works, tried with pip (`--force-reinstall`) and uv (`--reinstall`).
        **Limits**, for `docs/python.md` (71): a free-threaded CPython and PyPy are refused by name (the plan's Out of scope); the fallback, once installed, stays until it is reinstalled.
        **Left, each with its task:** upload the platform wheels before the fallback (68); py-tests installs eess-py with `--no-deps`, its binding from files, and builds through `wheels.py`, the plan's YAML
        above being stale (64); `wheels.py` run by the image's `/opt/python/cp312-cp312/bin/python` in the manylinux container, with `test_wheel.py` in the smoke (66, 67); RELEASING.md says that
        `version-packages` writes the manifests (69); the licence expression of a wheel that bundles others' code (69 or 72); the library's build paths, `~/.cargo/registry` in its panic locations, a bug to record.
  - [x] Tasks 46 to 49 after CI on their pull request (2026-12-18): `check:mermaid-parses`, which reads every Markdown file git holds, stopped on the notices that task 46 linked beside the
        mixed project (`corpus root … matches no file`: a link is no file to it), and the nonvacuity shard with it; the builder had run `check:corpus`, not it. No link is left: `wheels.py` copies
        `packages/binding`'s licence and notices beside each `pyproject.toml` for the build and takes them out after (git ignores the copies), and refuses a wheel whose `.dist-info/licenses/` lacks them or holds
        others (`tests/test_wheels_script.py`); `test_wheel.py` and `test_fallback.py` read them in the installed wheel, byte for byte the binding package's. maturin alone builds a wheel with none, which
        `wheels.py` refuses; CI's build by maturin alone (until 66) ships the wheel without them, as before task 46.
  - [x] Tasks 50 and 51: the roots, `eess_py/_roots.py`, standard library only: `roots(project, script_dirs=(), runs="members")` gives each root with its reason, as what every run shares and what each run of pytest adds.
        **What installing puts on the path** (50): the project and each member of a uv workspace (`[tool.uv.workspace]`'s `members`, globs, less `exclude`; a folder they match with no `pyproject.toml` refused by name, as uv refuses it), by its build backend's layout:
        `uv_build`'s `module-root` (`src` by default), hatchling's `dev-mode-dirs`, `packages` or `src/<name>`, setuptools' `package-dir`, `packages.find.where` or a `src` folder, flit's, pdm's `package-dir`, poetry's `packages`' `from`, maturin's `python-source`. A backend whose layout is not read is refused by name, with
        its remedy (name the folder in `script_dirs`); where nothing installs the project and no workspace holds it, its folder is the root, as `python -m` has it. **What pytest puts there** (51), run by run: its configuration found as pytest 9 finds it (`pytest.toml`, `pytest.ini`,
        `pyproject.toml`'s `[tool.pytest]` or `ini_options`, `tox.ini`, `setup.cfg`, upward from the run's folder to the project's), its `pythonpath`, and in its prepend (or append) mode the first folder up without `__init__.py` from each test file and `conftest.py` it collects
        (`testpaths`, `python_files`, `norecursedirs`, the `--ignore` and `--ignore-glob` of `addopts`, a venv and `__pycache__` not entered, the `conftest.py` from the rootdir down); none in importlib mode. And the caller's script folders, given.
        **How a workspace is tested is decided here** ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md), [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 2): a project that knows its members, not one project per member. A rule author writes `project(".")` on the workspace, and a rule over `apps/**` and `packages/**` reads as the
        workspace is laid out; one project per member would make every rule across members a rule per member, and a glob of another member a path out of the project. The roots say how the tests run, and **the caller says it** for a workspace of more than one member (`runs="members"` or `runs="together"`), as it names a script folder: [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 2's "folders the caller names … which no file can show", read for the
        runs, for no file shows how CI runs pytest (decided 2026-12-18, after two reviews found inference passing a forbidden import twice). Left out, it is refused by name, and the refusal says what the files suggest, as advice never acted on: two members' test files that would import as one module
        (one run cannot collect them: `runs="members"`), the root's `testpaths` reaching into members (`runs="together"`). Given, it is refused only where the files prove pytest cannot run so (`together` over two files that import as one module); `members` beside a root configuration that
        collects members together is the caller's statement, and every run's reason says so beside it. A project with one member, or no workspace, needs nothing. Each run's reason says why it is one. A file is to be judged with the roots of
        the run that holds it, so that one member's `conftest.py` is never another's: the request carries one list of roots today, so that is task 97 (the engine takes the runs; the merge of receipts is the engine's, never the host's, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 10), built before the terminals.
        **Proven** (`tests/test_roots.py`, 13 tests): on a workspace of 13 members, one per layout and backend (uv_build three ways, hatchling three, setuptools two, flit, pdm, poetry, and two apps with tests), a real `uv sync --all-packages` puts on the synced interpreter's path
        exactly the derived folders, and no finder; pytest itself, recorded at collection by a plugin (`tests/roots_recorder.py`), puts exactly the derived folders on the path for each configuration file (prepend; tox's in importlib mode) and for each member's own run. On three
        of the spike's projects, with their own venvs and pytest: attrs (importlib mode, none), FastAPI (ten folders, after its `--ignore=docs_src`, which a first version missed) and pydantic's run from its folder equal pytest's; their installed roots equal the venvs' paths
        (`src`; `.`; `.` and `pydantic-core/python`, a maturin member). Django's venv installs Django with setuptools' editable finder, not a path: the derived `.` is right, and the environment names the finder (clause 3). Django's tests run by `runtests.py`, whose `tests` is the
        caller's (`script_dirs`); LangChain's venvs hold no pytest, not compared.
        **On the trial's workspace**, a fresh pull of its clone, with the roots `eess_py` derives (`trial.py --roots-from eess-py`, which judges each rule once per run and keeps each run's findings on its own folder's files, by hand, as task 97 will in the engine): the tests rules'
        99 lines not judged for a `conftest.py`, on 11 lines, are none, and the 19 of computed names stay; the 24 violations are the same 24; of the 60 planted lines, 58 are reported, as with the roots by hand (51 and 52 pass both, as before). The derived roots are the 20 members' `src`
        (their `uv_build` default), what the full environment's interpreter has on its path, and 20 runs, one per member, each with its `tests`. A first version left the project folder's run out where it held no tests, and so judged a module of a folder no member holds nowhere
        (planted line 65): it is kept now. Three causes of the trial's rows 31 to 33 and 36 are gone with the hand roots too: the engine's fixes of the trial.
        **What a person writes:** nothing for the roots; for a workspace of several members, `runs=` once. Today `eess_py._roots.roots(".")`, and `Roots.of(run)` for a run's request; with the builder, `project(".")`, and `project(".", script_dirs=["scripts"])` or `runs="together"` where the project says so.
        **Limits**, for `docs/python.md` (71): a setuptools flat layout installs a finder, not a path, so its imports that resolve to nothing are declined by name; a conftest's `collect_ignore`, a plugin's collection, `-p` and command-line arguments are not read (only `addopts`); `python -m pytest` also puts the
        folder it is run from first, which is not derived; a workspace member's tests that a run of the root collects too are judged in the member's run.
        **Left:** task 97; the builder's `project()` to call this (81); the uv workspace's own `[tool.uv] package` root as a package beside members is read but not proven by a sync.
  - [x] Tasks 50 and 51 after their review (enforcement; 2026-12-18): two blocks, each a false green, and five findings, fixed, each red first on a fixture judged by `uv sync`, pytest or the engine.
        **B1, the runs.** The first version split a workspace's tests by member by default, which nothing read: where the team runs one pytest, a test helper `apps/b` imports from `apps/a`'s tests (pytest gives it `apps/a`'s, already loaded) read as `apps/b`'s own,
        green. The first fix inferred the mode from the files, and the re-check found a second false green (`configured`: the root's `testpaths` collect `apps/a` and `apps/b` together, and a test file of `apps/c` with `apps/a`'s name made them members); so nothing is inferred now, as above.
        The fixtures of both cases (`undecided`, `configured`) are refused without `runs=`, their refusals saying what the files suggest; with `runs="together"` the engine is red on each, as it should be. On the trial's workspace the files suggest members: its members' `test_server.py` cannot be collected in one run
        (one run of pytest over `apps` and `packages` stops with 10 "import file mismatch" errors, 435 tests collected); with `runs="members"`, written once, the 99 `conftest` lines are 0. With `runs="together"` (refused now, for the same reason) they were 99 again, on the same 11 lines: the engine judges
        the orders of the roots, and does not model that pytest drops one rootless `conftest` from `sys.modules` before it loads the next. **B2, setuptools' finder.** A `package-dir` that maps a package to a folder of another name is installed by an editable finder, with no folder on the path;
        the first version gave the project folder as the root, which made a folder `bar` beside `lib` a namespace package and an `import bar` that reads `lib` green (`examined 1`, no finding, measured). No root is derived for it now, and the engine's decline names the finder
        (`__editable___bar_0_1_0_finder._EditableFinder`); a flat layout's root says that the project folder stands in for the finder. **F1:** `testpaths` as `_decide_args` takes them: only where the run's folder is the rootdir, each globbed, and the run's folder where they match nothing.
        **F2:** a configuration of pytest above the project folder is refused by name. **F3:** `setup.cfg`'s `[options]` (`package_dir`, `packages.find`), hatchling's `sources` (and `only-include` without them refused), `[tool.uv.sources]` paths installed `editable`, read; a `setup.py` with no
        layout stated where eess-py reads refused, for it is code. **F4:** every file that does not read, does not decode or does not parse, and a `[tool.uv.workspace]` of a shape uv refuses, is `RootsNotRead` naming it. **F5:** a fixture for each branch no test pinned.
        **Proven:** `tests/test_roots.py`, 21 tests, 11 of them red on the reviewed code; ten sabotages (`--ignore`, `testpaths`, a configuration without pytest's table, `dev-mode-dirs`, members by default, members or together inferred, together never refused, a mapped `package-dir` as the flat folder, a configuration above ignored) each red.
        The synced workspace now has 20 members (`dev-mode-dirs`, `sources`, a mapped `package-dir`, `setup.cfg`, an editable path source among them), whose interpreter's path is exactly the derived folders and whose one finder is setuptools' for the mapped one.
        **On the trial's workspace again**, with `runs="members"`: 58 of the 60 planted lines (51 and 52 passing both, as before), the 24 violations, and 0 of the 99 `conftest` lines, in 409 s; the clone clean after.
        **Left, from the review, each with its task:** `pytest_plugins = ["a.fixtures"]` is an import the engine does not read (a bug to record, beside task 39's literal `import_module`); task 97's design, written into its row; what no file shows (`PYTEST_ADDOPTS`, a command line's arguments,
        `PYTHONPATH`, a conftest's `sys.path` edits and `collect_ignore`, `consider_namespace_packages`, `--ignore` resolved against the folder pytest is run from, `pytest <member>` from the root) for `docs/python.md` (71); a member with `tool.uv.package = false` gets no root, and the cause of
        its imports could point at `script_dirs` (an engine message); [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s row for clause 2 names these oracles when CI runs them (64), and py-tests installs uv (64).
  - [x] Tasks 50 and 51, the runs after the second re-check (2026-12-18): B1 closed (`runs=` the caller's; a file only stops a statement, never stands in for it). Recorded from it, neither blocking: a `runs="members"` that the root's configuration contradicts is said only in the roots' reasons, which a green run
        does not print, so the receipt of task 97 carries the statement and the builder (81) shows the contradiction beside a green; and the refusal's advice for `runs="members"` rests on two members that cannot share a run, which says nothing of the others, so its words are to say only that (task 81, which writes the builder's refusals).
  - [x] Task 97: a project's runs of pytest in one request (`native/crates/eess-py-native/src/judge.rs`, `src/request.rs`). A rule's request carries the roots every run shares (`roots`) and, beside them, each run with its
        folder and the roots it adds (`runs`, `eess-py-run` in `eess-plan-1.schema.json`, additive), and the caller's statement of how its tests run (`declared`: `runs`, and `contradicts` where the project's configuration says
        otherwise). The engine reads the project once with every run's roots (a folder only one run's root lies in is walked), builds a resolver for each run (the shared roots and its own), and judges each file with the
        roots of the run whose folder is the longest that holds it: a file no run holds is refused by name, as is a run of no folder, a run spelled through a link or another path, two runs of one folder, and an empty
        `runs`. One receipt per rule: each subject examined once, in its own run; what a run says of the rule itself said once (the causes once already, by the kernel's `told`); a refusal in one run is the rule's. An
        import no root of its run holds that another run's does is said to be that run's ("only another run of pytest finds `x` (the run from `apps/b`)"), and asks for no root. A request with no `runs` is one run of
        every file, byte for byte the answer it was. The receipt carries `declared` beside `leftOut`, and with a terminal (task 56) `notes`: the contradiction, in the kernel's words, said beside a green (the second
        re-check of tasks 50 and 51); `eess check` says it beside its summary line. The Python side sends `Roots.shared` and each run's own roots (`eess_py._runtime`), the stand-in `Roots.together()` gone from requests.
        **Proven** (red first: each test below fails on the engine before it): `tests/rule_runs.rs`, the law "one request equals the runs asked one by one", on every recorded rule case: one run of every file
        named answers byte for byte as none (1,202 cases), and 1,146 asked as several runs (a run for each root's folder and each folder of the project) answer as each run asked alone, with its roots, restricted by path
        to its own files, combined by hand (findings on files, what is said of the rule once, `examined` and `undecided` summed, `deadGlob`); the random comparison (`record/py/random_rules.py`) asks the same law of 330
        rules over 80 projects with test folders as runs, 71 findings of a module only another run holds among them, 0 differ; six unit tests (`judge.rs`: two members whose `conftest.py` are each their own, a deeper run,
        a run's root in a hidden folder, the refusals, a run from outside the root); and the roots each run of a request carries equal what `uv sync` and pytest put on the path for that run (`tests/test_roots.py`). Sabotage rows (`tests/sabotage.py`,
        `runs:`): 14, each red; three more were equivalent (a cause or an unreadable folder said by every run, which the kernel's `told` says once; a dead glob where something was examined, which no rule's filters let
        happen), so their guards were taken out rather than kept unpinned.
        **On the trial's workspace**, a fresh pull, through `eess check` and pytest (below): the tests rules' 24 violations, 0 of the 99 `conftest` lines, the 19 lines not judged; the 13 shipped rules' 3; 58 of the 60
        planted lines (51 and 52 pass, as before), no line answered otherwise than by the per-run stand-in, which is gone from the trial's script.
  - [x] Task 56: the terminals (`eess_py/_runtime.py`, `eess_py/_refusals.py`; the engine's `terminal_answer`, `judge.rs`). `.check()`, `.warn()`, `.violations()`, `.plan()`, `.request()` and `.id` are on `Terminals`, the
        runtime's base of the generated `Rule` (the description's `runtime`), so every `*Rule` class has them and no chain without a condition does (a type error, measured with mypy). The request names its `terminal`
        (`check`, `warn` or `violations`) and `format`; the engine judges the rule and hands its receipt, with the rule's facts and its `.excluding()`, to the kernel's own terminal (`execute_check`,
        `execute_warn_receipt`, `apply_filters`), and answers its writes and what it returned or threw (`eess-py-terminal-said`). `.check()` raises `ArchRuleError`, an `AssertionError` whose message is the kernel's report
        (its writes, which it then does not write), so a failing rule reads as a failed pytest test; a pass writes what the kernel wrote. `.warn()` writes the report and raises only what the kernel escalates: an
        undecided subject is no warning, as eess-ts's. `.violations()` returns a `Receipt` (the findings, `.examined`, `.evidence`, `.left_out`, `.declared`). A refusal is typed: `ArchConfigError` and its `reason`, the name:
        `Refused` (the engine's `judged: false`, as eess-ts's `rule-kind-not-ported`, or a decline by its name, `no-working-directory`, `no-binary-for-this-platform`), `RootsNotRead` (`roots-not-read`, a `ValueError` still),
        `EnvironmentNotRead`; an engine's fault is `EngineFault`, neither. Nothing in Python formats a report. **One engine handle per project:** `Project` keeps an `eess_binding.Engine`, its roots and each environment it read;
        the seam's handle keeps the projects its eess-py rules read (`py::State`, `judge::Held`, four, by working directory, `project()` call, roots and Python), so a project's rules read it once: counted by the engine
        (`project::loads`, `eess-seam/tests/py_held.rs`: two rules on one handle read it once, other roots or another handle again, `clear()` forgets it, a fresh engine keeps nothing; the cache's guard sabotaged, red).
        On the trial's workspace one handle takes 1.11 s for the 13 rules where a fresh handle per rule took 1.59 s. **Meanings, as eess-ts's** (`tests/test_terminals.py`, 12 tests; the engine's `.excluding()` through the kernel's terminal, every finding waived a finding unless declared, `judge.rs`): a rule that examines nothing is the
        kernel's finding from all three terminals; an undecided subject fails `check()` and `warn()` and is handed back by `violations()`; `expect_empty()` passes an empty selection and fails a selected one; a refusal raises
        from each terminal. **Left, each to its task:** a selection's door (`.select()`) for the 17 recorded selections the builder now gives no terminal (beside the 36 that assert nothing), 58; the kernel's words in a
        Python report, 43.
  - [x] Task 57: `eess check <rules.py>…` (`eess_py/_cli.py`; `python -m eess_py`), shipped with eess-py as the console script `eess` until task 89 builds the `eess` distribution. **A rule file holds its rules in
        `RULES`**, a list or a function that returns one, as an eess-ts rule file's default export holds its builders (decided with pytest's `.check()`, the product review of task 81's R4): only `RULES` is read, so a
        helper's chain is never judged by being named, and pytest takes the same list (`@pytest.mark.parametrize("rule", RULES)` and `rule.check()`, the README). Each file is loaded with `importlib`, its folder first on
        the path while it loads (as `python <file>`); each rule judged on its project's handle (`violations`), and the end of the run handed to the kernel's run (`{"op": "run", "run": "eess"}`, eess-ts's `check`, its summary
        said as `eess`), whose exit code is the command's: 1 where an error is left. A file that raises, defines no `RULES`, holds what is no rule, or contributes none is a finding of the file's; a rule refused is a
        finding naming the refusal (`no-working-directory`, …); no stack is written (`tests/test_cli.py`, 15 tests). The README's stand-in (`check.py`) is gone. Bugs [0780](../bugs/fixed/0780-eess-check-words-a-python-rule-files-findings-as-eess-ts.md)
        (the findings about a rule file are worded for eess-ts) and [0781](../bugs/0781-a-run-whose-rule-file-did-not-load-says-1-of-0-rules-failing.md) (the kernel's summary says "1 of 0 rules failing"), drafted.
        **Time on the trial's workspace** (a quiet machine, load 1 to 2, seven runs alternating, median): its Python import check, as its `imports.ts` runs it (import-linter, its `ast` scan, and tsx), 0.38 s wall, 0.50 s
        CPU, 98 MB; `eess check` of the same 13 rules, 1.29 s, 1.28 s CPU, 62 MB. Where the time goes: 0.2 s starting Python, the roots, the environment and the kernel's run; 1.1 s in the 13 rules, of which the 21 runs
        cost 0.7 s (the same rules as one run of every file take 0.44 s): each run builds its resolver and its modules anew, so the installed packages are looked up again in each (about 6 ms a run for the wide rules).
        In the workspace's whole gate (`check-code.ts`, the steps after its tools' own tests, five runs each alternating) the difference is 0.6 s of 133 s: 133.4 s as it is, 134.0 s with its Python
        half replaced by `eess check` (in the copy only), whose step is red on the 3 lines eess-py cannot judge where the workspace's own check passes them. The whole `npm run check:code` does not finish on this
        machine (its tools' tests need gitleaks, which it lacks: 227 s to that red). One handle saves what a project read per rule cost: 1.11 s for the 13 rules, 1.59 s with a fresh handle for each.
        Task 42 holds the project read once per rule (done here once per handle) and the graph and names built once per project; what the runs look up again, shared across them, is in neither: **left for task 42**, a performance
        design to take as a spike first, which would bring the 13 rules near the 0.44 s they take as one run. Taken as
        [spike 0800](../spikes/0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md) (2026-12-18, after [plan 0795](./completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)): each run's resolver and modules kept in the held read,
        keyed by the environment and the whole set of runs, take the 13 rules from 0.72–0.82 s of CPU to 0.38–0.45 s on the trial
        with the same findings; sharing answers between runs is not recommended. Built (2026-12-18, branch `eess-py-runs`):
        `KeptRuns` in `judge.rs`, each run's resolver and its `Memo` (`modules.rs`) kept with the held read, what one rule's names need
        of the standard library the rule's own (`Modules::named_stdlib_modules`), and which runs judge each file decided once (`Owners`).
        **Proven:** `tests/reads_once.rs` (runs made once for three rules, red at 3 with the keep off; other runs over the same roots made
        again, red as a false green with the runs left out of the key); the kept law of `random_rules.py` widened to every request of
        names, elements and imports, shuffled and twice over on one kept handle, red on a kept answer keyed without the rule's names and
        on a key without the shared roots. **After its enforcement review:** the functions that import by name are a rule's own `Asked`
        (their budget of names to look for and whether it ran out), so `Memo::forget_the_rule` lets it go before the runs are kept: a rule
        after one that ran it out had that cause, which a fresh handle does not give (`judge.rs`, red first). A rule asked in another
        environment answers as on a fresh handle (red with the environment out of the key, which no test saw before), and a stopped request
        hands its runs back. The keep's rows are in `tests/sabotage.py` (`keep:`), with `tests/reads_once.rs` in the matrix; the shared
        roots' order is held by the random law alone (eess-py answers alike in either order wherever a crate case tried it). The runs weigh
        with their read through #396's weighing of what grows (`BoundedMap::grew` on each hit): runs that grew, their read unchanged, let
        the earlier read go (`judge.rs`, red with the runs' weight left out). **Left:** the weight is an unmeasured estimate (about 256
        bytes an answer); a read keeps the runs of its last rule only, so rule files of other runs that interleave make them again each time.
  - [x] Tasks 97, 56 and 57 after their reviews (enforcement and customer, 2026-12-18): two blocks of the enforcement review, two of the customer's, and the findings ranked after them, each red first.
        **E-B1, a member nested in another:** pytest run from `apps/a` collects the tests of `apps/a/zplugins/p` too and puts their folder on its path (its own `sys.path`, recorded, is the oracle:
        `tests/test_roots.py`), so the plugin's `from helpers_x import Y` may be the host's helper; judged in its innermost run alone it was green. A file is now judged in the run that owns it and in every run
        one of whose own roots holds it (`Owners`, `judge.rs`), each subject examined once in its own run, a cause two runs give said and counted once, and what two runs say said once. The law makes such
        runs of every recorded case with a root two folders down (74 cases), asks each run's own files and the files it collects apart, compares the findings as a multiset (the review's S16), and a folder that
        shares the start of another's name is held to be no part of it (S2). "A refusal in one run is the rule's" was pinned by nothing because no refusal turns on a run's roots: each is the plan's or the
        project's, so the first run's is the rule's, and the claim says so (S8). **E-B2, an empty `RULES`:** pytest passes a `parametrize` over an empty list; `rules_of(RULES)`, which the README's pattern takes,
        refuses one, as `eess check` does (also a `RULES` function that returns none); the README says that no way of collecting rules passes when it collected none. **C, Macs:** the platform jobs build each
        `eess-binding` wheel through `wheels.py` (stamped, licensed, loaded; glibc 2.28 and macOS 11), with eess-py's own wheel, as the platform's artifact, and eess-py's tests run from the macOS wheel on a
        macOS runner, also for a change to eess-py's package alone ([ADR-020](../../adr/020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md)). Before: build linux-x64 8.0 min, linux-arm64 6.2, darwin-arm64 14.6 (maturin alone); the new job's time is read on the pull request.
        **Left for tasks 66 and 67:** the fallback wheel and `test_wheel.py` in the platform jobs, eess-py's tests on linux-arm64 and on 3.15 there, the binding's Python tests from the artifacts. **C, `uv sync`:**
        the README installs eess-py as a development dependency from a folder of the repository (`[tool.uv] find-links`, `uv add --dev eess-py`); on a fresh copy of the trial's workspace `uv sync`,
        `uv sync --locked`, `uv sync --locked --all-packages` and `uv run pytest` keep it, and newer wheels of one version are taken by `uv sync --reinstall-package`.
        **Fixed in the group:** every answer of eess-py names its steps as the builder does and the unsuppressable footer names what Python has (`words.rs`; a seam test reads 3,546 answers of the recorded
        cases through each terminal and fails on a camelCase step called or a TypeScript-only remedy; part of task 43); `eess check` words what a rule file threw in Python, an engine's fault as eess's
        (bug [0780](../bugs/fixed/0780-eess-check-words-a-python-rule-files-findings-as-eess-ts.md), fixed); a stale `.excluding()` entry is a finding, which no `.warn()` passes; a rule file's own helpers are
        forgotten before the next file loads; the contradicted `runs=` is said in JSON (`notes`) and on GitHub (a warning), and warned at the test's own line; `eess check` and `.violations()` write what
        the terminal wrote; a file that exits or skips, a declined or raising run and an engine fault are each pinned as failing the run; the advice for a line imported by a computed name says how to keep
        the rest of the module judged, in the engine and the reference evaluator alike (task 96's narrow waiver stays). Sabotage: 4 rows more, each red (`runs:`); one more was equivalent and its guard folded
        away; the command's seven branches each red by hand. Drafted: bugs [0782](../bugs/0782-a-module-s-second-line-not-judged-is-listed-only-as-a-count.md), [0783](../bugs/0783-a-line-eess-py-cannot-judge-is-of-kind-configuration-in-json.md)
        and [0784](../bugs/0784-a-rule-written-wrong-is-refused-as-not-ported.md). **The trial again**, on a fresh copy installed by the README's steps: 24 violations, 0 `conftest` causes, 19 lines not
        judged in the tests rules and 3 in the shipped ones, 58 of the 60 planted lines; `eess check` 1.30 s against the import check's 0.38 s, as before. **Left, each to its task:** a dead selector said
        beside a dead target, the folder hint for a filter's glob, the project's root and the interpreter named where every rule fails (bug [0776](../bugs/0776-eess-py-says-a-glob-matches-no-file-without-the-root-it-read-from.md)), and
        what the summary says it examined (43); `exec`'s text not read, said in the README (71).
        **The re-checks** (2026-12-18) closed B1 and B2 and found two more, fixed here. **N1:** reading "one of a run's own roots holds the file" as "the run collects it" made the project's run, whose
        root is the project's folder where its `tests/` is a package, judge every member's files, and a member's `from conftest import *` red; a run now collects another's file only through a root
        that lies in that run's folder, which is how the host says it (pytest's recorded path), and the case is a unit test. **The law did not pin B1** (`collects` sabotaged to `false` left it green:
        its nested cases resolve alike in both runs); it now asks two made workspaces where the collecting run answers otherwise, the nested member and N1's, and each sabotage turns it red.
        **A rebuilt wheel of one version is kept from uv's cache:** `wheels.py --preview` gives both wheels the local version `+<commit time>.g<sha>` (`.dirty<seconds>` for a changed tree), the
        library reports it and eess-py pins it exactly; CI's platform builds are previews; `eess --version` names eess-py's build and the engine's. Tried on a copy of the trial: build A installed,
        build B in its place, `uv sync` keeps A (the lock names it, and `--version` says so), `uv lock --upgrade-package` takes B, and a fresh machine's `uv sync --locked` installs B (with the
        lock still naming A, it fails naming the missing file); the README says so. The README's `[tool.uv]` step names the key alone, its build time is as measured, and it says that pytest
        shares a helper of one name between two rule folders.
        The gates found two more: the random comparison asks through the seam, which now words eess-py's answers, so it words the evaluator's receipts from the builder's description (the
        two wordings compared); and, on a new seed, its runs law combined the runs alone by plain union where the kernel says a cause once by file, line and message (a file two roots hold is
        two modules), red since task 97 was first built (779fde86) and now combined as the kernel does. A memory bound of eess-ts's that fails under coverage instrumentation alone is bug
        [0785](../bugs/0785-a-selections-memory-bound-fails-under-coverage-instrumentation.md).
- [ ] F. CI, publishing, documents and the done run (tasks 63 to 74).
- [ ] G. The builders generated, once for every host (tasks 75 to 80).
  - [ ] Task 75, built once and **not done** (the architecture review of tasks 75 and 81, 2026-12-18); kept on the branch `eess-py-api-extract`, not merged, and **redone as a group of its own, with the format defined in a schema file under `native/api/` first**. eess-py's preview does not depend on it.
        **What was built:** `scripts/api/extract.mjs`, which reads each package's TypeScript builders through TypeScript's checker, and `native/api/<dialect>.json` (`eess-api/1`) for the kernel and the five dialects: 38 step classes (those declared with `nativeSteps`), 341 public methods (overloads
        folded, where finding 6220 counted 351 declarations), 27 entries (exported functions returning a step class's instance), 129 recorded functions, 40 option shapes; a test that extracts again. **What the review found.** _At least 193 recorded functions are missing_, by three causes:
        an overloaded exported function is skipped (its first declaration has no body: the kernel's `not`, `and`, `or`, eess-ts's presets and `dependOn`-like conditions); the `recorded*` helpers (`recordedPredicate`, `recordedCondition`, `recordedTypeMatcher`, `recordedPairCondition`) and `nativeEnginePreset`
        are not among the markers; and a function that records one call down is not seen (eess-gherkin's `features()`, eess-mermaid's `diagram()`, eess-md's `honestyAtClose` and `adrEnforcement`). The test compared the extractor with itself, so it could not see the gap.
        _The format's gaps_: (a) two parameter models and two return models under one tag (TypeScript's text, and eess-py's vocabulary); (b) no kind (filter, condition, declaration) for a TypeScript dialect's methods, 270 of which return `this`; (c) no role (step, terminal, query, value,
        judged at the call, preset): 60 queries and 8 terminals among the methods, report functions among the recorded; (d) `extends` an unresolved bare name with its type arguments dropped; (e) no type parameters; (f) option shapes only from exported functions, 10 that methods take missing;
        (g) `from` the export key, not the literal the recorder writes into the plan. **What the redone task holds:** the schema first, one callable model (`params` with a type object, `returns`, `role`, `kind`, `typeParams`, resolved `extends`, the plan's `from`), the three causes fixed, and a check
        that every step and value name in a recorded plan is a described item, with a pinned list of case labels: the instrument that fails when the extractor is blind. eess-py's description is converted to that format then.
- [ ] H. Python writes every dialect (tasks 81 to 91).
  - [x] Task 81: eess-py's description, `native/api/eess-py.json`, the source of eess-py's Python API, its layout, names and docs ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3); the steps themselves are authored in `plan.rs`'s `STEPS` (written out as `steps.json`), which the description is held to (the architecture review). Seeded once from `steps.json`, with a doc for each step, a class per subject and step kind (`Functions`, `FunctionsFilters`,
        `FunctionsConditions`, `FunctionsRule`, and the shared `Rule` of the kernel's steps), 29 classes, 71 methods, 12 functions; each step's `args` in `steps.json`'s own words, so that `tests/test_builder.py` derives `steps.json`'s `subjects`, `steps` (kind, subjects,
        arguments) and `values` from it and compares them (its `progress` not), and the crate's own test holds `steps.json` equal to `plan.rs`'s `STEPS`. The Python emitter, `scripts/api/emit-python.mjs`, writes `eess_py/_builder.py` from it (90 ms), no method written by
        hand: `snake_case`, `and_`, keyword-only options typed `bool | None` or a `Literal`, an option left out absent, each step returning the class of what may follow (`typing.Self` where it is the same), docstrings from the description; on a runtime written once,
        `eess_py/_runtime.py`, which writes values as the plan writes them and makes a rule's request: its plan, the environment (`_environment`) and the roots derived from `project(root, script_dirs=…, ignore=…, runs=…)` (`_roots`, the hook under the project's name), sent
        as the project folder spells them, with `Roots.together()`, or one run's (task 97 judges several in one receipt). A chain makes a new chain at each step, so a chain written once starts several rules. **Proven:** the builder writes 1,111 of the 1,145 recorded
        eess-py plans again, equal canonically; of the other 34, 18 are plans the engine refuses on purpose (a step of another subject, a filter after `should()`, an option it does not read, a value given as `null`) and 4 rules that assert nothing, which the builder's types
        do not let an author write, and 12 are written another way, each named in the test with why (two conditions with no `andShould()`, a declaration before the filters, a declaration with no condition, a selection with no terminal yet); one more plan, `{}` as its
        options, is written with no argument. Rules 1 to 9 of "Done", written with the builder, validate against `eess-plan-1.schema.json` as requests and are judged by the engine. mypy `--strict` is clean over the package and its tests. `import eess_py` takes 50 to 120 ms
        at a load of 33 (most of it `_roots`' and `_environment`'s standard modules). **On the trial's workspace:** its 31 rules written with the builder in place of its own chain give the same 31 plans, canonically; judged with `runs="members"`, the same 24 violations,
        0 `conftest` lines not judged, and 58 of the 60 planted lines (51 and 52 passing both, as before), in 966 s at a load of 30; the clone clean after. New test dependencies: `jsonschema` and `types-jsonschema` (the schema's validator and its types). **Left:** `.check()`, `.warn()`, `.violations()` (56), `eess check` (57), the receipt of several runs (97), the type-level
        `assert_type` tests (60, 87), and the gate that regenerates (76); its format is eess-py's own (`eess-py-description/0`), converted to task 75's when that is defined. Bug [0775](../bugs/0775-eess-py-reads-no-import-in-a-conftests-pytest-plugins.md), the import a conftest's `pytest_plugins` makes, drafted from the review of tasks 50 and 51, reproduced with this builder.
  - [x] Task 81 after its reviews (architecture and product, 2026-12-18), with task 75 taken out of the group (above). **Every step of the description is checked:** the steps every builder shares (`that`, `and`, `should`, `andShould`, `because`, `rule`, `excluding`, `expectEmpty`, `expectNonEmpty`, `expectAllExcluded`)
        against the kernel's own reading of them (`read_rule_steps` in `eess-kernel-native`'s `recorded_rule.rs`), names and arity, and `rule()`'s keys against `rule_metadata`'s, where `imperative`, the line an agent is told, was missing and is added; `DEFINITION_STEPS` is generated from the description
        (`eess_py._steps`). **`should().expect_empty()` and `should().expect_non_empty()`** are added: the engine's judged "nothing here" with no condition, which five recorded rules hold, so that they are written as recorded (task 94's order: its row). **The plans the builder cannot write are pinned by name**,
        each with the exception it raises and why: 22 the engine refuses, does not judge (`satisfy()` among them, a capability of tasks 84 and 85) or reads as asserting nothing, and 7 it judges that the builder writes another way; anything else raised is a failure, never an excuse. 1,172 recorded plans (1,116 before task 93 added its cases) are written again, equal. The schema check of rules 1 to 9 holds the request's envelope, not the plan (its `eess-py-rule` asks only for a `chain`): the engine's judgement is the plan's proof.
        **CI:** `py-tests (3.12)` in `ci.yml`, the smallest form of task 64 (its row says what that still owes), with the generated builder held to its description (`node --test scripts/api/api.test.mjs`). The emitter writes the Python names in the docstrings it composes (`except_handlers`, not `exceptHandlers`); `RootsNotRead` is exported.
        The README's one-liner, which exited 0 with findings, is replaced by a stand-in of a dozen lines that exits 1 on a finding, a rule that examined nothing or a refusal (until tasks 56 and 57). **The trial again**, its rules written with the builder: the 31 plans equal, the 24 violations, 0 `conftest` lines not judged, 58 of the 60 planted lines (452 s); the rule file an author keeps (in the report, not here) writes 13 of the trial's plans, and the stand-in exits 1 on its 3 lines not judged, as the trial's report has them. **Records, each to its task's row:** the runtime split and the emitter's rewrite for the other dialects (82); the terminals on `*Rule`
        only (56); a rule file's collection (57); the wrong chains and the arity as negative type tests (60, 87). **Recorded here:** [proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md) decided that rules name modules by dotted name; what was built selects by path, as [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 5 lists, and the dotted-name filter is a proposal's input now, with
        the independence and "only these may import X" primitives the trial's rule file shows; `runs=` is a name a stranger cannot read, and is asked of every workspace even where no rule reaches a test folder, a decision before the first release; `Made` would read as `Target`; Python forbids two conditions with no
        `and_should()`, which TypeScript and the engine accept, a decision `docs/python.md` says (71, 91). Bugs [0776](../bugs/0776-eess-py-says-a-glob-matches-no-file-without-the-root-it-read-from.md) and [0777](../bugs/0777-a-rule-that-examines-nothing-suggests-what-its-message-says.md), two messages, drafted from the product review.

- [ ] I. Aligned with the family (tasks 98 to 103), from the audit of eess-py against the family of 2026-12-18.
      Its three items that gave a wrong answer or would, built on the branch `eess-py-align-1`, each by the family's
      convention: [bug 0787](../bugs/fixed/0787-eess-py-applies-a-projects-root-twice.md) (the request's `cwd` is the
      process's, as every host sends it), [bug 0788](../bugs/fixed/0788-eess-py-names-a-findings-file-from-the-working-directory.md)
      (a finding names its file absolute; no recorded case changed, for the recordings name a file from the fixture as
      the report writes it, and the runners write the engine's absolute path so with the kernel's `paths::relative`
      after seeing it absolute) and [bug 0789](../bugs/fixed/0789-eess-py-fails-a-rule-for-an-unused-exclusion.md)
      (eess-py's own unused-exclusion finding deleted). Nothing new was added where the family has a way; the runners'
      translation of a file (`tests/written/mod.rs`, `record/py/wide_resolve.py`) is new, because the recordings must
      hold wherever the fixture lies and the family's own cases do not replay from a checked-in folder.
  - [ ] Tasks 98 to 103.
