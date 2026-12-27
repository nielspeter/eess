# Spike 0695: how an eess-py rule reaches the engine

Run 2026-12-13, before [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section D (tasks 30 to 45), on the owner's "go on with section D".
Task 30 ("the rule in the request") defines eess-py's part of the plan format, which
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3 makes a versioned public interface: a mistake here is a break later. So the
task is split into this spike, which brings back the design, and the build. The decisions are the
building agent's, under the owner's delegation of technical choices; each is overrulable, and the
design is reviewed before it is built.

## The question

[Plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) sketched the request as an eess-py rule with its own fields (`id`, `subject`, `that`,
`should`, `because`, `severity`; the layout table's `project`, `files`, `environment`, `roots`,
`rules`). The family has since settled how a dialect's rule crosses the seam, and
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) binds every host to write the same plan. What does an eess-py rule look like on the seam,
which steps does it read, and what does the engine answer?

## What the family already does

- **eess-gherkin and eess-mermaid** (finding 4590) send `{"op": "rule", "cwd", "plan": {"chain"},
"select"?, "describe"?}`. The chain is what the host's builder recorded: the subject call with its
  source as a made value (`scenarios(features({ cwd, roots }))`), then every step. One seam entry,
  `recorded_rule` (`native/crates/eess-seam/src/lib.rs`), hands it to the dialect's `plan::answer`
  and `plan::describe_answer`. A step, option or value the crate does not read is refused by name
  (`eess-gherkin-native/src/plan.rs`, `read_steps`).
- **The answer** is `eess-dialect-rule-said`: the evidenced receipt before the filters
  (`eess_kernel::recorded_rule::receipt_answer`: findings, `examined`, `sourceEmpty`,
  `declaredEmpty`). The host hands it to the kernel's `terminal`, which filters, waives, applies the
  baseline and reports (`check`, `warn`, `violations`). A rule that is not judged answers
  `{"judged": false, "reason"}` (refused by name) or `{"judged": false, "threw"}`.
- **Step names** are TypeScript's: "the plan keeps the TypeScript step names, so every host writes
  the same plan" ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 2). eess-py has no TypeScript builder; its description is its source
  from its first day (clause 3), so its steps are named in TypeScript's spelling there, and the
  Python emitter writes them `snake_case` (task 81).
- **The kernel's finding** (`Violation`) carries the rule as a sentence, its id, the element, the
  file, the line, the message, `because`, the suggestion and the docs. A Python finding fits it.
- **A hand-written function** is called back on the host ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6). eess-py's view for one is
  [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 52 (a spike), built by tasks 58 and 59.

## Measured

**What a project's walk leaves out.** pytest's `norecursedirs` default (`*.egg`, `.*`, `_darcs`,
`build`, `CVS`, `dist`, `node_modules`, `venv`, `{arch}`) over the five pinned projects of the wide
job:

| project   | files kept | left out | what            |
| --------- | ---------- | -------- | --------------- |
| FastAPI   | 1,233      | 0        |                 |
| pydantic  | 464        | 1        | `.github`       |
| attrs     | 64         | 0        |                 |
| Django    | 2,922      | 1        | `tests/.hidden` |
| LangChain | 2,681      | 7        | `.github`       |

The venvs of the wide job live outside the clones, so a venv inside a project (the common
`.venv`, which `.*` covers, or `env/`, which nothing names) is not measured here; a folder holding
`pyvenv.cfg` is a venv by Python's own marker (`site` reads it), whatever its name.

**What cannot be measured here.** Task 31's proof ("its answers on the spike's prototype rules
equal the spike's") reads finding 4125's prototype, which went with the lab, and the adopter's
`backend/`, which is not on this machine. The reference evaluator is proven instead on committed
rule cases (task 32); the adopter's counts stay task 73's, as the Done section has them.

## The design

Revised after the architecture and enforcement reviews of 2026-12-13, which found the first draft
putting the interpreter's data inside the plan and leaving five green paths open; each point below
says which finding it settles.

1. **The request is the family's, with the interpreter's data beside the plan** (architecture B1).
   `{"dialect": "eess-py", "op": "rule", "cwd", "plan": {"chain"}, "environment", "roots",
"describe"?}`: `environment` is `eess-py-environment` and `roots` a list of `eess-py-root`, as
   the `resolve` request carries them ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1: the request carries the
   environment). The plan holds only the calls as written, so one rule is one plan on every
   interpreter and every host ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4). `recorded_rule` gains the request as
   context, and its feature gate gains `py`; eess-py's `rule` keeps the thread and the stack of
   [spike 0687](../spikes/0687-how-eess-py-survives-deeply-nested-python.md), and task 58's call-backs
   cross as the relay does. The answer is `eess-dialect-rule-said`, finished by the kernel's
   `terminal`; `severity` is the terminal's (`check` or `warn`). `select` is refused by name for
   eess-py until it can refuse a subject left undecided ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 6; both reviews).
2. **The chain's head** is a subject whose one argument is `project()` as written, an options object
   in TypeScript's spelling: `{"chain": [{"name": "project", "args": [{"root": ".", "scriptDirs":
["scripts"], "ignore": ["generated/**"]}]}]}`, each key absent when not given (absent, never
   `null`). Every `scriptDirs` entry must be among the request's roots, with the caller's reason,
   else the rule is refused by name: the host derived them from the call, and the two must agree.
3. **The files** (architecture I4, enforcement C3, C4, C5). The kernel's walk
   (`eess-kernel-native/src/file_walk.rs`, extended to see a folder's path) lists every `.py` under
   `root` (amended by [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 30 to 32 after their review: a folder the rule
   names, and each on the way to it, is walked whatever marks it). It leaves a folder out only by a marker, never by a name a package can have: a folder
   holding `pyvenv.cfg` (a venv, by Python's own marker), a hidden folder (`.*`), `node_modules`
   and `__pycache__`, and the caller's `ignore`; a folder holding `__init__.py` or `__init__.pyi` is
   never left out. What it leaves out (each folder, its reason and its count of `.py` files), each symbolic link to a folder (not followed) are listed in the answer (`leftOut`), which the run's explanation prints (tasks 42 and 57). A symbolic link to a file is followed. An unreadable folder is a cause, as an unreadable file is, where the path filters admit its path (point 8; built by [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 37 as "where they may select a file in it", since `locked/*.py` does not match `locked`). `.pyi` files are not subjects: importlib never loads one, and a stub's
   imports are type-only; they serve resolution only (enforcement M6, architecture I4). A file
   CPython refuses or the engine declines (a syntax error, an encoding other than UTF-8, unreadable,
   nested too deeply) is never judged from a recovered tree: it is loaded, not examined, and a
   cause (point 8). `sourceEmpty` is true when the walk kept no `.py` file.
4. **Paths** (architecture D4). A glob matches a path relative to `root`, with `/`; a finding's
   `file` is relative to `cwd`, where the terminal reads waivers and code frames.
5. **The vocabulary**, each step in TypeScript's spelling, with the Python the emitter writes:

   | kind        | steps (Python)                                                                                                                                                                                                                                          |
   | ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | subjects    | `functions`, `modules`, `calls`, `references`, `exceptHandlers` (`except_handlers`), `variables`, `comments`                                                                                                                                            |
   | filters     | `resideIn`, `doNotResideIn`, `arePublic`, `areMethods`, `areAsync`, `haveDecorator`, `areClassFields`, `catchBroadly`, `areTypeIgnores`                                                                                                                 |
   | conditions  | `haveTypeHints`, `notHaveTypeHints`, `notImport`, `onlyImport`, `beFreeOfCycles`, `notCall`, `notRead`, `notBeSilent`, `haveAReason`                                                                                                                    |
   | made values | `files(...globs)`, `modulesNamed(...names)` (`modules_named`), `stdlib()`, `thirdParty()` (`third_party`), as `{"chain": [{"name", "args"}]}`                                                                                                           |
   | the rule    | `that`, `and` (`and_`), `should`, `andShould`, `because`, `rule({id, because, suggestion, docs, imperative})`, `excluding` (texts only until task 80 settles patterns), `expectEmpty`, `expectNonEmpty`, `expectAllExcluded`, `expectMissing(...names)` |

   Steps before `should` are filters, after it conditions; a filter after `should` gets the
   kernel's misplaced-step advice, a rule with no `should` the kernel's assertion-less finding
   (enforcement I5). Which subject admits which step is one table in eess-py-native, written out as
   data by a test, which task 81's description must equal ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3; architecture
   I7). The steps every builder shares (`that` to `expectAllExcluded`) are read by one reader in the
   kernel (`recorded_rule.rs`), eess-py its first user (architecture I5). The names are permanent
   ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3): `resideIn` matches a file or a folder by one glob, where eess-ts and
   eess-md have `resideInFile` and `resideInFolder`; `notImport` takes a made value, where eess-ts's
   `notImportFrom` takes globs; `files()` is eess-py's own, beside eess-crossvalidate's of another
   package. No word is both a filter and a condition ([ADR-023](../../adr/023-a-predicate-and-a-condition-that-share-a-word.md)).

6. **Refusals**, each `{"judged": false, "reason"}` naming the step, subject or option and what to
   write instead, [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's "a rule kind or option the engine does not judge": an
   unknown subject, step, option, option value or made value; a step on a subject that does not
   read it; `select`; `satisfy()` and any function the caller wrote, until tasks 58 and 59; a
   `scriptDirs` entry with no root. "A value that is not data" stays the host runtime's.
7. **Globs and names** ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md); architecture I3, enforcement C2, I4; [spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md)).
   `resideIn` and `doNotResideIn` are selectors and `ignore` discovery: a glob there that matches no
   file is the kernel's dead-glob finding, with its on-disk diagnosis, which the answer carries
   (point 9). A condition's target that names nothing is a finding too, for it is the fail-open
   [spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md) measured in the tools eess-py replaces: a `files()` glob that matches no walked file
   (saying so when it matches files the walk left out); a `modulesNamed()` name the resolver finds
   no module for, in the roots, on `sys_path` or among the standard library's names (a dotted name of the standard library's only where a folder or Python itself has it: the review of tasks 33 to 37); a `notCall()`
   or `notRead()` name whose module does not resolve, or whose first attribute is no top-level binding of that module where its file is read (`os.gettenv`); past the first attribute, disclosed. A name another module re-exports (`app.settings.getenv`, `settings` importing it from `os`) is followed one `from` import, or is a cause where an origin could match (task 39). Each is a finding of its own message, never the kernel's "examined zero units" (the rule examined): eess-py fails closed here by [ADR-009](../../adr/009-agent-first-failure-surfaces.md) while [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) is Proposed, and the kernel's reading of a condition's glob as an answer stands for the other dialects until the owner settles [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md). Forbidding a module on purpose while no
   environment holds it is declared by `expectMissing(name)`, which expires as the family's declarations do: a declared name that resolves is a finding ("`expectMissing('x')`: x resolves to <path>; remove the declaration"), and a declared name that is no target of the rule is refused as stale. A name the resolver declines is
   disclosed, not refused (built by task 37 as a cause, the one disclosure a reader cannot miss: setuptools
   puts a finder in most environments, where a misspelt name would otherwise pass).
8. **Undecided causes** ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md); enforcement C1, architecture I2). Two kinds, never one
   field for both. A file with no facts (point 3) makes every subject it holds undecided where the
   path filters admit it: one cause per file, made by the kernel's constructor for undecided
   subjects, and the receipt's `undecided` is what the kernel counts of those findings, never a
   number the dialect sends. An element in a file that parsed which a filter cannot judge (a `catchBroadly` or `haveDecorator` name a star import leaves open, task 40) is a subject-level cause of the same kind, made by the same constructor and counted, where the path filters admit it. An element a condition cannot judge is an unsuppressable finding on an element that was examined: an import unresolved, declined or dynamic (task 37), a call or read whose qualified name is declined (task 39). The kernel's constructor for undecided subjects returns their count with its findings, and `receipt_answer` and `evidenced` take `undecided` from that count, never from the field a dialect fills (task 42, with a kernel case: a receipt whose field says 2 and that holds no cause answers 0, and is vacuous). Every cause and every finding
   of point 7 bypasses the filters, so `.warn()`, a waiver and a baseline never soften one
   (enforcement M1).
9. **The answer carries the whole evidence** (architecture I2, enforcement I6). `receipt_answer`
   writes `Evidence` with its own serde (which omits a zero, a false and an absent value, so
   eess-gherkin's and eess-mermaid's answers do not change), `terminal::evidenced` takes the
   dead-glob diagnosis, and `eess-dialect-rule-said` admits `undecided`, `deadGlob` and eess-py's
   `leftOut`. The waivers' slot is reserved: `# eess-exclude` is read by the kernel's one parser
   from comment spans eess-py's answer carries ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)), task 44's additive field.
10. **Each subject's elements**, what a finding names (architecture I1, enforcement M4):

    | subject          | an element                                | `element`                                            | `line`                            |
    | ---------------- | ----------------------------------------- | ---------------------------------------------------- | --------------------------------- |
    | `functions`      | each `def` and `async def`, methods too   | its qualname (`Settings.validate`)                   | its first decorator's, else `def` |
    | `modules`        | each walked file                          | its module, or its path where it has none            | 1                                 |
    | `calls`          | each call the facts read                  | the callee as written; matched on its qualified name | the call's                        |
    | `references`     | each dotted read the facts hold           | the name as written; matched on its qualified name   | the read's                        |
    | `exceptHandlers` | each `except` clause                      | its function's qualname, or the module               | the clause's                      |
    | `variables`      | each module-level and class-level binding | its qualname (`Settings.model_config`)               | the binding's                     |
    | `comments`       | each comment the facts hold               | the comment's text                                   | the comment's                     |

    `examined` counts the elements the conditions judged, after the filters. A finding of an import condition (`notImport`, `onlyImport`, `beFreeOfCycles`) names the offending import's line, one finding per import, so a waiver above it reaches it; the module's line 1 is for a finding about the module itself. `element` is the qualname alone, so an `.excluding()` text is pinned by an exclusion case beside a same-named element in another module (tasks 44 and 45).

11. **Matching, pinned** (enforcement I1, I2): a `modulesNamed` name matches the module an import
    resolves to, relative imports resolved first, and its dotted descendants, part by part (`psycopg`
    matches `psycopg.rows`, never `psycopg_pool`; `app.schema` never `app.schemas`). An import names
    the module it resolves to and, for `from m import x`, its submodule `m.x` where there is one;
    the parents it runs are not counted as imported. `stdlib()`, `thirdParty()` and a project's
    `files()` split every resolved import by its origin (task 25's `project`, `stdlib`,
    `third-party`); an import with no origin is a cause, never a member of a split.
    **Amended by [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s review of tasks 33 to 37** (2026-12-15, the entry of that review says why and how
    each was measured):
    - _Origin_ is of the file, where it lies, never of the module's first name; a namespace package's is its
      folders', and not known where they are not all one's.
    - _A file's names_ are every one its real path has, so a `modulesNamed`, a `files()` and a
      `haveDecorator` name hold of it whichever link or root an import reaches it by.
    - _`from m import x`_ names for `onlyImport` the submodule `m.x` alone where `m` binds no other `x`, and `m`
      beside it where it does or is not read; `notImport` asks both. An `x` that `m` neither binds nor holds resolves
      to nothing. `from m import *` names the submodules it takes.
    - _An order of the roots_ is the runner's to choose, so an answer that turns on it is a cause.
    - _A name settles an import that resolves to nothing_ only against a `modulesNamed` whose every name lies
      outside the project or is declared missing, and only where nothing in the project or in what is
      named could be imported by its first part. `except ImportError` settles nothing more under `notImport`.
12. **The proof** (enforcement I1). The rule cases are plans written as the builder will write them,
    committed with a fixture project and the environment and roots of each interpreter. The
    reference evaluator (`record/py/rules.py`, task 31) reads each plan over CPython's facts and
    resolution and writes the expected receipt; the runner replays each plan through the seam's
    `judge` and compares the receipt and the terminal's verdict. The evaluator and the engine share
    the semantics above, so they cannot catch a mistake both make: for that, [spike 0418](../spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md)'s
    break classes (an import plain, relative, aliased, mistyped, dynamic, missing, after a syntax
    error; a misspelt target, a namespace package, an unresolved import into the forbidden layer,
    `from pkg import submodule`) and this spike's (a file not UTF-8, a file in a left-out folder, a
    renamed `files()` target, a star import, an alias for `notCall`, an empty root under
    `expectEmpty`) are cases whose verdict, red or green and the finding's kind, is written by hand,
    reviewed, and checked at the terminal: new behaviour, decided ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 7), the
    one exception to [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s "no expected answer is written by hand". Task 31's and task
    34's proofs, which read the lab's counts, are these cases.
13. **Cost** (architecture D3): each rule's request walks, reads, parses and resolves the project
    again; task 33 measures it on Django's 2,922 files, and a memo on the handle, keyed by what the
    request carries, stays possible because the request carries it all by value.

## Recorded, not built here

- eess-ts reads a condition's glob that matches nothing as no fault (`eess-ts-native/src/eval/diagnose.rs`, by the kernel's classification in `glob_site.rs`), and a selector of several globs with one dead is silent while another lives: two records, the first premised on [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), which is Proposed, so settling it is the owner's (enforcement C2 and its residuals; architecture N2).
- eess-gherkin, eess-mermaid, eess-md, eess-ts and eess-crossvalidate each read the shared rule
  steps their own way, and have drifted (architecture I5): moving them onto the kernel's reader is
  its own work.
- `.pyw` files, extensionless scripts and notebooks are not walked; `docs/python.md` says so
  (task 71).
- A host with no interpreter (a Rust host writing eess-py, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1) has no
  environment to send: for the plan of that host; point 1 leaves it room.

## Out of this spike

The roots' derivation (tasks 50 and 51), the environment reader (task 49), the Python builder and its
terminals (tasks 53 to 57, 81), hand-written functions (52, 58, 59), and the option names of tasks 34
and 38.
