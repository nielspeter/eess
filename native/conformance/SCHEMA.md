# The eess conformance cases — schema `eess-conformance/1`

A case is one rule execution of the reference engine, recorded while its own test suite ran:
the rule as data, the project it ran on, and everything the engine reported. Any implementation
can replay a case and compare. The recorded answer is the reference engine's and is never edited.

## Layout

```
native/conformance/
  cases/eess-ts/<test file>.json     one file per test file of packages/ts/tests ("/" written "__")
  cases/eess-ts/known-differences.json   cases a named implementation is known to answer differently
  cases/eess-ts/decided.json         the cases the native release answers otherwise on purpose, pinned ("Decided answers")
  cases/eess-ts.suite.json           what the recording run saw: tests, executions, cases
  record/                            how the cases are recorded (JavaScript; not needed to replay)
```

## A case file

```jsonc
{
  "schema": "eess-conformance/1",
  "dialect": "eess-ts",
  "testFile": "packages/ts/tests/builders/module-rule-builder.test.ts",
  "projects": { "<project id>": Project },   // the projects this file's cases carry
  "cases": [Case]
}
```

### Case

| field | meaning |
| --- | --- |
| `key` | 12 hex digits over the case's content. `<file name without .json>#<key>` names a case. |
| `tests` | The titles of the tests that made this execution (`describe > it`). More than one when several tests ran the same rule on the same project with the same answer: cases are deduplicated within a file. |
| `terminals` | How it was run: `check`, `warn`, `violations`. |
| `executions` | How many recorded executions this case stands for. |
| `id` | The rule's id (`.rule({ id })`), or `null`. |
| `builder` | The reference engine's builder class, for reading. |
| `plan` | The rule as data (below), or `null` when its making was not seen. |
| `notData` | Present when the plan holds something that is not data (a hand-written function, a class instance): what. |
| `unrecorded` | Present when the builder was made where the recorder does not reach: what. |
| `handWritten` | Present when the rule is (or holds) a builder whose class the test wrote: `[{ "class", "extends", "defines": [its own methods] }]`, seen by the construct trap of `record/setup.mjs` (`new Sub(…)`, `Sub` extending an eess builder class). Its steps are `{ "name": "new Sub", "handWritten": {…} }`. A replay declines it by design: the class is code, not data. |
| `projects` | The projects the rule names, in the order met: `{ "kind": "disk", "how": "project"\|"workspace", "tsconfig": [paths] }` or `{ "kind": "files", "id": "<project id>" }`. |
| `cwd` | The working directory of the reference run. Relative paths in a report are relative to it. |
| `env` | Present when the recording named the variables Node reads its default locale from (`LC_ALL`, `LC_MESSAGES`, `LANG`; `record/moved.config.mjs`, finding 3600): the reference run's, which order what stock's `localeCompare` orders. The native release orders by UTF-16 code unit under every locale (finding 6096), so a replay reads no `env`, and the cases whose order was the locale's are listed in `known-differences.json`. Not in the case's key. |
| `findings` | What the reference engine reported, in its order, after the rule's exclusions and exclusion comments, each with the fourteen fields below. `null` when the terminal threw before reporting (`threw` says what, its first line; `threwBy` the class of the error, finding 5801: `ArchConfigError` is eess-ts's refusal, `InvalidOperationError` ts-morph's, raised by the caller's own project for a node it forgot, which no plan or text carries and a replay declines by that). |
| `examined` | How many units the rule examined (the receipt's count), or `null`. |
| `walkBudget` | Present when the test set the disk walk's budget through eess-ts's test-only door (`setDiskWalkBudgetForTests`): the entries the walk read before it gave up, which the replay walks with too (finding 5775). In the case's key. |
| `identities` | eess-ts rule cases (finding 3702): each finding's `identity` (`ArchViolation.identity`, what a baseline keys it on), in the order of `findings`, `null` for a finding without one; present when at least one finding has one, so a case without it gave none. Not a report field and not in the case's key; recorded by `record/setup.mjs`, carried into committed cases by `record/identities-carry.mjs`. |
| `keys` | eess-ts rule cases (finding 4496): per terminal (`check`, `warn`, `violations`), the keys of each violation the terminal handed its caller, in order (`Object.keys` of each one `violations()` returned or a thrown error carries): the object eess-ts's constructor and its filters built, which a test runner prints of a failing check. Present when the terminal handed at least one; a call given a baseline or a diff hands fewer than its findings and is left out. Not in the case's key; recorded by `record/setup.mjs`, merged by `record/merge.mjs` (`keysVary` counts a key whose calls disagree), carried into committed cases by `record/identities-carry.mjs --field=keys`. |
| `sourceEmpty`, `declaredEmpty` | The receipt's other evidence, when set. |
| `acceptedWarnings` | Present when the rule defers named findings (`asSeverity('warn', { accepted })`); for a `check`/`warn` terminal the recorded severity is then the rule's own, without the per-finding escalation. |
| `runs` | What the terminal calls of this case wrote (finding 3300), one entry per distinct call: `terminal`, `args` (its arguments as plan Values: `[{ "format": "json" }]`, `[]`), `stdout`, `stderr` (the whole text), `stdoutWrites`, `stderrWrites` (each write, in order: one entry per `process.stdout.write`/`process.stderr.write` call or console call, heard whatever the test put in their place), `tests` (the tests that made it), `executions`, `byTest` (how often each test made it), and `broadMatchersAsked` when the plan holds `expression()` matchers (one boolean per matcher, in the plan's depth-first order: whether its `matches()` had run before this call; eess-ts warns on a matcher's first match attempt only, finding 3876). Not in the case's key. |

A case file may also carry `outputNotAccounted: { "<test>": [calls] }`: the tests that made eess calls
no case of the file accounts for (the recorder's `direct` tally: anything but a builder method or
terminal, a method of an object a recipe made, a `new` of a builder, or a function whose value is a
step of a plan the test's cases carry, such as `run`, `runCheck`, `checkAll`). What such a test
asserts about eess's output may have been written by those calls, so no case of it covers it.

A finding has exactly the fields of `eess-ts check --format json`:
`rule, ruleId, severity, element, file, line, kind, message, because, suggestion, docs, codeFrame,
measured, relatedFiles`. Absent values are `null`. A finding about the rule itself has `file: null`
(the command line would name the rule file there; no rule file exists here).

### Plan

`{ "chain": [Step] }`, the calls as written: the first step is the entry point, each next step a
method on what the previous returned. The terminal (`check`, `warn`, `violations`) is not a step.

`Step` is `{ "name", "from"?, "args": [Value] }`. `from` is the package entry point that exports
the name (`@nielspeter/eess-ts`, `@nielspeter/eess-ts/rules/metrics`, `@nielspeter/eess`), or
`internal:<source path>` for a function the tests reach by a source path and no entry point exports.
A step the test wrote as `new X(arg)` is recorded as the call of the eess-ts function whose source is
exactly `return new X(arg)` (`classes(p)` for `new ClassRuleBuilder(p)`; `within(s).functions()` for
`new ScopedFunctionRuleBuilder(s)`), marked `"constructed": "X"`.

`Value` is JSON, with these shapes for what JSON lacks:

| shape | stands for |
| --- | --- |
| `{ "chain": [...] }` | a value built by eess calls (a predicate, a matcher, another builder, a project) |
| `{ "regex": "...", "flags": "..." }` | a regular expression |
| `{ "set": [...] }` | a Set |
| `{ "opaque": "..." }` | something that is not data; the case lists it under `notData`. A function carries `source`: its text as the test runner ran it (types stripped), cut at 4000 characters. An object with functions carries `sources`, one per member. An engine may stand in for a function whose exact text it knows, and must decline any other. |

A project is always `{ "chain": [{ "name": "project" | "workspace", "from": "@nielspeter/eess-ts", "args": [tsconfig path(s)] }] }`,
whatever the test built it from; a project the test built by hand is `project(tsconfigPath)`.

### Project (carried by the case)

| field | meaning |
| --- | --- |
| `tsconfigPath` | Where the project's tsconfig is. |
| `tsconfig` | A tsconfig to write at `tsconfigPath`, or `null`. It is not `null` when the test built the project by hand (in memory, or by wrapping a ts-morph project): the recorder then wrote one, with the compiler options the reference project had, said as a tsconfig says them, and `files`: exactly the project's source files. It is `null` when the test called `project()`/`workspace()` on tsconfigs of its own: those are among `extra`, as written, with the configs they extend. |
| `files` | `{ absolute path: text }`: the project's source files. |
| `extra` | `{ absolute path: text }`: other files the engine may read. For an in-memory file system, every other file in it, and, when its paths lie under a temporary directory that also exists on disk, the text files there (a test's `package.json`, `.git`). For a project in a temporary directory, every other text file under that directory's top folder. Otherwise the `package.json` files from the project's folder down and the non-`node_modules` files its imports resolved to. |
| `links` | `{ absolute path: target }`: symbolic links under a temporary directory (a package manager's `node_modules` layout). |
| `dirs` | Empty folders under a temporary directory. |
| `truncated` | The temporary directory held more than the recorder carries (4000 entries, 4 MB, no binary files). |
| `originalTsconfig` | The text of the tsconfig the test had at `tsconfigPath`, when there was one. Not replayed. |
| `memory` | The test held the files in memory. The reference engine then read no exclusion comments (it reads them from disk). |
| `handBuilt` | The test wrapped a ts-morph project by hand instead of calling `project()`. |
| `held` | With `handBuilt`: the project as eess-ts's native host sends it (`heldRead`, finding 5775): `tsConfigPath` as the caller gave it, `options` (its `getCompilerOptions()`, a JSON copy: `lib` as written, enums as numbers), `disk` (`false` for a ts-morph project in memory) and `also` (`{ absolute path: text }`, the other files of its ts-morph project); its files are `files`, in order. `onDisk` (finding 5801), when the project's paths name a temporary folder the test also made on the disk: the paths of `extra` read from that disk (a `package.json`); with `dirs` and `links`, what the engine reads from the disk beside the project, as beside a caller's own. A project held in memory (`disk` `false`) is replayed as the engine is given it in production (`held.rs`), at its own paths and with the options sent, not as a staged copy; one with a disk beside it has only that disk staged under `R`, and its paths and the plan's read there as in step 2. A rule that reads types has its host's TypeScript checker: `replay/ts-checker.mjs --held`, over a ts-morph project in memory with the texts and options sent. |

## Paths

Every path under the eess clone is written `<EESS>/...`. Other absolute paths are as the test had
them (`/src/a.ts` for an in-memory file system, a temporary directory otherwise).

## Replaying a case

1. **A case whose projects are all `disk`**: put the clone's real location for `<EESS>` everywhere,
   make `cwd` the working directory, judge `plan`, compare with `findings`.
2. **A case whose projects are all `files`**: choose an empty directory `R`. Put `/__eess__` for
   `<EESS>` everywhere. Write every file of `extra` and `files` at `R` + its path, `tsconfig`
   (when not `null`) at `R` + `tsconfigPath`, make every folder of `dirs`, and every link of
   `links` (an absolute target gets `R` in front). Make `R` + `cwd` the working directory. Put `R` in front of the
   tsconfig path of every `project()`/`workspace()` in the plan, and in front of every other
   string of the plan that starts with the top folder of a staged file (a glob or a path the rule
   wrote absolutely: `/src/**`, `/tmp/x-1/left/a.ts`). Judge it, remove `R` from every
   string of the answer, compare with `findings`.
3. Compare the fourteen fields of every finding, in order, and `examined` where it is not `null`.
4. For a case identical in its findings, replay each of its `runs`: the rule again on a session of
   its own, then the terminal with its `format` (`check` reports through `reportViolations`, `warn`
   writes its warnings, `violations` writes only what the filters write), and compare each write,
   `R` removed from the native ones and `<EESS>` put in the recorded ones; in a staged case a run of
   `../` counts as one (the staged working directory sits at another depth, so a path relative to it
   climbs a different number of folders), and in a case judged where the clone is, a run of `../`
   that climbs from the working directory to the root is the absolute path it names, the recorded
   one read from where the clone stood when recorded, seven folders deep (`replay/place.rs`,
   finding 6132). A run whose arguments
   hold a baseline, a diff or another option is declined by that reason. A run that differs fails
   unless `known-differences.json` names the case under `outputs`; it never changes the case's
   verdict on its findings.

An implementation may decline a case (a rule kind it lacks, a value that is not data). A declined
case is counted by reason and is not a failure. A judged case that differs is a failure.

## What a replay cannot reproduce

- A project a test built by hand is replayed as `project(tsconfig)`. Where the reference engine
  treats the two differently, the case differs for that reason and not for the rule's.
- A project staged under `R` has `R` in front of every path. A glob that matches a folder name of
  `R` sees a different path; a plan string that only looks like a staged path gets `R` too.
- For an in-memory project the reference engine read nothing from disk: no exclusion comments, no
  `package.json`, no `node_modules`. A staged copy is on disk.

# The kernel's pure-function cases — schema `eess-kernel-cases/1`

A case is one call a test made to an exported function of the kernel (`packages/core`,
`@nielspeter/eess` and `@nielspeter/eess/internal`), recorded at that boundary while the test ran:
the function, its arguments as data, and what it returned or threw. Only the test's own calls are
recorded (the outermost eess call), not what the kernel calls inside. The recorded answer is the
kernel's and is never edited.

## Layout

```
native/conformance/
  cases/kernel/<function>.json        one file per function (`new X` for a constructor, `X.m` for a method)
  cases/kernel/known-differences.json cases the Rust kernel is known to answer differently, with the cause
  cases/kernel/retired.json           functions whose cases are replayed another way, with why and by what
  cases/kernel/written/<function>.json  cases of a function stock's tests never call, recorded from stock
                                      over inputs written for it (`record/kernel-walk-files.mjs`;
                                      `record/kernel-predicate-doors.mjs`: `kleene.test` and
                                      `kleene.undecided`, finding 6164); the runner reads them beside
                                      the rest, the suite's merge leaves them
  cases/kernel.suite.json             what the recording saw: tests, tests recorded, calls, cases, per function
  cases/kernel.sequences.json         per test file, its kernel calls in order (schema `eess-kernel-sequences/1`)
  trace/                              how they are recorded (a vitest config, a vite transform, a setup file)
  inventory/<suite>.json              every test of a suite, classified (schema `eess-test-inventory/1`)
  inventory/identity.json             the tests that assert object identity or a count of eess's work
                                      (schema `eess-identity-assertions/1`, trace/identity-merge.mjs)
```

An inventory entry's `class` is `data case`, `rule`, `gate`, `required TypeScript`, `retire`, `none fits`
or `by design`. `by design` (finding 4025) is a test whose subject the native engines do not take on by
design (ADR-025) and none of whose assertions is on what they do: its `byDesign` names the reason
(`the real Mermaid, run in a Node worker`; `Node loads a rule file or config`), and its `seam` stays the
one the trace gave, which the merges select by. The scoreboard counts it `by design` with that reason.

Recorded from `packages/core/tests` (every test) and from the `packages/ts/tests` tests the inventory
assigns to the seam `pure function (kernel)`.

## A case file

`{ "schema": "eess-kernel-cases/1", "function", "module", "cases": [Case] }`

| field | meaning |
| --- | --- |
| `key` | 12 hex digits over the case's content; cases are deduplicated over everything recorded. |
| `function`, `module` | The kernel function (`formatViolations`), the module that exports it (`format`). |
| `tests` | Every test that made this call: `{ file, test }` (`describe > it`). |
| `calls` | How many recorded calls this case stands for. |
| `cwd` | `process.cwd()` during the call. |
| `env` | The environment variables a kernel function may read (`CI`, `GITHUB_ACTIONS`, `NO_COLOR`, `FORCE_COLOR`, `TERM`, `EESS_*`). |
| `input` | The arguments, as Values (below). |
| `output` | What it returned, as a Value. Absent when it threw. |
| `threw` | What it threw, as a Value (`{ "$error": name, message, props }`). |
| `inputAfter` | The arguments after the call, when the call changed them. |
| `stdout`, `stderr` | What the call wrote, when it wrote anything. |
| `stdoutWrites`, `stderrWrites` | Each write of the call, in order (one entry per `write` call), when it wrote anything (finding 3300). Not in the key; `writesVary: true` when calls of one key split their output differently (the joined text is then compared alone). |
| `reads` | What it read from disk: `{ op, path, text \| entries \| exists \| stat \| real \| error }`. |
| `writes` | What it wrote to disk: `{ op, path, text? }`. |
| `receiver` | For a method: how the object was made, `{ new: Class, input }` or `{ function, input }`; `{ unknown: Class }` when it was made where the recorder does not reach. |
| `stateful` | The function reads or changes the kernel's module state (`record*`, `reset*`, `*Notice`, …): its answer depends on earlier calls. |
| `inputNotData`, `outputNotData` | What in the input or output is not data (`function`, `instance of Project`, …). Such a call is not this seam: it is counted, not replayed. |
| `tooLarge`, `recorderError` | The recording of this call is incomplete. |
| `tree` | A written `walkFiles` case (finding 5972): the folder tree the call walked, made in a new temporary folder that is its working directory (`cwd` is `<TREE>`, and `<TREE>` in `input` is that folder's path). Each entry `{ path \| hex, kind, to?, mode? }`: `kind` `file` (its text is its path), `dir`, `link` (to `to`, which need not exist) or `fifo`; `hex` the path's bytes, for a name that is not UTF-8; each `mode` (octal) set after every entry is made, deepest first. A replay makes the same tree; a user every folder is open to is declined. |

### Value

JSON, with tagged shapes for what JSON lacks: `{ "$undefined": true }`, `{ "$hole": true }` (an
array hole), `{ "$number": "NaN" | "Infinity" | "-Infinity" | "-0" }`, `{ "$bigint": "…" }`,
`{ "$regex": source, "flags", "lastIndex"? }`, `{ "$set": [...] }`, `{ "$map": [[k, v], ...] }`,
`{ "$date": iso }`, `{ "$error": name, "message", "props"? }` (own fields and the class's getters),
`{ "$called": [], "returns", "source" }` (a member function of an answer, called once with no
argument after the call: `trace/setup.mjs`'s `READ_THROUGH`, eess-gherkin's `features()`),
`{ "$array": [...], "props": {...} }` (an array with own fields: a receipt, `CollectResult`, is the
violations with its evidence), `{ "$kernelObject": Class }` (a kernel object returned: its methods are
cases of their own), `{ "$calls": [{ "input", "output" | "threw" }] }` (a function returned that the
test then called, each call as the test made it, what the calls read added to `reads`:
`trace/setup.mjs`'s `CALLED_AFTER`, `sourceLookup`), `{ "$notData": what, "source"? }` (a function
carries its text).

Every path under the eess clone is written `<EESS>/...`.

## Replaying a case

Put the clone's real location for `<EESS>` everywhere, make `cwd` the working directory, call the
function of the same contract with `input`, compare with `output` or `threw` and, where the function
writes, `stdout`/`stderr` and each write (`stdoutWrites`/`stderrWrites`, the native session's writes
since the call began). Key order, and absent against `undefined`/`null`/`false`, are not
differences. A temporary folder (`/tmp/<name>`) the call named or read, gone since, is staged at its
recorded path with what `reads` (and the receiver's `reads`) say was there, and removed after the call;
a case whose `reads` still do not match the disk is declined.

A method's `receiver` may also carry `reads` (what the object read while it was made: a baseline
file) and `nested: true` (made inside an eess call, eess-ts's `withBaseline` making its `Baseline`).

**Module state.** A case marked `stateful` (or one that reads state the recorder does not name,
`applyFilters` reading the source-text registry) is replayed after the calls before it in its test
file that leave state (`reset*`, `record*`, `register*`, `set*`, `activeNotice`, `applyFilters`, the
report functions, `writeStderr`), one session for the file, as vitest gives each file its own module
state. `kernel.sequences.json` holds the order: `{ "files": { "<test file>": [entry] } }`, each entry
with its `test`: `{ "test", "key" }` for a case, `{ "test", "call" }` written out for a call that is
no case (outside a test, or in a test of another seam), and `{ "test", "registry" }` where the
source-text registry (ADR-024, realm state on `globalThis`) changed past the kernel since the last
kernel call (a test forging it, its `afterEach` deleting the key): `{ "$absent": true }` or the key's
`{ value, writable }`. Only files with such a call or change are written. The kernel's `applyFilters`,
`registerSourceText` and `sourceLookup` read the registry and no other module state, so they are
replayed after the registry alone: from the last `registry` entry before them, then the
`registerSourceText` calls after it. If an earlier call that leaves state has no counterpart, or its
input is not data, the case is declined with that reason.

**The predicates' JavaScript.** `membership`, `partition` and the written `kleene.test` and
`kleene.undecided` are replayed twice: by the kernel's runner through its own `run` of the
instruction list, and by `replay/kernel-predicates.mjs <core package>` through the JavaScript the
kernel writes for it (`predicatesSource`), run in Node as the core package loads it, each case's
predicates built again from the data they carry as one program (finding 6164). It prints
identical, decided and different, and the shapes of the text it ran (subroutines written as
functions, blocks inside them and in the main routine); a difference, a case it cannot build, or a
shape no case reaches fails it.

**Retired.** A case whose function `retired.json` lists, every test of which is in that entry's
`testFile`, is counted as retired: not judged, not declined. The entry says why and what replays it. A case may be declined (no
counterpart, not data, module state, writes files); a declined case is counted by reason and is not a
failure. A judged case that differs is a failure unless `known-differences.json` names it with its cause.

# A property pool — schema `eess-property-pool/1`

A test that proves a property by enumeration (every expression of a space, checked against brute
force) is recorded as its pool: every member the test checks, what the test's ground truth says of
it, and the reference engine's verdict. It is recorded by running the test's own functions over the
test's own pool, in the test module, while the test runs (`trace/pool.config.mjs`); nothing in the
clone is edited.

```
cases/eess-ts/pools/glob-evaluator-soundness.json   packages/ts/tests/core/glob-evaluator-soundness.test.ts
```

`{ schema, testFile, property, maxNodes, universeBits, universe, sites: { live, dead }, enumerated,
skippedOverThreeFreeLeaves, checked, falseReds, missed, cases: [Case] }`, one case per line:

| field | meaning |
| --- | --- |
| `expr` | The expression as the test shows it (`not(and(live, opaque))`). |
| `nodes` | How many combinator nodes it has. |
| `expression` | The expression as data, each free leaf (`live`, `opaque`) with its index `i` (the free-leaf assignment). |
| `freeLeaves` | How many free leaves it has. |
| `alwaysEmpty` | The brute-force verdict: it selects nothing for every assignment of its free leaves over the four-element universe. |
| `witness` | When not always empty, the first assignment (one 4-bit set per free leaf, in the test's order) under which it selects something. |
| `globTree` | The tree eess built for it (`combineGlobs`, `negateGlobs`, `globNode`); a site leaf written by name, `{ "site": "live" \| "dead", "polarity"? }`; `null` when eess built none (an opaque expression). |
| `dead` | eess's verdict (`isDeadGlobTree` over the test's universe). |

Replaying: build the implementation's tree for `expression`, compare it with `globTree`, redo the brute
force, and check soundness (no `dead` where not `alwaysEmpty`) and completeness (`dead` wherever
`alwaysEmpty`). `crates/eess-ts-native/tests/glob_soundness.rs` does this.

# The dialects' pure-function cases — schema `eess-function-cases/1`

A case is one call a test made to an exported function of a dialect package (eess-ts, eess-md,
eess-mermaid, eess-crossvalidate, eess-gherkin), recorded at that boundary as the kernel's are
(`TRACE_FUNCTIONS=1`): the same fields as `eess-kernel-cases/1`, and `package`. Recorded from the
tests each suite's inventory assigns to the seam `pure function (dialect)`.

```
cases/functions/eess-<package>/<function>.json        one file per function the package exports
cases/functions/eess-<package>/known-differences.json cases a native crate is known to answer differently
cases/functions/functions.suite.json                  what the recording saw, per suite and per function
```

(Under `cases/functions/`, not `cases/eess-<package>/`, which holds the rule-level cases.) A file is
`{ schema, package, function, modules, cases }`. Replayed by `crates/<package>-native/tests/function_cases.rs`
as the kernel's are; a case that reads or writes the disk, or has module state, is declined.

**eess-mermaid and eess-crossvalidate** (`TRACE_PKG=mermaid|crossvalidate` only, trace/setup.mjs) write
two kinds of value as data that the other suites write as not data:

- a Langium syntax tree (`parseClassDiagram`, `parseErDiagram`): each node is its own properties
  without Langium's links up (`$container`, `$containerProperty`, `$containerIndex`, `$document`), its
  CST node as `{ "line": $cstNode.range.start.line }`, a cross-reference as `{ "$refText" }`;
- an input the test made with `corpus`, `corpusFromText`, `project`, `workspace`, `features` or
  `diagram` and handed to another function (a tree too) is the call that made it:
  `{ "$made": { "function", "module", "input", "trees"? } }`, `trees` every temporary folder `input`
  names as it was right after the call (`{ root, files: { path: text }, dirs, links }`).

The mermaid runner parses a `$made` tree's text again natively; the crossvalidate runner makes a
`$made` input again (`tests/binding_support`) after staging its `trees`, and judges a binding handed a
function the test wrote only when the function's text is one it knows (`KNOWN_FUNCTIONS`).

**eess-ts** (`TRACE_PKG=ts` only, trace/setup.mjs `TS_DATA`, finding 3400) writes what an eess-ts
function hands back holding functions as data:

- a plain object with functions (a matcher `call('x')`, a condition `notExist()`, a predicate
  `areAsync()`): `{ "$members": { field: value, member: { "$fn": true } }, "frozen"?: true,
  "symbols"?: [..] }` (whether it is frozen and its own symbol keys, which tests assert); a function
  (a type matcher `isString()`, a key function `byName()`): `{ "$fn": true }`;
- every call the test then makes of one of those functions, in the case: `returnedCalls: [{ member,
  input, output | threw, stdout?, stderr?, inputNotData?, outputNotData? }]` (`member` empty for the
  function itself); one whose input is a ts-morph node is `{ member, leftTo }` when the elements or
  element-function cases hold that call for the same test (trace/functions-merge.mjs checks), else
  kept whole and the case is declined; a call in another test than the one that made the value is
  a case of its own, `{ function: "{maker}.member", madeInAnotherTest: true }`, declined;
- such a value handed to another eess function is the call that made it (`{ "$made": { function,
  module, input } }`).

A call handed a ts-morph node that the element-function recorder wrote for the same test is left to
it (`callsLeftToTheElementRecorder`; record/ts-query-merge.mjs takes the element calls of `pure
function (dialect)` tests too). The runner judges `$members` with `made::made` and each
`returnedCalls` entry it maps (`evaluate([])` through `elements_only::judge`).

# The gate cases — schema `eess-gate-cases/1`

A case is one mutation of the eess repository and the REAL JavaScript gate's whole answer on it: the
mutation's label, the edit as data, the gate's arguments, and its stdout, stderr and exit code. The
mutations are the three mutation harnesses' own (`md-corpus/compare.mjs mutations`,
`md-ledger/compare.mjs mutations`, `eess-crossvalidate-native/compare.mjs mutations`); the recorder
runs only the JavaScript side, and a native gate replays the cases with no Node. The recorded answer
is the real gate's and is never edited.

```
cases/gates/corpus.json              node scripts/check-corpus.mjs     ↔ eess-md-native corpus <root>
cases/gates/ledger.json              node <eess>/scripts/check-ledger.mjs ↔ eess-md-native ledger <root>
cases/gates/crossval.json            node <eess>/scripts/check-crossval.mjs ↔ eess-crossvalidate-native
cases/gates/known-differences.json   runs a native gate is known to answer differently, with the cause
cases/gates/gates.suite.json         what the recording saw: commit, the clone's state, counts, sizes, times
record/gates.mjs                     the recorder (Node; not needed to replay)
replay/gates.rs                      the replay, shared by the two crates' tests/gate_mutations.rs
```

## A case file

```jsonc
{
  "schema": "eess-gate-cases/1",
  "suite": "corpus" | "ledger" | "crossval",
  "harness": "<the harness command whose mutations these are>",
  "implementation": "eess-md-native" | "eess-crossvalidate-native",
  "eess": { "commit": "<40 hex>", "staged": [paths] | "every tracked file", "nodeModules": bool },
  "gate": { "js": [...], "jsFrom": "...", "native": ["<binary>", ...args with "<ROOT>"] },
  "blank": { "pattern": "<Rust regex>", "replacement": "${1}(T)" } | null,
  "rootToken": "<ROOT>",
  "baseline": [Run],            // the unmutated copy
  "cases": [Case]
}
```

**The copy.** `git archive <commit> -- <staged>` of the eess clone, extracted into an empty directory
(every tracked file when `staged` is not a list): the harness's own file set, at the commit, whatever
the clone's working tree holds. With `nodeModules`, `node_modules` is a link to the clone's (the real
gate needs it; the native gates do not read it). The copy's absolute path is the root: the native
command line gets it for `<ROOT>`, runs with the root as its working directory, and every occurrence
of the root in stdout and stderr is written `<ROOT>` before comparing (the recorder did the same).

### Case

| field | meaning |
| --- | --- |
| `index` | The mutation's position in its harness's list (md-corpus: `MUTATIONS` then `EXTRA`). |
| `label` | The harness's name for it; unique in a suite. A run is named `<label> · <args or "text">`. |
| `rule`, `tolerated`, `extra` | md-corpus only: the rule family, whether the rule should let it pass, whether it is from `mutations-extra.mjs`. |
| `env` | Environment variables the gate runs with (crossval: `EESS_CROSSVAL_GHERKIN_ROOT`). |
| `edit` | The edit, as operations on the copy, in order (below). Read off the mutated copy against the base, not from the mutation's own calls. |
| `unstaged` | Present instead of `edit` and `runs` when the mutation could not be applied (the harness's "not applied"): why. A replay fails on it. |
| `runs` | `[Run]`, one per format the harness runs this mutation in: corpus and ledger the terminal format and `--format json`; crossval the terminal format, `--format json` for every third mutation and `--format github` for every fourth, as its compare.mjs does. |

### Edit operations

| `op` | fields | what a replay does |
| --- | --- | --- |
| `removeDir` | `path` | removes the directory and all it holds |
| `remove` | `path` | removes the file |
| `mkdir` | `path` | makes the (possibly empty) directory |
| `copy` | `path`, `from` | writes the base's file `from` at `path` (a move is `remove` + `copy`; a new file with the bytes of a base file is a `copy`) |
| `symlink` | `path`, `targetInBase` \| `target` | a link to the base's own `targetInBase` (absolute), or to `target` as recorded |
| `patch` | `path`, `hunks: [{ at, remove, insert }]` | the base's file with, per hunk in order, the bytes `remove` at byte offset `at` (of the base) replaced by `insert`. Hunks are Myers' shortest edit over code points, those under 8 code points apart merged, so each is whole UTF-8 text; a file that is not UTF-8, or more than 4000 edits, is one splice (the common prefix and suffix kept), with `removeBase64`/`insertBase64` when not UTF-8. The replay checks the base holds every `remove`. |
| `write` | `path`, `text` \| `base64` | a new file with these bytes |

### Run

| field | meaning |
| --- | --- |
| `args` | Arguments after the gate's own: `[]`, `["--format", "json"]`, `["--format", "github"]`. |
| `exit` | The real gate's exit code. |
| `stdout` | The real gate's stdout, `<ROOT>` for the root. |
| `stderr` | What the native gate's stderr must be: the real gate's, `<ROOT>` for the root, and with `compare: "blanked"` the elapsed time blanked by `blank` (the first match only, as the harness's `String.replace`). |
| `compare` | `blanked` (stderr compared after blanking the native's the same way), `exact`. |
| `refusal`, `stderrJs` | corpus only, when `corpus()` threw and nothing caught it: the error's own line, and the real gate's whole stderr with Node's stack. `stderr` is then the harness's rule: what eess wrote before the throw, then the error line (no stack: it names JavaScript frames). |

## Replaying

Stage the base once per suite and commit; per case, a copy of it whose files are hard links, the
`edit` applied (a file is replaced, never written in place); run the native gate per run; compare
`exit`, `stdout` and `stderr` byte for byte as above. A run that differs fails unless
`known-differences.json` names it (`{ "suites": { "<suite>": { "<label> · <args>": "<cause>" } } }`);
a case that cannot be staged (no commit in the clone, a patch whose removed text is not in the base,
`unstaged`) fails. `cargo test --offline --profile quick -p eess-md-native -p eess-crossvalidate-native --test gate_mutations`.

## Re-recording

`node proto/conformance/record/gates.mjs` (all three suites; `corpus`, `ledger`, `crossval` for one;
`--only <text>` writes a partial file in the scratch directory instead; `--repatch` rewrites the
recorded files' `patch` operations as hunks without running a gate) records against the clone's
HEAD: run it when eess changes (a new commit, new or changed mutations in a harness), then the replay.
The real gates' code is the clone's built packages (`<EESS_ROOT>/packages/*/dist` through
`<EESS_ROOT>/node_modules`) and, for ledger and crossval, `<EESS_ROOT>/scripts/`; `gates.suite.json`
keeps the clone's `git status` when recorded (empty: a dirty tree is refused).

# Conditions and predicates on elements — schema `eess-elements/1`

A case is one call an eess-ts test made itself of a condition, a predicate or a matcher, on elements
it picked: `condition.evaluate(elements, context)`, `predicate.test(element)`, `matcher.matches(node)`
(and `.undecided(element)`, which no test of 8595143 calls). Recorded by `record/elements-setup.mjs`,
a second setup file after `record/setup.mjs` (whose factory wrappers give every condition its recipe):

```
CONFORMANCE_OUT=<dir> npx vitest run --config proto/conformance/record/elements.config.mjs [test files]   (cwd <EESS_ROOT>/packages/ts)
node proto/conformance/record/elements-merge.mjs <dir>
```

```
cases/eess-ts-elements/<test file>.json      one file per test file of packages/ts/tests ("/" written "__")
cases/eess-ts-elements/known-differences.json   cases this engine is known to answer differently (none yet)
cases/eess-ts-elements.suite.json            what the recording run saw
```

A case file is `{ "schema": "eess-elements/1", "dialect": "eess-ts", "testFile", "projects": { "<id>": Project }, "cases": [Case] }`;
`Project` is the carried project of `eess-conformance/1` above.

| field | meaning |
| --- | --- |
| `key`, `tests`, `executions` | As in `eess-conformance/1`: 12 hex digits over the content, the tests that made the call, how many calls it stands for. |
| `method` | `evaluate`, `test`, `matches` or `undecided`. |
| `plan` | The condition's or predicate's recipe, `{ "chain": [Step] }` (a `Plan` as above, with no project at its head): `onlyImportFrom('**/domain/**')` is `{ "chain": [{ "name": "onlyImportFrom", "from": "@nielspeter/eess-ts", "args": ["**/domain/**"] }] }`. `null` when the test wrote the object itself. |
| `unrecorded` | Present when `plan` is `null`: what the object was (`a hand-made object`). |
| `notData` | As in `eess-conformance/1`: the recipe holds something that is not data. |
| `elements` | The list `evaluate` was given, or the one element `test`/`matches` was given, each as below. |
| `elementsNotAList` | Present when `evaluate` was given something that is not a list. |
| `context` | `evaluate`'s second argument (`{ rule, ruleId?, because?, suggestion?, docs?, identifyByArgument? }`), as given. |
| `projects` | The elements' projects, as `projects` of `eess-conformance/1`, each with `load`: the `project(tsconfig)`/`workspace([tsconfigs])` step that loads it. A ts-morph project the test made from a tsconfig (or that an eess `project()`/`workspace()` made) is referred to on disk when it holds exactly that tsconfig's files, unchanged; otherwise its files are carried. |
| `recipeProjects` | The projects the recipe itself names (a condition that takes one). |
| `cwd` | The working directory of the reference run. |
| `answer` | eess-ts's answer: `{ "violations": [Violation] }` for `evaluate`, `{ "value": true\|false }` for `test` and `matches`, `{ "undecided": … }`, `{ "threw": "<first line>" }`, or `{ "notData": … }` for a return value that is not data. |

An element is one of:

| shape | stands for |
| --- | --- |
| `{ "node": Node, "project": i }` | a ts-morph node (a `SourceFile`, a `ClassDeclaration`, …) of `projects[i]` |
| `{ "wrapper": "function"\|"call"\|"jsx", "name", "line", "node": Node, "project": i }` | an eess-ts model (`ArchFunction`, `ArchCall`, `ArchJsxElement`): its own `getName()` and `getStartLineNumber()`, and the node `getNode()` gives |
| `{ "opaque": "<what>" }` | anything else (a test double, a number): not data |

`Node` is `{ "kind": getKindName(), "file": the source file's path, "start": getStart() (UTF-16, no leading trivia), "end": getEnd(), "line": getStartLineNumber(), "name"?: getName() }`.

A `Violation` is what the condition returned, before any filter: the fourteen fields of a finding
less `severity` (a condition stamps none), `kind` from `bypassFilters`.

**Replaying** (`crates/eess-ts-native/tests/element_cases.rs`): stage the projects as an
`eess-conformance/1` case's (`<EESS>` and `R` likewise, in the plan, the elements, `load`); read the
recipe as a rule over the elements' kind (`modules(p).should().<recipe>` for a condition,
`…that().<recipe>` for a predicate); find each element among that kind's subjects (a file by path; a
class, type, function or JSX element by name and line; a call by where it starts); judge the rule on
exactly those subjects, with none of a rule's gates about its selection, the elements one at a time
when they were not given in the project's order; compare the thirteen fields of every violation in
order, or the boolean. A call this engine cannot read is declined by a named reason.

# Which eess tree is recorded and replayed

One variable, `EESS_ROOT`, for every recorder (`eess-root.mjs`) and every replay; by default
`eess-main/` beside this repository, a clone of eess `main` installed and built as eess's CI does it
(`npm ci`, `npm run build`, `npm rebuild`). The old clone `eess/` is still usable by setting
`EESS_ROOT=…/eess`. A recorder refuses a tree whose `git status` is not empty, with a message; every
suite file names the commit and that its tree was clean (`eess: { commit, clean }`). The harness
scripts the run recorders call name the old clone by path: the recorders run a copy of each harness
folder with those paths written as `EESS_ROOT` (`record/runs-lib.mjs`, `harnessDir`).

# How the recordings were made (2026-11-29, eess main 8595143)

```
TRACE_FUNCTIONS=1 TRACE_PKG=<p> TRACE_OUT=<dir>/<p> npx vitest run --config proto/conformance/trace/vitest.config.mjs [files]   (cwd <EESS_ROOT>/packages/<p>)
node trace/kernel-merge.mjs cases/kernel inventory <dir>/core <dir>/ts
node trace/functions-merge.mjs cases/functions inventory <dir>/ts <dir>/md <dir>/mermaid <dir>/crossvalidate <dir>/gherkin
POOL_OUT=cases/eess-ts/pools/glob-evaluator-soundness.json npx vitest run --config proto/conformance/trace/pool.config.mjs   (cwd <EESS_ROOT>/packages/ts)
```

`core` ran whole; every other suite ran only the test files holding a test of the seams recorded, so a
suite's `callsInOtherTests` and `callsOutsideATest` count those files only.
(On 8595143 every suite ran whole, for the inventory: `node trace/static.mjs <p> <file>` and
`SHADOW_TESTS=<eess-ts shadow run>/tests.json node trace/inventory.mjs <p> <dir>/<p> <static> inventory/<p>.json`;
the merges were given each trace with only the lines of the test files holding a seam test, which is
the same input: kernel.suite.json's counts came out identical.)
The identity record (finding 3004): every suite whole, `TRACE_IDENTITY=1 TRACE_PKG=<p>
TRACE_OUT=<dir>/<p> npx vitest run --config proto/conformance/trace/vitest.config.mjs`, then `node
trace/identity-merge.mjs <dir> inventory/identity.json`. Per test it lists the identity assertions the
run saw (`identity`: matcher, line, each side's kind and whether an eess call handed it back), the spy
counts (`counts`) and `toBeInstanceOf` (`instanceOf`), and a `class`: `a` identity is the point, `b`
incidental, `c` objects the test made itself (`kind: "count"` for a memo asserted by a count, added by
hand from what `node trace/identity-static.mjs counts` lists; `equality` lists `===` and `Object.is` on
objects in assertions, which the run cannot see). A test that asserts on a spy on the console or on process.stdout or
stderr carries `output` (each assertion: matcher, `spy` target, `calls` then, `replaced` when the spy
ran a replacement) and `spies`; the scoreboard counts it replayed only when every such assertion is in
what its cases compare (finding 3250): every case's runner compares that stream, a replaced console
call was heard by its recorder, and the assertion is that nothing or something was written, which the
recorded output shows (a count of writes, or one write's arguments, only where its cases compare each
write: kernel, eess-crossvalidate rule and eess-ts rule cases, finding 3300, and the writes they
recorded add up to the spy's calls). An eess-ts rule case covers an output assertion only for a test
not under `outputNotAccounted`, whose runs were recorded and judged identical. Output the test caught
and asserted on without a spy matcher is `output` entries with `matcher: "captured"` (`assertion`,
`made`: `whole` for a stream's whole text or one eess call's, `part` for a write, a line or a piece;
finding 3251): covered only when `whole`, every case compares the spied streams, and a console spy's
calls were heard. `scalars` are the numbers and booleans a test that caught output asserted, for reading. The scoreboard counts a test of class `a` or `b` partly replayed, never replayed.
The core trace was run again for the registry entries and `$calls` (finding 3100) and merged with that
eess-ts trace, cut to the test files holding a test of `pure function (kernel)` or `pure function
(dialect)`, the cut that reproduces the earlier cases exactly.

The moved tests (finding 5208, 2026-12-05): the query recorder over the test files of the moved
tests, merged with `ts-query-merge.mjs <dir> ts --partial --moved=<tsv>` (a test the list names
gives cases whatever seam the inventory gives it); and `record/moved/*.test.ts`, scenarios through
stock eess-ts's public surface for a behaviour no test of eess's suite runs as a rule, recorded by
`CONFORMANCE_OUT=<dir> npx vitest run --config proto/conformance/record/moved.config.mjs` (cwd
`<EESS_ROOT>/packages/ts`) and `node record/merge.mjs <dir> <scratch cases dir>`, its file copied
to `cases/eess-ts/moved__<name>.json`. `record/moved/locale-order.test.ts` is recorded once per default
locale (`LANG=<locale> … locale-order`; its cases carry `env`) and copied to
`cases/eess-ts/moved__locale-order.<locale>.json`, the test file's path written as it is from this
repository's `proto/` (`../native/conformance/…`) where it was recorded from another checkout.

## Run cases (`eess-run-cases/1`)

The recorded runs of slices 2 to 4 (mermaid, gherkin, the eess-ts command line, crossval, the real projects) have their own schema: [`SCHEMA-runs.md`](SCHEMA-runs.md).

# Builder queries and element functions — schemas `eess-query-cases/1`, `eess-element-function-cases/1`

Two seams no rule-execution recorder sees, recorded by `record/ts-query-setup.mjs` (eess-ts,
eess-mermaid, eess-crossvalidate; eess-md, the kernel and eess-gherkin by `record/md-query-setup.mjs`):

- a **builder query**: the test asks a builder something without running it (a method that does not
  hand back a builder: `subjects()`, `examinedUnits()`, `describeRule()`, `assertionAdvice()`), hands
  a builder to a function (`diagnose([rule])`), or a builder step throws;
- an **element function**: the test hands a dialect function parsed elements (a ts-morph node or
  project: `edgesOf(sourceFile)`, `extractCallbacks(call)`; a parser's node: `fromDiagram(ast)`).

```
QUERY_PKG=<ts|mermaid|crossvalidate> QUERY_OUT=<dir> npx vitest run --config proto/conformance/record/ts-query.config.mjs [test files]   (cwd <EESS_ROOT>/packages/<p>)
node proto/conformance/record/ts-query-merge.mjs <dir> <p> [--partial]   (--partial: a recording of some test files; only their cases are replaced)
cases/queries/eess-<p>/<test file>.json            one file per test file ("/" written "__")
cases/element-functions/eess-<p>/<function>.json   one file per function (`{diskSet}.classify` written `diskSet.classify`)
cases/queries/eess-<p>.suite.json                  what the recording saw, both seams, per function
```

Only tests the inventory assigns to `builder query` or `element function (…)` give cases (for eess-ts
also a `pure function (dialect)` test's element call, finding 3400); for eess-md
also (`record/md-query-merge.mjs`) a `pure function (dialect)` test's call of an eess function it
hands a corpus, other arguments data (or a method of an object of functions such a call answered:
`citedPaths(c, mode).classify(p)`), which `trace/functions-merge.mjs` leaves out of the function
cases (`callsLeftToTheQueryRecorder`), and every query line of a `condition or predicate on elements`
test (`predicate.test(element)`, the element written whole; its `corpora` is empty). A file is
`{ schema, package, testFile | function, projects: { "<id>": Project }, cases: [Case] }`; a `Project`
is `eess-conformance/1`'s carried project, or, for an element's ts-morph project, `{ "kind": "disk",
"tsconfigPath" }` (it holds exactly that tracked tsconfig's files, unchanged) or `{ "kind": "morph",
"files": { path: text }, "tsconfigPath", "compilerOptions" (as a tsconfig says them), "memory" }`.

| field | meaning |
| --- | --- |
| `key`, `tests`, `calls` | 12 hex digits over the content; every test that made it (`{ file, test }`); how many calls it stands for. |
| `function` | The query (`subjects`), the function (`diagnose`, `edgesOf`), `{maker}.method` for a method of an object a function made, or the step that threw. |
| `builder`, `plan` | For a method: the receiver's class and recipe (`{ "chain": [Step] }`, the `Plan` of `eess-conformance/1`); `null` with `unrecorded` when the builder was made where the recorder does not reach. |
| `args` | The arguments as plan Values. A ts-morph node is `{ "$node": getKindName(), "file", "start", "end" (UTF-16, `getStart()` without leading trivia), "line", "name"? }`. |
| `output` / `threw` | The answer as a Value: nodes as above; an `ArchFunction` as `{ "$function": { "name", "line", "async", "exported" } }` (what its getters say); an `ArchCall` as `{ "$call": "CallExpression", "file", "start", "end", "line", "name", "object"?, "method" }` and an `ArchJsxElement` as `{ "$jsx": "JsxElement" \| "JsxSelfClosingElement", "file", "start", "end", "line", "name" }` (its node's kind and span, as a node's); another object with methods as its data plus `"$methods": [names]`; `{ "$undefined": true }`. `threw` is `{ "$error", "message" }`. |
| `projects` | A query's: the plan's projects (`eess-conformance/1`). |
| `morphProjects` | An element function's: the ids of the ts-morph projects its nodes come from (their files are the source text the nodes are located in). |
| `notData`, `outputNotData` | What in the input or the answer is not data. |
| `cwd` | The working directory of the reference run. |

**Replaying.** A query: stage the plan's projects as an `eess-conformance/1` case's, read the plan as
a rule, ask the native query of the same contract, compare with `output`. An element function: load
the node's project (on disk, or its files staged under `R` with a tsconfig listing exactly them), find
the node's file by path and the element by its span, call the native counterpart, compare. Absent,
`null` and `{ "$undefined": true }` are the same. Runners: `crates/<package>-native/tests/query_cases.rs`
and `element_function_cases.rs` (`QUERY_CASES`, `ELEMENT_CASES`, `CONFORMANCE_REPORT`); a judged case
that differs fails unless `known-differences.json` (`{ "cases": { "<function>#<key>": cause } }`) names it.

# The dialects' rule executions — schema `eess-dialect-rule-cases/1`

A case is one rule a test of eess-mermaid, eess-gherkin, eess-crossvalidate or the kernel (`core`) ran itself, recorded by
`record/dialect-rules-setup.mjs` (the recipe of `record/md-query-setup.mjs`, the trace transform):

- a **terminal** (`check`, `warn`, `violations`) the test called on a rule builder: the builder's
  making as a plan (`classes(diagram(…)).that()…`, `scenarios(features({…}))…`), the receipt the
  terminal judged (`evidencedViolations()`), what `applyFilters` kept, the value returned or the error
  thrown, and everything written to stdout and stderr during the call;
- a **call** of an exported function of the suite's own package handed an input eess made (a
  crossvalidate binding: `adrCitationsResolve(corpus(…), project(…), options)`): the call as a plan,
  its inputs by how eess made them, the answer and the output, as for a terminal.

```
RULES_PKG=<mermaid|gherkin|crossvalidate|core> RULES_OUT=<dir> npx vitest run --config proto/conformance/record/dialect-rules.config.mjs   (cwd <EESS_ROOT>/packages/<p>)
node proto/conformance/record/dialect-rules-merge.mjs <dir> <p>
cases/rules/eess-<p>/<test file>.json     one file per test file ("/" written "__")
cases/rules/eess-<p>.suite.json           what the recording saw: tests of the seam, named, not named and why
```

Only tests the inventory assigns to `rule execution` (for crossvalidate also `element function (…)`,
whose bindings are the same calls) give cases. A case names a test (`tests`) only when every eess call
the test made itself is one a case accounts for: a factory whose value a recorded rule reads, a
builder step or terminal (or `new` of a builder class the test wrote, `handWritten` in the plan), a
recorded call, reading the error a recorded call threw (finding 2300's rule); otherwise the test is under `notNaming` and the suite file's `notNamed`, with those calls. A
file is `{ schema, package, testFile, trees: { "<id>": Tree }, cases: [Case] }`.

| field | meaning |
| --- | --- |
| `key`, `tests`, `executions` | 12 hex digits over the content; the tests it names (`{ file, test }`); how many runs it stands for. |
| `kind`, `function`, `terminal`, `builder` | `terminal` or `call`; what the scoreboard names the case by (`<function>#<key>`): the terminal or the function. |
| `plan` | `{ "chain": [Step] }` (a Step as `eess-conformance/1`'s: `{ name, from, args }`, `from` the trace label `<package>:<module>`); a terminal's chain ends with the terminal and its arguments. An argument eess made is `{ "chain": [...] }`; a regex `{ regex, flags }`; `undefined` `{ "undefined": true }`; a function `{ "opaque": "function", "source" }`. |
| `notData`, `unrecorded`, `handWritten` | What in the plan is not data; a builder made where the recorder does not reach; a builder class the test wrote. |
| `trees` | Ids of the temporary folders the inputs name, carried in the file (`{ root, files: { path: text \| { base64 } }, dirs, links, truncated? }`), as they were before the run. |
| `evidence` | A terminal's receipt: `examined`, `sourceEmpty`, `declaredEmpty`, `deadGlob`, `undecided`. |
| `filtered` | A terminal's findings after `applyFilters`. |
| `returned` / `threw` | The answer in the tracer's tagged JSON: a receipt as `{ "$array": [violations], "props": { examined, … } }`; an error as `{ "$error", "message", "props": { "name", "violations" } }`. |
| `stdout`, `stderr` | Everything written during the call. |
| `stdoutWrites`, `stderrWrites` | Each write during the call, in order (a console call is one write; a stream write a console call made is not another). Not in the key; `writesVary: true` when runs of one key split their output differently (finding 3300). |
| `cwd`, `env` | The working directory; whether the run's output could be coloured (`stdoutTTY`, `FORCE_COLOR`, `NO_COLOR`, `GITHUB_ACTIONS`). |

**Replaying.** `crates/<package>-native/tests/rule_cases.rs` (`eess-kernel-native` for `core`, whose
cases are all built on a class or functions the test wrote and are declined by that reason), with what they share in
`crates/eess-gherkin-native/tests/rule_support/` (the mermaid and crossvalidate runners include it by
path): stage the trees under a scratch folder (every path under a carried folder moved below it), set
the working directory, build the rule from the plan on the native builder (`rules::Rule`,
`builder::ScenarioRule`) or call the native binding (`tests/binding_support`), and compare the answer,
stdout, stderr (each write too, where the case records them and `writesVary` is absent) and the
receipt's evidence. Compared as data: key order, a field absent, `undefined`,
`null` or `false`, and `3` against `3.0` are not differences. A case is judged or declined by a named
reason; a judged case that differs fails unless `known-differences.json` names it. `RULE_CASES`,
`EESS_ROOT`, `CONFORMANCE_REPORT`.


# The seam's requests and answers — schema `eess-plan/1`

What a host hands eess's native libraries and what it gets back (ADR-025 clauses 3, 5 and 14;
findings 4150, 4161, 4178), as a JSON Schema: [`eess-plan-1.schema.json`](eess-plan-1.schema.json).
A request is an envelope (`version`, `dialect`, `op`, `cwd`, `env`) around the request that dialect's
command line or `serve` link reads. How a rule's plan and its values are written, by whatever host, is
`plan` and `plan-value` there, which every plan recorded above is checked against; which steps and
arguments a plan takes stays the dialect's (`native/api/<dialect>.json`), pinned by the cases above. An answer is one of three shapes, told apart by one key:

```jsonc
{ "stdout": "…", "stderr": "…", "exit": 0 }   // judged: exactly what the command writes on each
                                               // stream (a serve operation: its answer line), and
                                               // its exit status; the host writes stderr on its own
{ "declined": "<reason>", "detail": "…" }      // a reason from the closed list in the schema
{ "fault": "panic" | "earlier-panic", "detail": "…", "at"?: "file:line:col" }
```

A library's `version()` names the plan formats it reads (`reads`); a request in any other is declined
`plan-version-not-read`, naming both. `eess-plan/0`, the spike's unversioned envelope, is not read. A
change to what a request means is a new version, in a new file beside this one; a change to an answer that
an older host would misread is a new form of that dialect's answers (below).
`handle-already-judging` (finding 5048) was added to the closed list of declines without one: it
answers a request that got no answer before (a host function that asked the handle judging it
waited for itself for ever), and no answer the library gave changed. `forked-process` (plan 0686, task 82) joined it
the same way: it answers in a process forked from one whose library threads or judging thread it does not have, where a
request could wait for ever.
The kernel's `rule` (`{"dialect": "eess", "op": "rule"}`) gained `context`, `host` and `plan.steps` without one
([plan 1075](../../work/plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)): three shapes of its request that no
host ever sent were answered before, their members read by nobody, and are refused now, each by name (`context: true`
of a plan with no steps, `steps` with no context asked, and a `host` of no known language). No answer a host was given
changed. The schema says "steps and context together" as far as it can (`eess-rule`'s two shapes); a plan of steps that
also says a fact of its own, which the schema cannot say for every fact, is the kernel's to refuse.
Replayed by `native/crates/eess-seam/tests/seam/plan_schema.rs`: every request the seam
judges there validates as `request`, every answer it gives as `answer`, a request it turns away for
its shape does not validate, and the schema's closed lists are the seam's own.

## The form a host reads

A package takes a range of the kernel, and the kernel its engine exactly, so a host runs on engines newer than
the one it was tested with. Each request therefore says which form of its dialect's answers the host reads
([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3,
[plan 1203](../../work/plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md)):
`answers`, a whole number from 1, counted for each dialect by itself. `version` says what the request is
written in, for the engine to read; `answers` says what is to come back, for the host to read.

- **Who says it:** the code that reads the answers, once in its package: a `NativeAsker` in Node, an `Asker` in
  Python. One writer in each language puts it in every request (`requestOf` in `packages/core/src/native-seam.ts`,
  `Asker.request` in `packages/core/python/src/eess/_engine.py`). A package that reads another dialect's answers
  itself says that form too, as eess-ts and eess-py do of the kernel's `derived`; the kernel never says one for
  a dialect. What the kernel asks for itself and hands a dialect as it came (`nativeKernelCall` and
  `nativeKernelDecided`, two findings of eess-ts's) goes by the kernel's number: a kernel that raises its own hands on
  what it did before, or that is a break of `/internal`.
- **What it speaks for:** everything between the engine and the rule's author. Where the kernel's code reads a dialect's
  answer (in Python every receipt; in Node those of eess-ts and eess-crossvalidate, and the whole `rule` answer of
  eess-mermaid and eess-gherkin), it reads it in the form that dialect named, so a kernel reads every form that a dialect on it may name.
- **When it is raised:** by the change that makes an engine send what a host of the older form would misread, in
  every host that reads the new form, with that package's floor on the kernel, so that no host is ahead of its
  engine. A member an older host passes over, and is right without, is no new form.
- **A request without it** is of a host released before it, and its form is 1.
- **Where the forms stand:** every dialect is at 1, which is what the engines write. No engine reads the number
  yet. What one is to do with it is
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s clauses 3 and 5.
- **It is no part of a rule.** A plan compared between two hosts, or with a recorded one, is `plan` alone, and no
  recorded answer names it.


# The YAML verdicts — schema `eess-yaml-verdicts/1`

What eess-md says of a line-1 `---` block from its YAML alone (`yamlRefusal`,
`packages/md/src/model/prose.ts`), recorded from the `yaml` package eess-md reads it with:
`cases/yaml/verdicts.json`, recorded by `record/yaml-verdicts.mjs` (the package of `eess-main`,
which must be 2.9.0, the version the port follows).

```jsonc
{ "schema": "eess-yaml-verdicts/1", "package": "yaml 2.9.0",
  "cases": [{ "block": "a: 1\na: 2", "refusal": "its YAML does not parse (DUPLICATE_KEY at line 3)" }] }
```

`refusal` is `its YAML does not parse (<code> at line <n>)` (the package's first error, its line
counted in the document with the block's `---` at line 1), `it is not a YAML mapping`, `it holds no
key`, or `null` for a block that is front matter. The blocks reach the paths of the port
(`crates/eess-md-native/src/yaml/`, finding 4693) that eess's documents do not (finding 5115).
Replayed by `crates/eess-md-native/tests/yaml_verdicts.rs` through `front_matter::yaml_refusal`.

# The Mermaid verdicts — schema `eess-mermaid-verdicts/1`

What eess-mermaid's outcome table makes of what Mermaid threw on a block (finding 5956, E25):
`cases/mermaid-verdicts/verdicts.json`, recorded by `record/mermaid-verdicts.mjs` from stock
8595143's own `verdictFor` and `blockLine` (`packages/mermaid/dist/mermaid-js/create-mermaid-parser.js`
of `eess-main`, run from a copy whose two relative imports are made absolute and which exports the
two; neither is exported). Each case is one block and one fact, as eess-mermaid's worker posts it:

```jsonc
{ "schema": "eess-mermaid-verdicts/1", "eess": "<stock commit>", "mermaid": "11.17.2",
  "cases": [{ "key": "<12 hex digits over text, fact and index>", "origin": "real" | "real, eess-main" | "written",
    "text": "flowchart TD\n  C --> --> D",
    "fact": { "shape", "locFirstLine", "hashLine", "langiumLines", "yamlLine", "yamlText", "message" },
    "index": 3,
    "verdict": { "outcome": "invalid", "message": "…", "line": 2, "remedy": "…" },  // or
    "threw": { "name": "MermaidParserFailure", "message": "…", "remedy": "…", "blockIndex": 3 },
    "blockLine": { "line": 2, "reported": 2 } }] }
```

`real` facts are what stock's worker (with `eess-main`'s `mermaid`) posted for blocks the recorder
names (stock's outcome table, canaries and line canaries, each shape) and for every ```` ```mermaid ````
block of `eess-main`'s Markdown; `written` ones are each shape with each line it can carry (none, 0,
past the block, a fraction, a negative) and YAML given as the frontmatter or not, over blocks of
every preamble reason. Replayed by `crates/eess-mermaid-native/tests/mermaid_verdicts.rs` through
`verdict::verdict_for`, `verdict::block_line` and the seam's answer, `verdict::verdicts_answer`.

# What a dialect's builder says of a rule — schema `eess-dialect-describe/1`

What eess-mermaid's `classes()` and eess-gherkin's `scenarios()` builders say of a rule as declared
(`describeRule()`, finding 6053): `cases/dialect-describe/describe.json`, recorded by
`record/dialect-describe.mjs` from stock 8595143's built packages. Each case is the calls after the
entry point, each `[name, ...args]`, an argument a text, a pattern `{ regex, flags }`, an object
literal `{ object }`, or a function the adopter wrote, `{ predicate: <description> }` (`test`) or
`{ condition: <description> }` (`evaluate`):

```jsonc
{ "schema": "eess-dialect-describe/1", "eess": { "commit": "<stock commit>", "clean": true },
  "cases": [{ "label": "eess-mermaid extend", "dialect": "eess-mermaid" | "eess-gherkin",
    "steps": [["that"], ["haveStereotype", "service"], ["should"], ["extend", "BaseService"]],
    "answer": { "keys": ["rule", "id", "because", "suggestion", "docs", "imperative"],
                "value": { "rule": "that have stereotype <<service>> should extend BaseService" } } }] }
```

`keys` are the answer's own, an `undefined` member among them; `value` is it as JSON writes it (or
`threw`, `{ name, message }`). `record/dialect-describe.mjs --replay <tree>` makes every case again
of another tree's built packages; `crates/eess-mermaid-native/tests/describe_cases.rs` and
`crates/eess-gherkin-native/tests/describe_cases.rs` write each case's steps into a plan as the
host's recorder does and compare `value` with the seam's answer (`plan::describe_answer`).

# Calls only a host can make again — schema `eess-host-cases/1`

Some calls of eess-ts's own tests take the caller's own functions or objects (a rule object written
by hand, a diff filter, a workspace changed in memory), which no data case can carry. Each is a
named scenario in `record/ts-host-scenarios.mjs`, made as the test makes it, of a built eess-ts
package; `record/ts-host-cases.mjs` records stock eess's answer into `cases/host/eess-ts.json`:

```json
{ "schema": "eess-host-cases/1", "package": "eess-ts", "commit": "<eess commit>",
  "scenarios": "record/ts-host-scenarios.mjs",
  "cases": [{ "key": "<scenario>", "answer": { "value"?: …, "stderr": "…", "threw"?: { "name", "message" } } }] }
```

`<EESS>` stands for the clone's folder; each scenario runs in `<eess>/packages/ts`, as the tests do.
`replay/ts-host-cases.mjs <eess-ts package> [<eess clone>]` makes every scenario again of the native
package (its library named by `EESS_BINDING_PATH`) and compares each answer whole; a difference
listed in `cases/host/known-differences.json` (by `<file>#<key>`, with its finding and cause) is
counted apart. The same runner replays, through the host's TypeScript checker, the
`eess-ts-elements` and `diagnose()` query cases whose recipe reads a type. The Rust runners
(`conformance.rs`, `element_cases.rs`, `query_cases.rs`) judge those too, with
`replay/ts-checker.mjs` as the host's checker over stock's ts-morph project of the case's tsconfig
(finding 5806): every eess-ts user has one, so none is declined `needs the type checker`.

`replay/ts-findings.mjs --fixed` has no recorded answer: it runs stock eess's own command beside this tree's
over a hundred whole files, and compares every finding of `comment()` and `call()` and every baseline
entry's identity (bug 1151). `replay/ts-findings.files.json` holds the files by their text: those written
for a fault it has found, and installed ones by a hash, renewed with `--renew` when a dependency moves.
What this tree answers otherwise on purpose is under `decided` there, by file ("Decided answers").

eess-md's are `cases/host/eess-md.json` (findings 4991, 4992, 4993): the scenarios of
`record/md-host-scenarios.mjs` (a caller's `normalize`, a preset's writes), recorded by
`record/md-host-cases.mjs` from stock eess-md, each run in `/` with stdout not a terminal. Its
answer is `{ value?, stderrWrites, threw?, handed }`: `stderrWrites` each write on stderr, `handed`
the values the caller's function was handed, each once, sorted. A scenario whose input is data
also records `input`: `{ preset, root, files, options }` (a preset over a text corpus) or
`{ condition, root, files, path, title, answers }` (`agreeWithPath`, `answers` what `normalize`
returned for each value as a host hands it, tagged as `host.rs` names it).
`replay/md-host-cases.mjs <eess-md package> [<eess clone>]` makes every scenario again of the native
package through its host; `crates/eess-md-native/tests/host_cases.rs` makes every case with an
`input` again natively, with no host (its own for `answers`), and compares each answer whole.

# Rule cases as a user runs them — schema `eess-rule-file-cases/1`

The `cases/eess-ts/` rule cases replay a plan against the engine directly. An eess-ts user runs a
rule otherwise: a rule file, `eess-ts check`, TypeScript's checker in the process. So each selected
case (a plan, every project on disk, a working directory that exists: the 1,328 cases
`proto/binding-spike/bench/ts-cases.mjs` judges) is written as a rule file
(`record/ts-rule-files-lib.mjs`: `export default [ <the chain> ]`, each step's function imported from
its entry point, or, where the entry does not export it (a function a preset uses inside, a subpath the
package does not export), from the one built file that does; a function value written as its
recorded text) and judged by stock eess-ts's own
command line, `eess-ts check <RULES>/case.rules.mjs --format json`, in the case's working directory;
`record/ts-rule-files.mjs` records the answers (finding 5500):

```json
{ "schema": "eess-rule-file-cases/1", "dialect": "eess-ts", "source": "cases/eess-ts/<file>.json",
  "eess": { "commit", "clean" }, "node": "<version>",
  "command": ["eess-ts", "check", "<RULES>/case.rules.mjs", "--format", "json"],
  "cases": [{ "key": "<the source case's key>", "rulesFile": "<the rule file's text>",
              "answer": { "exit", "stdout", "stderr" }, "testFindings": "same" | "different" | "no report" }],
  "notCarried": [{ "key", "why" }] }
```

- `cases/ts-rule-files/<file>.json`, one file per `cases/eess-ts/<file>.json`; a case is named
  `<file>.json#<key>`, the key of the source case, whose `cwd` (and `env`, when it has one) the run
  takes.
- `rulesFile` is written with `<EESS>` for the eess tree's folder; a run writes it with the tree's
  real folder, in a folder of its own whose `node_modules` is the judging tree's (so it imports that
  tree's eess-ts). In `answer`, the rule files' folder is `<RULES>` (absolute or relative to the
  working directory), the eess tree's folder `<EESS>`, and timings (`"ms"`) are blanked.
- `testFindings` says whether the report's findings (the fourteen fields) equal the source case's
  `findings`: for reading only, never compared. A rule file differs from the test's call where the
  test's function names a value the test defined (`SRC_PREFIX`): stock then reports the rule file as
  not evaluated, and that is the recorded answer.
- `notCarried`: a plan a rule file cannot carry (a builder class the test wrote, a value that is an
  instance, a function whose text was cut), by its reason; neither recorded nor replayed.
- `cases/ts-rule-files/written__<name>.json`: rule files written by hand where no eess-ts test
  holds the rule (`record/ts-rule-files-written.mjs`, its `source`; the structural conditions handed
  to a `functions()` rule, finding 5561, and by `satisfy` to every builder family, finding 5605),
  recorded from stock the same way; each case carries its
  own `cwd` (with `<EESS>`), and the replay reads them with the rest.
- `replay/ts-rule-files.mjs <native eess tree> [<eess clone>]` runs every rule file through the
  native tree's `eess-ts check` (its host, its checker, the library `EESS_BINDING_PATH` names) over
  the same eess clone and compares exit code, stdout and stderr whole, once `replay/looked.mjs` has taken
  out of the native report what no oracle of these answers said, recorded or decided: how much each rule
  looked at ([plan 1285](../../work/plans/completed/1285-a-run-says-how-much-each-rule-looked-at.md)). A case is identical,
  declined (by the reason of `eess-native declined …`), known (listed in
  `cases/ts-rule-files/known-differences.json` by `<file>.json#<key>`, with its `finding` and
  `cause`), or different; any declined or different case fails the replay. Before it runs a case,
  the replay fails, naming each, where a rule-file case (or a case not carried) names a key its
  source no longer holds, or a selected source case is named by none (finding 5837): the eess-ts
  suite was recorded again, and `cases/ts-rule-files/` must be too.

## Retired by removed API (`eess-removed-api/1`)

`cases/removed-api.json` (written by `record/removed-api.mjs`, finding 6072) lists the recorded
cases whose rule uses eess-ts API the native release removed: the ten builder aliases (`aliases`,
each with the form to write instead) and `fromArrowVariableDeclaration` (`functions`). Under
`eess-ts` and `ts-rule-files`, cases by `<file>#<key>`; under `ts-projects`, rule ids of the run
cases' rule files (the adopter's too). A replay counts each as retired by its `reason` and does not
judge it (`conformance.rs`, `replay/ts-rule-files.mjs`, `replay/runs.rs`); the recorded answers
stay as recorded. A retired eess-ts case whose tests test something else than the alias names its
`replacedBy`: the same plan with each alias written as its current form, recorded from stock as a
rule file into `cases/ts-rule-files/written__current-forms.json` (each case's `from` names the
retired cases, its `cwd` and `env` theirs).

# Decided answers — `decided.json` (finding 6127)

Every expected answer a runner compares names its oracle:

- **stock 8595143**: the recorded case, eess's own answer, never edited and never recorded again
  from native;
- **an outside tool at a version** (the `yaml` package, `graphql`'s `buildSchema`, picomatch 4.0.4,
  TypeScript's checker), named by its case file;
- **an eess record that decided a change** (`decided.json`): where the native release answers
  otherwise than stock on purpose (a stock bug fixed, a renamed error, a refusal by name), the new
  answer is pinned beside the stock case, with the record that decided it.

A version answer (`--version`) means the package's own version: where a recorded stdout is exactly
stock's version of the package, the host replay (`replay/mermaid-cli-tests.mjs`) compares it as
`<VERSION>`, and the tree's stdout as `<VERSION>` only where it is exactly the tree's own
`packages/<pkg>/package.json` version; the Rust command lines answer as stock 8595143 with its
version (their `const VERSION`), so `replay/runs.rs` compares it as recorded.

How much a rule looked at ([plan 1285](../../work/plans/completed/1285-a-run-says-how-much-each-rule-looked-at.md)) is in no
answer of an oracle's, for none said it. Each replay that compares a whole receipt or a whole report takes it out of the native answer first,
and nothing else: `replay/looked.mjs` out of a report, for the rule files and for eess-mermaid's command; `replay/runs.rs` and
eess-gherkin-native's `tests/rule_support/answer.rs` out of a receipt, of each dialect. What it says is held by the dialects' own tests. The engine's own
answers have it, and are written again: `native/ci/smoke-expected.json`, and `host-callback.json` of `eess-seam`'s tests.

`known-differences.json` holds only the limits of the replay: a decline, a recording artefact, an
open gap, each with its record. It holds no intended change, and an entry it shares with
`decided.json` fails the runner.

## Layout

```
cases/<dir>/known-differences.json   the limits of the replay, by key, with the cause
cases/<dir>/decided.json             the intended changes, keyed as the list beside it keys them
replay/ts-findings.files.json        `decided`: the same, by listed file; the answer is every finding
                                     and identity only one side has, by whose it is (`<this file>` its name)
```

`decided.json` mirrors its list's sections: `cases` (and `outputs`, `corpora`), `suites.<suite>`,
`files.<case file>`, or the top level for a list keyed there (`ts-rule-files`). The host list is
keyed at its top and judged by three replays, so its answers are sectioned by replay
(`replay/ts-host-cases.mjs`, `replay/md-host-cases.mjs`, `host_cases`). An adopter's local list
(`.harness-data/slices/adopter-cases/`) has its `decided.json` beside it, never in git. A crate's
own pool keeps its pins the same way (`eess-kernel-native/tests/eess_pool/decided.json`, section
`filters`, by scenario index: the whole answer, `kept`, `stderr`, `suppressions` and `same`,
finding 6128; `picomatch_pool/decided.json`, sections `pools.cases` and `pools.mutants.json`, by
`<glob> (dot <dot>)`: each path the kernel answers otherwise than picomatch, with its answer, in the
pool's order, finding 6129).

```jsonc
{
  "about": "…",
  "cases": {
    "<key>": {
      "record": "finding 6086",   // the record that decided the change: `finding NNNN`, a record of the lab,
                                  // or `bug NNNN`, a bug record of this repository (work/bugs,
                                  // work/bugs/fixed)
      "cause": "…",               // the known entry's cause, as it was
      "answer": <native's answer, as the runner compares it>
      // or "answers": [ … ] when the runner compares the key more than once, in its order
    }
  }
}
```

A pinned answer of the host replay may name the folder of the `typescript` the tree's eess-ts
resolves as `<EESS-TS-TYPESCRIPT>`; the replay fills it in before it compares, and compares native's
answer whole with the filled pin (`replay/decided.mjs`'s `expand`): native's answer is never
normalised.

The answer is what the runner compares with stock's, in the runner's own normal form: for a run
case (`runs.rs`) the fields it read (`exit`, `stdout`, `stderr`, `answer`, `file`; for `rules` each
rule's `count` and `sha256`, as the recording keeps them), for a gate run `exit`, `stdout`, `stderr`;
for a rule case its findings (and `examined`, `identities`, `keys`), for a function case the
canonical value, for a rule-file case `exit`, `stdout`, `stderr`; for a dialect rule case the native
side of each field that differs; for an eess-md corpus (`corpora`) the stock bugs its recorded call
meets.

## Replaying

A comparison of a decided key passes when it differs from stock and native's answer equals the
pinned one as JSON text does: the same values, each object's keys in the same order (finding 6128;
serde_json's `==` ignores key order, so `replay/decided.rs` compares in order, as
`replay/decided.mjs` compares `JSON.stringify`). The runner fails a decided entry that:

- has no record (`record` missing, not `finding NNNN` or `bug NNNN`, or naming no record);
- equals stock's answer (native answers as stock did: the pin is no change);
- no longer matches native's answer (`DECIDED ANSWER CHANGED`, naming the record and the first
  difference);
- is not judged, or, on a complete run, names no comparison the runner makes (no longer used).

Each runner prints its comparisons as identical, decided (per record), known, and not judged
(`replay/known.rs`, `replay/decided.rs`, `replay/decided.mjs`; `runs.rs` and `gates.rs` in their
summary line).

Both answers are compared with the eess clone the runner reads (`EESS_ROOT`) written `<EESS>`, so a
pin that names a file of the clone holds wherever the clone is; a run case's texts are compared the
same way (`runs.rs`; its hashed and JSON answers stay as recorded). A record is read from the lab's
`work/findings` above the cases, or, where the cases were moved out of the lab (into eess's
`native/conformance`), from `lab-records.json` beside them: each lab record's number and state at
the commit they were moved from (finding 6131). Every runner also reads a `bug NNNN` from this
repository's `work/bugs` or `work/bugs/fixed` above the cases: the JavaScript replays
(`replay/decided.mjs`) since bug 0725, the Rust runners (`replay/decided.rs`) since bug 0811.

## Changing a decided answer

A pinned answer may be produced from native only in the change that makes the engine change,
under the record that decides it: its entry is edited there, and the diff of `decided.json` shows
that record's effect, comparison by comparison. Recording the pins again from native is refused:
`decide.mjs` pins only a comparison a known list holds as intended (its cause says `intended` or
`fixed in the native release`, and its first record is one of the deciding records it lists), and
refuses a key already pinned. A run with `DECIDE_FROM_NATIVE=<file>` writes native's answer to every
differing comparison a known list holds; `node proto/conformance/decide.mjs <file>` then moves the
intended ones into `decided.json`.

# Python validity — schema `eess-py-parse/1`

`cases/py-parse/<set>/` (plan 0686): the Python sources (`inputs/**/*.py`) and CPython's answer for
each (`cases.json`), recorded by `record/py/parse.py` with each interpreter it is given:
`ast.parse` on the source's bytes, then `compile` of what it parses, each file in its own process. The oracle is CPython at the
versions `pythons` names (`major.minor`: the full version). A case is the input's `file`, the
`bytes` and `sha256` it was recorded on (a runner refuses an input that changed since), or its `source` itself, where a set
holds its sources in the cases and has no `inputs` beside them (`cpython`), and its
`answers` by `major.minor`: `{ "valid": true }`, with `compiled`, the error of a source that parses
and does not compile, where CPython's symbol table or compiler refuses it (bug 0694); a syntax error, `{ "error", "message", "lineno",
"offset", "end_lineno", "end_offset" }` as CPython's exception gives them (`error` its class, the
column 1-based and in characters; an error of the source as a whole has no place, or line 0);
`{ "error": "UnicodeDecodeError", "message" }`, a format spec's text the decoder refuses, which the
parser lets by with no place, `UnicodeEncodeError`, a docstring with a surrogate, from 3.13, or `SystemError`, a fault of 3.12's own
compiler; or `{ "error": "MemoryError", "message" }`, CPython's "too
complex to parse", or `{ "error": "RecursionError", "message" }`, a tree too deep for CPython to
build, each of which eess-py declines as `nested-too-deeply`. An answer to a source with a coding
cookie also holds its `codec`, by the name Python's registry gives it, or the cookie's where it has
none: a codec other than UTF-8 and ASCII is one eess-py declines (`encoding`; plan 0686, decision 3)
whatever CPython answers, as it declines bytes that are not UTF-8 (`not-utf-8`), and the runner
applies that. `known-differences.json` beside it names by `<file> · <major.minor>` each answer
eess-py-native is known to give otherwise, as `{ "cause", "cpython", "engine" }`: why, and both
answers as the runner compares them (`{ "valid": true }`, `{ "declined" }` or `{ "refused" }`, the
last with what the set compares of an error). A listed answer that agrees fails, so the list only
shrinks, and one that either side now gives otherwise fails, so no second difference hides behind a
listed cause.

The sets, each replayed by `crates/eess-py-native/tests/parse_cases.rs`: `nesting` (task 4;
`record/py/nesting_inputs.py` writes its inputs), how deeply a source may nest; `forms` (task 5),
the forms Ruff's parser accepts and CPython refuses (lab finding 4127), with valid forms beside them;
`chains` (bug 0688; `record/py/chain_inputs.py` writes its inputs), the chains the parser builds in a
loop, whose links count toward the depth guard; `escapes` (task 6), the escapes of a string CPython
refuses, a `\N{…}` that names no character of the version's Unicode among them, and where it reports
each; `encodings` (task 8; `record/py/encoding_inputs.py` writes its inputs, which are bytes), what a
source says its bytes are in: each spelling of UTF-8 and of ASCII, where a cookie is one, a byte-order
mark and a cookie together, a NUL byte, and bytes that are not UTF-8; `ruff` (tasks 9 and 10;
`record/py/ruff_inputs.py` copies its inputs, with Ruff's licence beside them), the sources Ruff's own
parser is tested on, valid and not, at the commit the vendored crates are from; `grammar` (task 7;
`record/py/grammar_inputs.py` writes its inputs), the forms one version has and another does not, tabs
and spaces, a bracket never closed, a character no token starts with, a number and what stands right
after it, and names of characters newer than a version's Unicode, each with valid forms beside it; `compile` (task 7;
`record/py/compile_inputs.py` writes its inputs), what CPython parses and its compiler refuses, each beside its
nearest form that runs (`<name>.py`, `<name>-ok.py`); `cpython` (task 7;
`record/py/cpython_sources.py` takes its sources), what 33 test files of CPython 3.15.0 give to its grammar
and its compiler, valid and not, named by the file and line it stands at, with CPython's licence beside them. The other sets compare
a syntax error by its message, line and column; `ruff` and `cpython` by its line, as the errors there are
often the parser's, in its own words (bug 0860).

# Python character names — schema `eess-py-names/1`

`cases/py-names/cases.json`, recorded by `record/py/tables.py` (plan 0686, task 6): for each version,
its Unicode (`unicode`), how many of the `asked` names a string's `\N{…}` reads (`read`) and the
SHA-256 of their list, a line each. `codecs` holds the same of the names Python's `encodings.aliases` has
for its UTF-8 and its ASCII codec (task 8), sorted, each with its codec. `in_a_name`, `first_in_a_name` and `printed` hold the
same of its characters (task 7): those a name may hold, those it may begin with, and those CPython prints as they are, where it names
another by its number. The names asked are every one the newest interpreter's
`unicodedata` gives a code point, in order, then every alias of the vendored `NameAliases.txt`, in the
file's order. The same recorder writes `crates/eess-py-native/src/tables.rs`, which holds only what
each version reads and the one before it does not, and `--check` says whether both are what it would
write; the crate's unit tests hold the table to the recorded lists.

# Python facts — schema `eess-py-facts/1`

`cases/py-facts/<set>/` (plan 0686, tasks 11 to 16): Python modules (`inputs/*.py`) and their facts
(`cases.json`), recorded by `record/py/facts.py` with each interpreter it is given, each file in its
own process. A case is the input's `file`, the `bytes` and `sha256` it was recorded on, and its
`answers` by `major.minor`: for a version that cannot parse the source (a `lazy` import before
3.15), its syntax error as `{ "error", "message", "lineno", "offset" }`; otherwise the lists
`eess_py_native::facts::Facts` serialises to:

- `imports`: `line`, `kind`, `module`, `level`, `name`, `asname`, `lazy` (PEP 810, Python 3.15),
  `eager` (made at once even of a module `__lazy_modules__` lists: in a function, a class's body, under a handler
  or the `finally` of a `try`, and a `*` import), and the contexts `type_checking`, `try_import_error`, `function`;
- `defs`: `line`, `name`, `qualname`, `in_class`, `decorators`, `decorator_names` (each
  decorator's dotted name once its calls are taken off, as `line`, `col` and `parts`, where its
  reference is; null for one that names nothing), `first_line` (its first decorator's, else `line`),
  `type_params`, `kind`, and a class's `bases` and `base_names` (each base's dotted name, as a decorator's, that of `Repository[Order]` being `Repository`) or a function's `async`, `params` and `returns`;
- `type_aliases`: `line`, `col`, `name`, `type_params`, `value`, each `type` statement (a type
  parameter is `name`, `kind`, `bound`, `default`);
- `variables`: `line`, `col`, `name`, `qualname`, `annotation`, `has_value`, `in_class`, `class` (the class whose field it
  is, by its index in `defs`), `made_by` (the dotted name its value is a call of, as a decorator's), `annotated` (a statement of its
  scope annotates the name) and `first` (no assignment above it in its scope is of the name), each name an
  `=` or an annotated assignment binds at module level or in a class's scope (a class inside a
  function too); a target in parentheses (`(x): int = 1`) has no annotation, as CPython keeps none;
- `calls`: `line`, `col`, `callee`, `parts` (the callee's names when it is a dotted name), `text` (its
  argument, where it is given one text by its place and nothing else), `arguments` (plan 1069: what it is given, in the order written,
  each with the `name` it is given by, as CPython's `keyword.arg` reads it, or null; its `kind`, `positional`, `keyword`, `var-positional`
  for `*rest` or `var-keyword` for `**more`; and its `value` as written, without the stars, a generator given alone with the call's
  own brackets, where CPython places it; empty for a decorator that is a name alone), `as_import` and `as_import_module` (what it imports by the name
  it is given, read as `__import__(name, globals, locals, fromlist, level)` and as `importlib.import_module(name, package)`, each only
  where the name is a text written out that is a module's name: the module, where the call writes all that Python reads it from, with no
  `level` or a `level` of `0`, an absolute name, or a relative name and its package as a text, resolved as `importlib.util.resolve_name`
  does; `{ "module", "names" }` where `__import__` is given a `fromlist` that is a list or a tuple of names, each of which is taken of
  the module as `from module import name` takes it; `{ "module", "names": null }` where `__import__` is given a name with no dot and a
  `fromlist` that is anything else, for the call returns that module whatever the list holds, and what it takes of it is not written;
  `false` where it does not write it: a `level` that is no literal `0`, a relative name
  whose package is no text, such a `fromlist` with a dotted name, a `*` among what it is given, a parameter given twice,
  one it has not), `decorator: true` for one that Python makes of a decorator
  that is a name alone, and its resolution, in source order;
- `references`: `line`, `col`, `name`, `parts`, and its resolution, each name or dotted name loaded,
  taken whole, and each augmented assignment's target (`os.environ |= …` reads `os.environ`), in
  source order; a call's or a reference's resolution (task 19, spike 0693) is the `scope` it is in
  (a path, `top/outer/inner`), how CPython's compiled code looks its first name up (`lookup`:
  `fast`, `cell`, `free`, `global`, `name`, `class_or_global`, `class_or_free`; null where the
  compiler never evaluates it, as an annotation in a function's body, and for a callee that is no
  dotted name), what binds that name (`bound`: `import`, `local`, or `none` when no scope binds it,
  a `*` import's decline among them), what its dotted name names (`qualified`: the import's origin
  and the rest when an import binds the name it reads, whatever else binds it; the name as written
  when no scope binds it; null for a local alone), why it is not resolved (`declined`:
  `star-import`, `relative-import`, `imported-twice`), and the imports that bind it (`imports`,
  their indices in `imports`, a relative one's and each of a name imported twice among them); and, where there is
  one, what assignments give the name it reads (task 39): `aliases`, the indices in `references` of the names
  assigned to it (`get = os.getenv`, a pair taken apart, a `:=`), and `opaque: true` where what no name says is (a
  call's answer, an item, a `for`'s, a `with`'s), and `value: true` where what gives it is a value that no one name says
(tasks 40 and 41): what makes it `opaque`, a tuple, what is added to it, a parameter's. `aliases` beside `references` lists the same of the module's own
  names, `{ "name", "reference" }`, which another module may import, and `imported` the imports that give it one,
  `{ "name", "import" }`: in its own code, not a class's, or under `global`; and `values` lists its own names that are
  given such a value. `held` (bug 1009) lists, by their indices in `calls`, the calls whose value assignments give the name
  there, where every assignment that gives it what no name says is a call whose callee's last name is `import_module` or `__import__`
  (left out where there is none, or where another call's value, a tuple or a parameter's is given it too); `held` beside `references`
  lists the same of the module's own names, `{ "name", "call" }`, left out where there is none. Which function the callee is is no
  fact: it is asked where the name is read. Of a name that a class's body or a function gives (bug 1233), left out where there is none:
  `own_defs`, the indices in `defs` of the `class` and `def` statements of that body whose name it may be (in a class's body, those that
  have ended by then), and `in_its_class: true` where a statement directly in the class's body has bound it by then, so that it is the
  class's and nothing around it is read;
- `handlers`: `line`, `col`, `type`, `name`, `star`, `catches` (each type named, as `line`, `col` and a dotted name's
  parts, or null), `body`, `within` (the qualname of the function or the class it is in, or null), `raises`, `calls` and `uses`
  (what it does as it runs: a `raise` or an `assert`, a call, a read of the exception by the name after `as`; what a
  function defined in it does, it does later), each `except` clause in source order;
- `all`: `line`, `op`, `names`, each change of `__all__`; `lazy_modules`, the same of `__lazy_modules__`, whose
  names may be a set's too; `pytest_plugins` (bug 0775), the same of `pytest_plugins`, whose names may be one text's,
  parted at its commas as pytest parts it, left out where there is none;
- `comments`: `line`, `kind`, `text`;
- `scopes`: the module's scope (`kind`, `name`, `line`, `symbols`, `children`), each symbol its
  `name` and the `symtable.Symbol` answers true of it (`parameter`, `imported`, `assigned`,
  `referenced`, `local`, `global`, `declared_global`, `nonlocal`, `free`), names in order, scopes in
  source order: module, class and function scopes, lambdas and generator expressions among the
  functions, and a comprehension CPython does not inline (one in a scope that sees a class's
  names), its names a class's private names mangled as `symtable` holds them (tasks 17 to 19).

**What is CPython's answer**, asked of it: text (`ast.get_source_segment`), a line (`lineno`; an
import's, its name's `alias.lineno`) and a column (`col_offset`, bytes of UTF-8), a definition's
qualname (the compiled code's `co_qualname`, compiled, never run) and `in_class` (`symtable` puts it
in a class's scope), whether a scope annotates a name (`symtable`), a `type: ignore` comment that begins so (`type_ignores`), `lazy` (`is_lazy`), `eager` on 3.15 (the import's own
instruction says `+ eager`, read with `dis`; before 3.15, and in code the compiler removed, eess-py's classification), a scope's symbols and how each
resolves (`symtable`), how each name a call or a reference starts with is looked up (`lookup`: the
compiled code's instruction at the name's line and column, read with `dis`, never run, the
innermost code's where two codes hold one there; a second local a fused instruction loads, on its
line, is a plain local: of the code of the scope the name is written in, or for an annotation's
name of one of the compiler's own scopes), a SyntaxError the compiler raises
after parsing (each version's answer), the names in code the compiler removed (`removed`, each the
`[line, col]` of its call or reference: no instruction there, in no annotation, in one the compiler
folded (never under `from __future__ import annotations`), or in an annotation whose statement
compiled nothing; their lookup is not compared, as eess-py-native does not model what the compiler
removes, and their binding is: the recorder's, for removed code, read by the comprehensions and type
parameters around them as the code would read them), a definition's qualname there from where it is
written (PEP 3155), the lines whose type comment CPython's parser cannot read
(`type_ignores_unknown`: whether their comment is `type: ignore` is not compared, every other
line's is), and a source its encoding cookie names an unknown codec for, cannot decode, or holding a
NUL byte, read as CPython's refusal; `__debug__` is a constant, never looked up, and a byte-order mark and a lone carriage return read as
CPython reads them.

**What is eess-py's classification** of CPython's tree, which the recorder writes as eess-py-native
does, so the cases check that the two agree, not that the classification is right: the import
contexts; the projection of `symtable` to the scopes of the code as written (the compiler's
annotation and type-parameter scopes and the comprehensions it inlines folded into the scope around
them, the names it makes, `.0`, `.format`, `__class__`, `__classdict__`, left out); the path of the
scope a name is read in; which names are references and which assignments are variables; a variable's qualname
and whether it is a class field (`symtable` is asked only whether the class declares it global); a
handler's body shape (a constant `return` as CPython's compiler folds one: a literal, a signed
number, a tuple of constants), what it does and what it is in; what gives a name a value; that an augmented assignment reads its target; a resolution's last step, which scope's binding a
lookup reads (a `free` one: the nearest function around that binds the name, a scope of the
compiler's own among them; a class's names: the class, then, until a statement directly in
its body has bound the name, the scope it falls back to, whose answer is read unless it is a local) and what that binding is (an import's origin, an import under
`global` or `nonlocal` binding the scope it names, a local, none), and its declines; the kinds of change of `__all__` (`other` for
one eess-py does not read); and which other comments silence a type checker, and the `eess-exclude` comments.

`known-differences.json` beside it names by `<file> · <major.minor>` each answer eess-py-native is
known to give otherwise, with its cause. The set `facts`, replayed by
`crates/eess-py-native/tests/facts_cases.rs`, reaches each kind of fact, context, change and
comment, which the runner checks.

# Python import resolution — schema `eess-py-resolve/1`

`cases/py-resolve/cases.json`, recorded by `record/py/resolve.py` (plan 0686, tasks 24 to 26;
[ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clauses 3 and 4), on
each CPython eess-py claims: which module each import of the fixture's files names, as importlib's
finders find it without running anything. The fixture is `cases/py-resolve/fixture`: `tree/root_a`
and `tree/root_b` are the roots, `tree/site`, `tree/site2` and `tree/root_a/vendored` (an entry inside
a root) the `sys.path`, and `files.json` the files
whose imports are resolved. Each version's answer holds its `environment` (`builtin_module_names`,
`frozen_module_names`, `frozen_package_names`, `stdlib_module_names`, `extension_suffixes`), so
the cases replay with no interpreter, and its `imports`, by file, in source order: `line`, `level`,
`import` (the module as written), `name` (`x` of `from m import x`, or null), `module` (absolute,
null past the top-level package), `found` (`builtin`, `frozen`, `file` with its `path`, `package`
and, for a top-level module, its `entry` (`root` or `path`) and `index`; `namespace` with its
`portions`; `stdlib`; `not-found`), `origin` (`project`, `stdlib`, `third-party`; null for a
module not found, and for a namespace package whose folders are not all one's) and `submodule` (for `from m import x`, `m.x` when it is a submodule, resolved
the same way; null when `x` is an attribute). Paths are relative to the tree, as CPython gives
them: a symlink's own name, not where it points.

**What is CPython's answer**, asked of it: the built-in and frozen importers' and
`PathFinder._get_spec`'s spec for each module (its origin, its loader, its submodule locations),
and the interpreter's names and suffixes.

**What is eess-py's classification**, which the recorder writes as eess-py-native does, so the
cases check that the two agree, not that the classification is right: a file's module name, by the
longest root that holds it (pytest's reading, ADR-026 clause 2), none where a part of its path is
not a name; a module no finder finds whose
top-level name is the standard library's and whose top-level module no root holds, `stdlib`
(decision 1, clause 4: the project's own `calendar` package keeps its missing submodule not
found); a submodule of `from m import x` sought only in a package (a frozen one's only among the
frozen names); a relative import in a file another root shadows, resolved with that file's own root
before the others, as it was loaded; a module's `origin`, by where its file lies and never by its name
(the longest root or `sys.path` entry that holds the file, its links followed, else as it is found: a
root's is `project`, also where both are as long; a path entry's is `stdlib` where the first name in it
is one of the standard library's, else `third-party`); which search entry holds it, asked of
`PathFinder._get_spec` one entry at a time in the search's order (the first whose finder finds its
file: where entries nest, not the first that contains it).

Each import also carries `executing`: what `importlib.util.find_spec` answers in a process of its
own with the fixture's path, which imports the module's parent packages (task 26's executing
oracle), in the same shape without `entry` and `index`; a parent that raises answers
`found: "error"` with the error's class, a submodule whose package raises the same; a
`ModuleNotFoundError` for the module or a parent of it is "not found", one for another module,
which a parent imports, is the parent raising. `known-differences.json` beside it lists
by `<file> · <major.minor> · <line>` each import where it answers otherwise, with its cause (a
parent that raises, finding 4135; a module a standard-library parent puts in `sys.modules`,
decision 1), and the runner requires the list exact: a difference not listed, or a listed one that
no longer holds, fails.

The runner, `crates/eess-py-native/tests/resolve_cases.rs`, reads each file's imports with
eess-py-native's own facts and compares each import whole; it checks too that a name a relative
import binds is qualified by the module importlib resolved (task 19's `relative-import`), and that a
name two imports bind, one relative, naming different modules, is declined `imported-twice`. What
the resolver reads otherwise than importlib can be asked is pinned in `tests/resolve_limits.rs`:
a file no root holds, and the declines of task 27, each by name, never "not found" (ADR-026 clause
3): a path entry that is a file, a module no file was found for while another finder is on
`sys.meta_path` or a `.pth` line runs code, `__main__`, a submodule no folder holds of a package that extends its
own `__path__` by a namespace form, or whose `__init__` is not read; and the calls that import by a name, a fact of the resolution alone, of which a rule reads only those given a name that is written out.

# Python patterns — schema `eess-py-patterns/1`

`cases/py-patterns/cases.json`, recorded by `record/py/patterns.py` (plan 0686, task 112;
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4) on each CPython eess-py
claims: `{ schema, pythons, texts, beyond, patterns }`, each of `patterns` `[source, flags, said]`, `said` a `0`
or `1` for each of `texts` (whether `re.search` finds the pattern in it), `null` where `re` refuses the
pattern, or an object of these by version where the versions differ (`\z`, and `\B` in an empty text).
`beyond` is what the builder's docstring says is taken and read otherwise, each `[source, flags, text, said]`.
All of it is CPython's answer; the patterns and texts are the recorder's, which says what they leave out.

Replayed by `crates/eess-kernel-native/src/jsre/python.rs`: a pattern the kernel's `pattern_fault` takes
answers every text as the newest of the versions does, or it is refused, and enough of them are taken and
enough refused; and each of `beyond` is taken and answers otherwise, so the docstring says no more than is so.

# Python rules — schema `eess-py-rules/1`

Recorded by `record/py/rules.py` (plan 0686, tasks 31 to 41 and 93;
[spike 0695](../../work/spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 12) on each CPython
eess-py claims: what the engine must answer for each rule of a set. A set (`cases/py-rules/<set>`) holds
`fixture/`, the project the rules read and every request's working directory, and `rules.json`, each
rule's `name`, its `plan` as the host's builder writes one, its `roots` (relative to `fixture/`, `.`
when absent), its `environment` where it holds something otherwise than the interpreter's own (a
`sys_path`, relative to `fixture/` too; a finder), `select` where it asks for the
elements its filters hold of, and, for a case whose answer is decided rather than recorded, its `verdict` (`red`, and
`because` for a red one: each finding's `file` and `line` and what it `says`, a fragment of its message for its
subject and one for its reason, where a cause is read as its message and what its `suggestion` says to do, `why; what to do`,
no finding left over; and
`kind`: `violation`, a condition's finding; `cause`, an unsuppressable finding that is not the
kernel's, a subject or an element the rule cannot judge (spike 0695 point 8); `target`, a finding
that a condition's target names nothing, or that a `.expectMissing()` has expired, is stale, is contradicted by what the project bears, or declares what cannot be missing (spike 0695 point 7; spike 1048);
`config`, the kernel's finding of the rule's shape; `none`; and, for a green one, `leftOut`, each path
the walk left out with its count (`files`; or `moreThan`, the entries it was read up to, of a folder
that holds more and was not counted; or neither, for a file that holds Python and is no `.py` file: a
notebook, a `.pyx` or `.pyw` file, or one with no suffix whose first line names Python, bug 0931), which
the pass rests on) and, while the engine refuses it,
`pending`, the task of plan 0686 that judges it. `cases.json` holds, by `major.minor`, the
`environment` each request carries, and for each rule either `{"examined", "sourceEmpty",
"undecided", "kernel", "findings", "red", "leftOut"}`, `{"selected", "sourceEmpty", "leftOut"}`,
`{"notJudged": "<step>()"}` or `{"refusedFor", "path"}`: refused, the reason
naming what (`select() cannot answer` for a selection it has no finding to say something of, `the walk
cannot enter it` for a folder
the rule names behind a link, `no folder` for a root under the project's that is not there, `written
before .should()` for a condition there, the step or `not true or false` for an option it does not
read or take) and the path, written from the working directory, or the
step, in backticks. `findings` holds each finding that is not the kernel's: `rule` (the rule
as a sentence), `ruleId`, `file`, `element`, `line`, `message`, `because`, `docs` and `suggestion` (null where
there is none), and `unsuppressable` for a cause and for
a target that names nothing. A cause's `message` is why the rule cannot judge, and its `suggestion` begins with what to do about it,
then says what does not suppress it (plan 0686, task 43). The words are TypeScript's, as of every request that names no `host`; what
Python's say is held over the same cases by the seam's own test (`eess-seam`, `tests/seam/py.rs`), and a finding's `codeFrame`, which no
recording holds, by eess-py-native's `tests/words.rs`. `undecided` counts the subjects among the causes, never the elements.

**What is CPython's answer**: whether each file of the fixture reads (`compile` of its bytes by each
interpreter, so its byte-order mark and its coding cookie are CPython's to read; decision 3's declines
on top: bytes not UTF-8 with no cookie, a cookie of another codec but an ASCII cookie over ASCII), and
its facts (`eess-py-facts/1`, by the same oracle), and which module each import, and each module a rule
names, is found as (`eess-py-resolve/1`, by the non-executing oracle over the case's roots and path). **What is eess-py's rule semantics**, which the recorder
writes from spike 0695 and the kernel's rules for a rule's shape, apart from the engine's code: the walk
(a folder left out only by a marker; a folder the rule names, a `scriptDirs` entry or a root, walked
whatever marks it, and each folder on the way to one; a file that holds Python and is no `.py` file,
named and not judged), the globs (picomatch's rules, implemented in the recorder) and
why one matches no file (what it matches of what the walk left out or is not Python, or how it is
written otherwise than a glob is read), the filters (`haveDecorator` by the name the scopes and
imports give a decorator once its calls are taken off, `builtins.x` and `x` one name, a name the
module binds as written or after the module's own; a name a `*` import may bind, one imported from two
places and a decorator that is no name are not known, and the rule is undecided where that decides
it; `call`, over `calls()`, keeps the calls that `notCall` of the same names would find, leaves undecided each of which `notCall` would have a cause, and drops a
call that no dotted name makes), the conditions and what each finding says (`functions()`: a function partly hinted fails
both `haveTypeHints` and `notHaveTypeHints`; a method's first positional parameter is its receiver,
which needs no hint, but for a `staticmethod`'s; its options: `ignoreStarArgs`, `ignoreInitReturn` and
`refuseAny`, an annotation that is `Any` and nothing else being no hint;
`modules()`: what an import names and which target names it, below), `examined` (the elements
the conditions judged), `leftOut`, and the kernel's outcome for the rule's shape (`kernel`: `zero-loaded: …` with what the walk left out,
`zero-examined: …` with the first filter that leaves no subject, of how many, and what to correct, the `expect*` declarations,
a rule that asserts nothing and why, `dead-glob: …` for a
selector and `dead-exclusion: …` for a glob that leaves nothing out, each with its diagnosis, and `selector-fault: …` for a
rule of absence whose selector is at fault, with how the rule writes it and why). `notExist`, on every subject, finds each
element the filters select, by what a reader finds on its line (a handler as `except …`, a call as `f()`); a rule whose
every condition it is asserts cardinality, as the family's rules of absence do, so one that selects nothing is green, with
no finding of the kernel's, where its globs name what is not there (a misspelt segment reads the same, and passes) or what holds no Python, and red
by the kernel's finding of a broken selector, whatever it declares, where one of them that selects can never match by its
text (a leading `/`, a `../`, a `./` after the first), matches Python that the project or the walk leaves out, or is written
otherwise than a glob is read to match files that are there (a folder's name, a module's name, `\` for `/`, a path from the
working directory, a `*` over a name that starts with a dot), and where a filter's text is a selecting
glob's own, a leading `./` apart; whether one glob covers another otherwise is not asked (bug 1046) (plan 0686, task 94). An import names the module it
resolves to and, for `from m import x`, its submodule `m.x` where there is one, never the parents it
runs; one for type checking alone, one in a function and one under `try: … except ImportError` are
imports, and `from __future__` is none. `notImport` forbids what a target names; `onlyImport` allows an
import only where a target names each module it asks for: the submodule `m.x` alone where `m` binds no `x` of
its own (a definition, an assignment, an import of something else, a `*` import that gives one, a module's
`__getattr__`; `from . import x` in `m`'s own `__init__` binds the submodule itself), and `m` beside it where
it does or where `m`'s source is not read. `x` that is neither bound by `m` nor a module of it is an import that resolves to
nothing, and so is any `x` of a namespace package, which binds nothing, and one a plain module of the project
binds nowhere (where what it binds is not read, a file of the project that bears the name `m.x` makes it not known); where `m` extends its own `__path__` by a namespace form, is not the project's or binds names that are not read, `m.x`
may be a submodule or an attribute, and is a cause only where that decides (where `m`, but for a package of the
standard library, extends its `__path__`, `m.x` may be anyone's, so whose it is is not known). A module Python itself
puts under another in `sys.modules` (`from os import path`) is named as that module, `os.path`. `from m import *` names beside `m` each submodule its `__all__` lists or, with none, its
`__init__` imports, and may name any other where `__all__` is not read or the `__init__` runs a module of the
project.

`.expectMissing(name)` of a name that no target and no step of the rule names rests on the imports of the modules selected
(plan 0686, task 92; spike 1048, whose table this is). It may settle an import whose module nothing holds, of the name or
under it, where nothing holds the name's first part, no finder may serve it, and nothing under the project's root could be
imported by that part. Settled, the import passes `notImport(modulesNamed(…))` where none of its
names (`m`, and `m.x` of `from m import x`) is one of the target's, `notImport(stdlib())`, and `onlyImport(modulesNamed(…))`
where the module is one of the target's; it is a finding, which says "(declared missing: nothing holds it)", under
`notImport(thirdParty())`, under `notImport(modulesNamed(…))` of `m.x`, and under `onlyImport` of other names, of files and of
the standard library; and it stays a cause under `notImport(files(…))` and `onlyImport(thirdParty())`. A declaration is a
finding of the rule itself, unsuppressable, and settles nothing, where the name has a module (expired), where no import
that nothing holds is of it (stale), where something under the project's root bears its first part (contradicted), and
where its first part is found (what a package that is there gives is not read). A declared name that is a target is asked the same of, at its own door: it has expired where the name is there, a folder with no Python too; it cannot be declared under a package whose `__path__` moves, and the target stays not known; and it is contradicted where a file of the project would be the whole name under a folder nobody gave, or bears its first part where nothing with Python in it holds that. What another run of pytest has is declared for this one. The recorder's own run of each import by
Python stops the recording where Python binds a module for an import read as missing, and a set that excuses files from
that run (`rewritten_at_run_time`) may hold no declared import.

A call of `importlib.import_module`, `importlib.__import__` or `__import__` (by whatever name, as `notCall` reads it below: an assignment's, or one a module of the project hands on) that is
given a module's name as a text written out imports it as `import` does, for each of the three conditions, whatever else it is given,
where the call writes all that Python reads the module from (the fact `as_import` or `as_import_module`, by which of them it is for
certain); where it writes the name and not the rest, what it imports is not known, a cause. A call given a name that is computed, and a
read that hands one of them on, are passed over: no import, no finding and no cause, for the source is judged as it is written ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7).

`beFreeOfCycles` asks of each module selected whether an import of it leads back to it, through the project's files,
selected or not, each the file it is by whatever path it is reached. An import leads to what it **depends on**, which is the one
reading of it that the other two conditions take too: the module it names; for `from m import x`, the module `m.x`
alone where `m` binds no other `x`, or only a `__getattr__` of `m` could give one; `m` alone where `m` binds `x` whenever it runs (a
statement of its own body, that nothing undoes); and one of the two, not known which, where it may. And each **package over it** that has
an `__init__`, which Python runs before it goes on: `from app.db.base import Base` runs `app/db/__init__.py`, but not `app/__init__.py` where the
importing module is in `app`, for that is running already. `notImport` and `onlyImport` do not ask what only runs. `notImport` asks
`m` beside `m.x` all the same, and `onlyImport` where `m` binds `x` or is not read. An import that leads back to its module whichever way it is
read is a finding, with the shortest way; a module's import of itself is none. One that leads back only by a link that is not known is
a cause, at that link, said once for a rule and by the module that holds it, selected or not: the first such links met from
the module asked about. What may be another file is a link to each it may be (`may`, above: the order of the roots, a package's
`__path__`, an installed copy, a `*` import); a module nobody finds is one to any file where it is the project's (its package is
there and lacks it, a file the walk does not keep bears its name, or it is a relative import that goes past the top), to the file that
bears its name under a root nobody gave, or under the folder of the importing file where a build may give that folder another name (one no import
of the project calls by its own, nor takes a module of by a relative import), and to none where it is none of the project's: a package that is not installed imports
nothing of it, as one that is. A computed import, a file with no facts, and what lies behind a link the walk does not read lead to
any file. A compiled module with no source beside it is taken to import none of the project's.
`ignoring: "deferred-imports"` leaves out the imports made only later than their module is loaded: in a function or a lambda (a
class's body in one too), `lazy` as it is written, and, on 3.15, one whose module a literal `__lazy_modules__` above it lists, by the
module's whole name, where Python makes none at once (`eager`). One under `if TYPE_CHECKING:` never runs, so it is no link, with the option or
without, as eess-ts leaves a type-only import out of a cycle; `else:` and `if not TYPE_CHECKING:` count, and `notImport` and `onlyImport` count all three.
Python says so beside: the recorder imports each module of each fixture alone, and where that raises for a module only
partly run, a cycle must go through that module; and `record/py/wide_loads.py` compares what real packages import as they load, statement by statement.

`notCall` asks what each call names and `notRead` what each read names, by a dotted name, `builtins.open` and `open` one
name. A call names one of them where it is that name, and a read where it is that name or what is in it: `os.environ.get` reads
`os.environ`. What a name names is followed through imports, through assignments of another name, and through each module of the project
that takes it from elsewhere, a `*` import's too, each module by every name its file has. A name that no such assignment gives
(`opaque`) is read as it is written, and a call that no dotted name makes is of nothing a rule can ask for; but a decorator that is a name
alone (`@lru_cache`) is one, for Python calls it. A builtin's name that the module binds only where a condition holds, under an `if`, in a `try`, or
taken away again by a `del`, may be the builtin too. A name that a rule asks for is followed as well, through the project's own modules: `app.old`, which `app` takes from
`app.legacy`, is `app.legacy.old`, and one that may be either of two is a cause at each. A dotted name of a module that is found is the module's, not the builtin's of its name (`format.run`). A call or a read that is never evaluated counts, as it is
written to be one. Of several names a name may have, one that an import of this file gives is certain, whatever else binds it
(spike 0693), but where every import of it is in a `try` that catches `ImportError`: then what else binds it, a definition or the builtin, may be it too
(`def loads`, then `try: from _speedups import loads`). Else it is a finding where each of them is asked for, whichever it is, and a cause where only some are. A cause too are a name
that a `*` import binds beside another, or may bind where what it gives is not read, one of a module nobody finds, that is not read, or that a module's `__getattr__` serves, listed in its `__all__`
or not, whose end is asked for, and one taken from past the top-level package; each is as much so through a module of the project that hands it on. `notCall`, `notRead`, `call` and `haveDecorator` ask one thing
more: what is taken of a module nobody finds that is the project's own is a cause by whatever name, asked last, so that a cause of the name's end keeps its words. The module is the project's own where another run
of pytest finds it, where a file of the project would be it once that file's folder is given, and where the nearest package or module over it that is found is the project's; but what such a module takes by an
import is whose the import says. The first of the three is held by the crate's own tests and by eess-py's (`packages/py/tests/test_not_found.py`), not by the evaluator, whose project has one run. Of another's module that is not installed nothing is said, as of one that is (the limit below). Where a package binds the name of
a module of its own to something else, that is what the name is; where it binds it to the module too (`from . import x`, and `import y as x` under an `if`), it is either. A name
that nothing binds in a package's `__init__` is the package's module of that name, where there is one: importing a submodule binds its name in the package. Nothing cuts a name
short (spike 0759): a loop (`node = node.next`) gives every name that it can, `tree`, `tree.next`, and so on, and a rule that asks for
one of them has a cause. What is counted is how many sets of what is left of the names asked for a rule looks for: past 4,096 (a loop of the project's own that takes a name it asks for
apart two ways doubles them at each step) the rule has one cause, never a pass (ADR-016). The words of a cause are read from where the name's ways part, and the first by its words is said. Not followed: an object's attribute (`self.get`), a parameter and its default, what a list holds, `getattr`, and what
a module that is not the project's takes from elsewhere.

A name that `notCall`, `notRead`, `call` or `haveDecorator` asks for and that names nothing is dead, a finding: no module has the
name's first part past its module, as its source says or, for one of the standard library's, the interpreter (`named_stdlib_modules` of the
environment: each such module with its names, `null` for one that cannot be imported here, whose names are dead too with those of every module under it, and a cause where the
host sends nothing of it). `.expectMissing(name)` declares it, and expires; and a name it declares is none of what a package that is not there gives. Where no source
says (a `__getattr__`, a module that gives itself names by code, a compiled one of somebody else's), nothing is said, which task 42 discloses; `notCall` of a
module is dead, for nothing calls one. `record/py/wide_names.py` asks every name of every module of the standard library, and one of each that it has not.

The set `calls` is **run by Python** beside (`runs` in its `rules.json`): `sys.monitoring` says of every call what is called, and the bytecode of
each read what is read, by identity with what is asked for, at where it starts and where it ends (of two that start at one place, as `__import__("os").getenv("X")`
and its `__import__("os")`, each is its own; the call that Python makes of a decorator written as a name alone is over the decorator). Where the facts and Python's tree
disagree on how many start at a place, or Python called or read something asked for where no fact ends, the recording stops. Each is found by the evaluator and none
besides, but for `limits`, which lists each that the paragraph above does not follow, and, of a project that `random_names.py` makes, `wider`, the files where a name is
bound twice and the evaluator rightly says more than one run shows.

`exceptHandlers()` are the `except` clauses. `catchBroadly` holds of one that catches every ordinary exception: a bare `except:`, and one
that names the builtin `Exception` or `BaseException`, alone or in a tuple, by whatever name (what a name names is what `notCall` says it
is, above). A class of the project's that is called `Exception` is the project's, and one that another package defines is that package's.
Where what it catches is an expression, or a name whose value no one name says (`value`: `except ERRORS:` of a tuple, a parameter), here or in the
module of the project it is taken from, it is not known, and nor is a name that may be the builtin, nor one that a class or a function of the module has too. A `*` import of a module of the standard library gives none of the two but for `builtins`, which `record/py/wide_names.py` asks of each module on each Python. What an object holds (`except self.errors:`) is
not followed, and is none. `notBeSilent` finds a handler that, as it runs, raises nothing, calls nothing and does not read the exception
it caught. Where a rule asks that and nothing more of the broad handlers, one that is not silent is passed whichever it is, so it is no cause, and is examined.
A finding's element is the function or the class that the handler is in, or the module.

`variables()` are the names that assignments bind at a module's top and in a class: what a `for`, a `with`, a `:=` or an import binds is none.
`haveTypeHints` asks each name of a scope once, where it is bound first, whether some statement of the scope annotates it. Asked of none are `_` and the names
with two underscores on each side; the members of an enumeration (a class that has one of `enum`'s for a base, or a class of the project or of
an installed package that is one); and a name whose value is the call that declares a type (`TypeVar`, `ParamSpec`, `TypeVarTuple`, `NewType`, `TypeAliasType`, `NamedTuple` and `TypedDict` of
`typing` or `typing_extensions`, `collections.namedtuple`, `enum.Enum` and its like). Where a name may be one of those or another it is asked for its hint, but where each it may
be is one. Of the options, `refuseAny` alone reads on variables; another is refused by name. `notHaveTypeHints` finds each annotation.

`comments()` are the type ignores: the comments that silence a type checker on their line (`type: ignore`, `pyright: ignore`, `ty: ignore`, `pyrefly: ignore`, each
with its codes, where the comment or what follows another `#` in it begins so). A rule says which comments it means, by `areTypeIgnores`, or is refused by name. `haveAReason` holds
where a letter or a digit is left of the comment once the instructions to tools are taken off: these, `noqa` and `nosec` with their codes, a waiver of eess's with its reason, and
`<tool>: <word>` where the tool knows the word, with the list it is given (`pylint: disable=…`, `fmt: skip`, `mypy: ignore-errors`, …: `TOOLS` in `src/comments.rs`), before them or after. What a string holds is no comment, and a line above is no reason.

`classes()` are the `class` statements, one in a class or in a function too, each for itself where a file has two of one name ([plan 1235](../../work/plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md)). A finding names a class by
Python's `__qualname__` (`Order.Meta`, `make.<locals>.Row`, and `Row` alone for one that a `global Row` of the function sends to the module) and stands at its first decorator, or at its `class` where it has none; its waiver is read at either.
`haveNameMatching` takes one pattern (`{ "regex": "Repository$", "flags": "" }`) and asks it of the class's own name, the word after `class`: `Meta` of `Order.Meta`. What only makes a class (`type("Row", (), {})`, `namedtuple(…)`) is a call, and none of these.
`extend` holds of a class that has one of the names as a base, at any depth and never itself, by what each base that is written resolves to (ADR-017 rule 8). What a base outside the project means turns on whose class the names are: a builtin's, the standard
library's, a package's (installed or not) or the project's, the lowest first and the lowest of them where a name may be two things. A base of a lower rank is a plain no; one of the same or a higher rank that is not itself a class asked for, a value, and a module of
the project's that is not found or not read are one cause each, however many classes wait on it, with how many of those that the other filters leave do: at the statement that binds the value, else at the first of those classes. A base that may be more than 16 things is one cause, and none of them is told, for a loop may take of a name without end
(`node = node.next`; ADR-016). Where the names are a package's or
Python's, the sources of the installed packages and of the standard library are read for what is between. What no source says, the interpreter does: `compiled_classes` of the environment is each class of `builtins` and of the compiled modules of its own standard library, with
its `__mro__`, a class by its own name however it is reached (`typing.Generic` is `_typing.Generic`); a module that cannot be imported is the reason, and a cause. A `*` import of such a module gives each class of it, and none by the name of a builtin class that it has not. The recorder asks its Python by
a script of its own, which eess-py's tests hold against the host's, and keeps in `cases.json` the modules that the rules of the set ask of. A rule with `extend` whose environment has none is refused by name, as is `object`, which every class extends.
Both words select before `should` and ask after it, by the phase they stand in: a class that does not extend one of the names, or whose name the pattern is not found in, is a finding then. A cause of a condition does not say to name
the unread base too, for a condition that did would pass each class under it.

The sets `handlers` and `variables` are **run by Python** beside. `catches` in `rules.json` names modules whose functions are each called with one that raises, for an
exception no handler names among others: the instructions Python ran say which handlers it brought Python into, and whether one raised, called or
loaded the name of what it caught. Each is as the evaluator reads it, but for `limits`, the handlers that are broad and not said to be, and `unknown`, those whose source does not say what they catch: any other that is said not to be known stops the recording. `hinted` names modules that are imported:
the names `typing` has hints for, the classes that are enumerations with their members (`unknown`: those that are one in this run, where another class of the base's name is none, so that no source says it), and the names that hold a type the module declares. `extended`, in the set
`extends`, is a list of runs: each imports `modules` and asks each class that was made, by its `__mro__`, whether one of `names` is above it. The evaluator must say so of each class, or that it is not known where `unknown` lists it under that name. `record/py/random_elements.py` makes
projects that are run the same way, for `random_rules.py`, and each says itself which handlers and which enumerations it wrote that are not known.

`remedies`, in the `rules.json` of a set (most in the set of that name), are what findings say to do, each tried: the rule, the finding's `file` and `line`, a fragment of its words (`says`), and what is done in a copy of the
fixture (`edits`, `write`, `remove`) or of the rule (`steps`, `without`, `roots`, `project`, `environment`). The runner requires the finding gone and no other in its place (`clears`: how many go; `left`: a cause
that is a finding then); the recorder, that what was changed loads in each Python (but for `runs: false`) and that mypy accepts it (`mypy`), which it runs by `uvx`.

A file has one identity, its real path: every path the walk keeps it by is a path of it for `files()`, and
every name a root, an entry of the interpreter's path or a linked folder of the project gives it is a name of
it for `modulesNamed('a.b')`, which names `a.b` and what lies under it, part by part. It is the project's where
the walk saw it, whatever holds it, and else whose the longest root or path entry that holds the file is
(`origin`, above), so `stdlib()` and `thirdParty()` ask where a file lies and never what it is called. What an import reaches through a link that the walk does not
read (inside the project or out of it) is not known, whatever asks, but for a name or a glob that does name it; what a venv in the project holds
is installed; a file in another folder the walk leaves out and the path holds is not known to a glob that matches it.
An extension module built beside its source (`db.cpython-312-x86_64-linux-gnu.so`, `db.py`) is both files, and is
read by the source. Three things make what the finders answer not known where it decides. A module found
outside the project whose name a file of the project would have under a root nobody gave (an installed copy of
the project itself): the finding says which file, and to give its root. A folder that is a package is such a root only
where the package of that name in it holds the importing file and the installed one holds that file too, in its place, so is
a copy; else the installed one is meant, as Python 3 means it (`import celery` in `proj/`, beside `proj/celery.py`). A module under a package of the project
whose `__init__` extends its `__path__` by a namespace form, where a folder with no `__init__` lies between, since
another may be found first, whatever the target; a name such a package binds is what is imported only where the
statement that binds it is one of the module's own body, under no `if`, `try` or other block, and nothing in the module
takes the name away again (a `del`, an `except … as`; a function's or a class's own name is not it), an import of the package's own submodule of that name being no such statement. And a module no folder holds, under any package that extends its `__path__` so, or whose `__init__` is not read. A
namespace package is asked folder by folder: `notImport` forbids it where one is forbidden, `onlyImport`
allows it where each is allowed, and whose it is is not known where its folders are not all one's.

What a package does with its own `__path__` is read from the parse of its `__init__`, and never by the text of a line (`src/own_path.rs`; the
recorder's `own_path.py`), for the two namespace forms alone: `__path__ = extend_path(__path__, __name__)`, of `pkgutil`'s function by what
the name resolves to, and `pkg_resources.declare_namespace(__name__)`. Either **adds** to it: a module the package's own folder holds is the
one found, and one it lacks is not known. An `__init__` that is not read, or does not parse, is **not read**: a module its folder lacks is
not known, and the finding says that. **Nothing else is followed** ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
clause 7): a path replaced, appended to or inserted into, one changed through `globals()`, `exec`, `sys.modules` or `__spec__`, and one that a
`*` import gives are the source as it stands, and the package's modules are those its folder holds.

A set's `rules.json` may name, in `rewritten_at_run_time`, the files of its fixture that change at run time what an import means, each by its
path under `fixture/` with what it does. The recorder runs every import of a fixture by Python, compares each with the reading, and stops where Python did otherwise than the
evaluator reads (a call that imports by name is run as the file writes it, its name, package, `fromlist` and level in their own
text, so that Python and not the evaluator says what it imports; and what the call loads beside the modules that its rows name, whoever owns it but the standard library, whose own loading as a
call runs is no import of the call,
once those have been imported by their names, stops the recording too: a reading that names too little of a call); but where such a file makes the import, is found as it, lies over it or over the importing file, or is one Python ran
for it, the difference is what that file does, and it is counted as excused. An import Python ran as it is read is counted as any other.
A name that is no file of the fixture, and one that no difference on any Python of the recording has alone on its way, stop it: an
entry is needed only where, without it, a difference would have no named file to excuse it. `cases.json` holds,
in `compared`, for each Python: the imports that `bound` a module or `raised` as read, those `skipped`, those `excused`, and the `calls` by name that were asked what they load beside what their rows name (a set whose rows have such calls and that asks none stops).

An import is resolved under every order of the roots that loads its own file as the module it is (the
host sends the roots in one order, and a runner may put any first): one answer is the answer, two
violations are one, and anything else is not known; a relative import of a file no order loads is not either.
Only the roots that can decide are put first: for each name asked of, those that hold its first part that is a
module of more than one root. Two such questions at once are tried pair by pair; where more than three roots
would have to be tried for three or more, the import is not known, and says that the orders are too many: running out is a finding, never a pass.
A filter that asks a decorator's name is asked under the same orders.
An import that resolves to nothing, or that eess-py declines, is named by its name where a
`modulesNamed` holds it, and is otherwise not known, but for an absolute import that nothing holds, under
`notImport(modulesNamed(…))` whose names each lie outside the project or are declared missing, where
nothing in the project's folder and nothing in what is named could be imported by the first part of its
name: it is none of them. `onlyImport` settles no broken import, but for one under `except ImportError` by its name.
What is not known is a cause, a finding nothing suppresses: a file with no facts and
an element a filter cannot judge, each a subject; an import, on its line; and a target a finder or a `.pth` line may
serve. A target whose folders hold no Python (what is left in `__pycache__` is none) is dead. A target under the standard library's name that no folder holds names a module only where Python
itself puts one in `sys.modules` (`os.path`), by each version. A decorator whose module may be another than the one found is not known either. A decorator names what its import gives it by
every name that module's file has; one imported from a module nothing holds is not known where what is
asked for is defined by the same last name, unless the module's name settles it as an import's does.

**What Python itself is asked, as it runs**: the recorder runs each import statement of a fixture in each
interpreter, under each order of the roots that loads its file, and stops where the evaluator reads it
otherwise: an import Python raises for is one the evaluator cannot place, a module it binds is among
those the evaluator names, and the file it takes a name of, or the one it takes, is the one the evaluator says it depends on. It prints how many bound a module, raised and were skipped (their own package raised, or
an installed package sets its path, which is not read), and stops where none bound one. A dotted name of the standard library in a target is asked of the interpreter's
own. A fixture holds no empty folder, which git does not store, and the recorder refuses one; a folder that cannot
be read is made by the crate's own tests (`src/judge.rs`), as git stores no mode.

The recorder and the
engine share those semantics, so the cases check that the two agree, not that the semantics are right:
for that, what Python does as it runs (above), the laws that hold whatever the answer is (below), and the break classes of
[spike 0418](../../work/spikes/0418-where-python-architecture-tools-pass-on-a-broken-rule.md) and [spike 0695](../../work/spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) (`cases/py-rules/breaks`) carry a verdict written by hand and reviewed, new behaviour decided
([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 7).

The runner, `crates/eess-py-native/tests/rule_cases.rs`, sends each rule as the seam reads a rule
request (`eess_py_native::judge::rule_request`: the plan, each interpreter's recorded `environment`,
the case's roots, each with the reason `the case's`, so that an import which turns on two
roots names them so; what a host says of a root it derived, and what a run says of its roots, is held by the crate's
`tests/rests.rs` and by `packages/py/tests/test_roots_said.py`, [bug 1080](../../work/bugs/fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md)), on a thread of 512 KiB, and compares the answer and the verdict of the kernel's
`terminal::check` over the receipt behind it with the recording: the kernel's findings by the openings
of its messages, a dead glob's whole (an assertion-less finding whose advice is none of the three is `unrecognised`), any
other finding by its rule, rule id, file, element, line, message, reason, documentation, suggestion and whether nothing suppresses it against
`findings` (a syntax error's words, which are each parser's own, are not compared; its line is, and the Python it is one for). A rule the recorder does not judge
must be refused, naming the same step; a refusal names its path in backticks; a `pending` case must be
refused naming "task N judges it", and once the engine judges it, the runner fails until `pending` is
removed and the verdict holds; every `breaks` case and every pending one carries its verdict, and any other case may; a test of its own checks each against
the engine's answer, finding by finding, apart from the recorder's.

`crates/eess-py-native/tests/rule_laws.rs` asks the engine alone for what must hold whatever the answer is, over the
conditions and projects of the cases: two conditions in one rule find what each finds alone, in either
order; the order of a condition's targets, and of the roots, changes no finding's place or kind; a
target nothing imported is changes no other finding; modules judged one at a time answer as together; and
two imports that reach one real file are answered alike by every target; a cycle is found of one module as of all, in any
order of the roots, with deferred imports wherever it is without them, and each import on one leads back by imports that
`notImport` forbids; a rule of several names finds where a rule of each does, in any order of them and of the roots, and of
one file as of all, and `builtins.x` where `x` is, and finds for certain a read that is one of two of them, where each alone is a cause; and what `notCall` finds is found by `notRead`, as surely or more so. `record/py/random_rules.py` makes
projects at random, runs their imports by Python, compares the engine with the recorder's evaluator on rules
made at random, cycles among them, and asks five laws of them: the conditions apart, the order of the targets and of the roots, and
two imports of one file, grouped by importlib's answers, and the two readings of a cycle. It prints its seed and how many imports bound a module,
raised or were skipped, and is red where they are too few to say anything; CI runs it. A project it finds
becomes a recorded case.
It makes as many that run from the start to the end (`record/py/random_names.py`), of every way a module gives a name
another name: there Python says what each call calls and each read reads, as of the set `calls`, the evaluator must say the same, and the
engine what the evaluator says. The evaluator reads names its own way (`record/py/names.py`): forwards, from each name to all that it may be, keeping of
each what a name asked for begins with, where the engine asks backwards from the names asked for.
Each of them has definitions within definitions, which the body around reads by their own names (bug 1277), and a law that asks no evaluator: one that nobody names is
green under `not_read` of its name.

 A set is
whole: recorded and answered on each CPython eess-py claims, at least one rule, `rules.json` naming
exactly the rules recorded, and `rules.json` and the fixture the bytes recorded (`inputs`: the
SHA-256 of `rules.json`, and a digest of the fixture, each entry by its path, kind and content, links
not followed). A set's `known-differences.json` (`{"cases": {"<rule> · <minor>": {"cause", "engine"}}}`) names
the answers the engine is known to give otherwise, each with its cause and the engine's whole answer as it stands; a listed answer that agrees
fails, so the list only shrinks, and one the engine now gives otherwise fails, so no second
difference hides behind a listed cause.
