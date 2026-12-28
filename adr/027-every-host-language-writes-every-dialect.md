# ADR-027: Every host language writes every dialect, from builders generated from one description per dialect

- **Status:** Accepted (2026-12-12), by the owner, with the amendment of
  [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) ("merge #363").
  Proposed the same day, drafted with that amendment.
- **Extends:** [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  (clause 2, a builder in each host language that emits the same plan; clause 3, the plan format
  designed for more than JavaScript; clause 14, the seam's surface in every host).
- **Amends:** [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
  "Out of scope" line on host languages, which said that a Python builder for each dialect is added
  as Python users need it. Clause 1 below replaces that line. The relation is prose, since the corpus
  gate reads only `**Extends:**`.
- **Amended:** 2026-12-23 (clauses 4 and 6, each where it stands), and 2026-12-28 (clause 4: the
  kernel's `rule` of a correspondence, with
  [plan 1075](../work/plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)). The second waits for the
  owner's word with that plan's branch.
- **Context:** the owner's goal of 2026-12-12, "I want to be able to write pure Python for a Python
  project", widened the same day: "and i want the same for other languages we might add". The
  measurements are the eess-rust lab's (cited as "finding NNNN", as
  [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) cites them): the
  polyglot spike, finding 6220; the four TypeScript-shaped parts of `eess-plan/1`, finding 6221;
  eess's corpus gate driven from Python, finding 6222; the Python binding's missing host call-back,
  finding 6223; and the eess-rs spike, finding 6216, whose plan holds the Rust builders. The Python
  adopter they measured is not named here.

## The question

[ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) put judging in
native engines and left the rules to the host languages: each host writes a plan, and the engine
judges it. Its "Out of scope" says that each project needs only its own host language, but also
that a Python builder for each dialect is added as Python users need it. Until then, a Python
project that keeps its docs in Markdown or its specs in Gherkin needs Node and npm to state rules
about them.

The owner's goal removes that wait: a Python project needs only Python, and so does a project in
any host language eess adds later. Two questions follow. How do some 460 API items of five dialects
reach every host language without being written again, and kept in step, in each? And what does a
host that is not JavaScript do with the parts of a dialect that only Node can answer?

## What was measured

- **The surface** (finding 6220, eess `d269d40`, read through TypeScript's checker in 1.2 s). The
  kernel and the five dialects have 38 step classes with 351 methods. 315 of them are mechanical:
  each writes one plan step, `{name, args}`, whatever its body does. With 27 entries and 116
  exported functions the recorder already writes as chains, that is about 460 plan-emitting items
  and 48 option shapes, each a name and a typed parameter list. There are 42 function slots on
  methods and 94 on exported functions, each a caller's function the host calls back, and the
  engines send about 35 kinds of host call. In the three months to the cutover, 41 commits touched
  the builder classes and 32 the packages' entry exports.
- **The plan holds the call as written, not the builder's logic.** `nativeSteps` records each
  builder call whatever its body does, and `toPlan` writes each argument as data
  (`packages/core/src/native-seam.ts`). A builder in any language that writes the same names and
  values writes the same plan.
- **Generated against written by hand** (finding 6220). The description of eess-md and the kernel's
  chain (12 classes, 56 steps, 10 entries, 16 option shapes) was extracted from eess's TypeScript
  by the checker. One generator of 186 lines wrote Python (377 lines), Rust (851) and TypeScript
  (326) builders from it, each on a runtime written once per language (129, 244 and 66 lines).
  Builders written by hand in Python (85 lines) and Rust (75) covered only the nine methods the test
  rule needs. For two rules, one with a caller's predicate, all five builders wrote plans
  byte-identical to the plan eess's own TypeScript builder handed the engine: 10 of 10. The Python
  lambda and the Rust closure gave the JavaScript function's answer to each of the engine's 8 `test`
  calls: 5 of 5 builders equal. A planted change was reported as 2 differences.
- **The host is not where the time goes** (finding 6222). Every request eess's `check:corpus` makes
  of the native library (1,744 requests and 121 host call-backs, over 402 documents) was sent again
  from Python through eess's Python binding. All answers and call-back texts equalled Node's, byte
  for byte, with the engine's own timing fields blanked. Median of 5, at a load of 8.6 to 9.5 on 12
  cores: Node 6.20 s, Python 5.42 s, nearly all of it inside the engine's requests. Writing the
  requests as JSON from Python costs 0.13 s, reading the answers 0.11 s. A Rust port that makes far fewer requests does the same gate in 0.91 s. Speed comes from the
  engine's requests, for every host, not from the host language.
- **The Python binding cannot call the host back** (finding 6223). `eess_seam::Engine` has
  `judge_with` (`native/crates/eess-seam/src/lib.rs`), and Node's library exposes it; Python's
  (`native/crates/eess-seam-python/src/lib.rs`) exposes only `judge` and `clear`. 333 of
  `check:corpus`'s 1,744 requests need a call-back. A 12-line `judge_with` in a lab copy made all of
  them from Python with answers equal to Node's.
- **Four parts of `eess-plan/1` are TypeScript-shaped** (finding 6221): a regex is an ECMAScript
  pattern; a caller's function carries its JavaScript text; eess-ts's caller functions read types
  through TypeScript's checker; and eess-mermaid's `mermaidParser()` asks the `mermaid` npm package.
  The rest of the plan any language can write, as the spike did.

## Decision

**Every host language eess supports writes rules for every dialect, so a project needs only its own
language's toolchain. The builders are generated from one description of each dialect's API, on one
runtime per host language. What only Node can answer is refused by name in every other host.**

1. **Every host writes every dialect.** Each host language eess supports (TypeScript on Node,
   Python, and Rust when the eess-rs plan builds it) has builders for every dialect: the kernel's,
   eess-ts's, eess-md's, eess-gherkin's, eess-mermaid's, eess-crossvalidate's and eess-py's. A
   project installs eess from its own language's package registry and runs it with its own
   language's toolchain alone: a Python project needs no Node and no npm. This holds for a host
   language added later, which takes on every dialect, and for a dialect added later, which comes
   to every host. It replaces
   [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s "a Python
   builder for each dialect is added as Python users need it". Where a dialect or a host is not yet
   built in every combination, the plan that builds it names each missing one, with its home.
2. **One description per dialect; every host's builders are generated from it.**
   - Each dialect's rule-writing API is described once, as data, in `native/api/<dialect>.json`,
     checked in: its step classes and their methods, its entries, the exported functions the
     recorder writes as chains, and its option shapes, each with a name, a typed parameter list
     and its doc comment.
   - One emitter per host language writes that host's builders from the descriptions. The
     generated code is checked in, so a review sees the API each change makes in each language.
     The emitters and the extractor are eess's build tools: no adopter runs them.
   - Each host language has one runtime, written by hand once for every dialect. It encodes values
     as the plan writes them (a corpus by id, a regex, options, an absent argument, a number as
     JavaScript writes it), and it holds the host's one dispatcher of the engine's host calls.
   - No builder method is written by hand in any host. A shape the description cannot express is
     written in that host's runtime, under its name, and the description still lists it, so the
     gate below still sees it.
   - The emitter owns each language's spelling: `snake_case` with keyword-only options in Python,
     a `Default` options struct in Rust, the TypeScript names in TypeScript. The plan keeps the
     TypeScript step names, so every host writes the same plan.
3. **TypeScript is the source first; then the description is.**
   - **Phase 1.** While eess-ts's builder bodies still build JavaScript, the description of each
     existing dialect is extracted from its TypeScript builders by TypeScript's checker. A gate
     extracts again on every pull request and fails when the extraction differs from the checked-in
     description, and when a checked-in generated builder differs from what the emitters write.
   - **Phase 2.** Once eess-ts's builder bodies are empty (the target of
     [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 10),
     the description becomes the source of every dialect, and the TypeScript builders are generated
     from it too. The gate then compares the generated builders only.
   - **A dialect with no TypeScript builders** (eess-py, and each dialect after it) has its
     description as its source from its first day.
4. **The plan is the contract between hosts, compared canonically.**
   - A host's builder writes the plan TypeScript's builder writes for the same rule. The engines
     read plans by key, so equality across hosts is canonical JSON equality: key order and the
     spelling of a number aside.
   - One operation is excepted (amended 2026-12-28, with
     [plan 1075](../work/plans/completed/1075-eess-crossvalidates-own-rule-in-python.md)): the kernel's `rule`
     of a `correspondence()`. TypeScript's plan of it is no chain: it is the facts its builder holds
     in its own fields (the reason, the id, the checks, a description asked back). A host that keeps
     a rule as the steps it was written with has no such fields, and sends the steps (`plan.steps`);
     the kernel reads them into those facts, so that no host works out a second time what `rule()`
     replaces and `because()` sets
     ([bug 0738](../work/bugs/0738-the-family-reads-the-shared-rule-steps-six-ways.md)). The two
     forms are two writings of one rule, held to one meaning in the kernel: its reading of the steps
     is the translation, and a correspondence written as steps is judged as the same one written as
     facts. Nothing else is excepted: a fact said in both forms at once is refused by name.
   - Each recorded case's plan is written back as the rule in each host language, run, and its plan
     compared with the recorded one. This replay is the conformance gate of a host's builders, so a
     host cannot drift from what eess recorded.
   - Before a second host writes plans, the schema (`native/conformance/eess-plan-1.schema.json`)
     settles the four TypeScript-shaped parts (finding 6221). A regex is an ECMAScript pattern,
     written as its text and flags; a host's own pattern object is accepted only where the engine
     checks that its text means the same, and is otherwise refused by name. A caller's function's
     `source` is optional and named as JavaScript; another host sends none, so its functions are
     always called back. An argument omitted is absent, never `null`, and a host's own word for
     nothing is no value either: Python refuses an option given `None` where it is written, in every
     dialect, for a computed option that was lost would be another rule than was meant
     ([ADR-009](./009-agent-first-failure-surfaces.md); decided 2026-12-23). An argument check made at the
     call is the engine's, so every host gives the same error at the same call: eess-ts's checks
     still in TypeScript move into the engine before a second host writes eess-ts rules.
5. **What only Node can answer is refused by name in every other host.**
   - A type read by an eess-ts caller's function (`getType()`, `getSymbol()` and the others
     [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6
     sends to TypeScript's checker) and `haveReturnTypeMatching` are refused by name in a host that
     is not JavaScript. That host's eess-ts views are syntax only, generated from the engine's walk.
   - eess-mermaid's `mermaidParser()`, which asks the `mermaid` npm package whether a block parses,
     is refused by name in a host that is not JavaScript. There, eess's own native Mermaid grammar
     is the default.
   - Each is a refusal under
     [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5: it
     fails the run and says what to do instead. A host that is not JavaScript never starts Node,
     even where Node is installed, so a verdict never depends on what else a machine has.
6. **Each host has the seam's whole surface, one command, and the kernel's report.**
   - Each host's library exposes the seam's whole surface of
     [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 14,
     the host call-back included. Python's gains `judge_with` (finding 6223).
   - A host added under this decision has one command for every dialect, `eess check <rule
files…>`: it loads rule files of any dialect, ends every rule and the run on one engine handle,
     prints the kernel's report and exits with the kernel's code. (Amended 2026-12-23, with
     [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 82: it said
     "judges them on one engine handle". Each dialect judges on handles of its own; what must be one is
     the handle that ends a rule, which counts what comments waived.) In the host's test runner, `.check()` fails
     the test with the kernel's report. TypeScript's per-dialect commands (`eess-ts`,
     `eess-mermaid`) stand.

## Why this, and not the alternatives

- **Builders written by hand in each host.** About 460 items and 48 option shapes per host, roughly
  4,000 lines each at the prototype's rate, and every API change made once per host and tested once
  per host. 41 commits touched the builder classes in three months. [Plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) sized one Python
  dialect's hand-written builder at three tasks; eess-ts's 235 steps alone outweigh it.
- **Builders only for the host's own dialect,** as
  [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s "Out of scope"
  had it. A Python project would still need Node for its Markdown, Gherkin and Mermaid rules, which
  is what the owner's goal rules out.
- **A typed API into the engines for each host,** such as Rust builders calling the engines'
  internals with no plan. It makes each such host a second contract beside the plan, the drift the
  plan exists to prevent. A plan is about 300 bytes once per rule, so the JSON costs nothing
  measurable (finding 6222). Rust's builders write the plan and judge it in process through
  `judge_with`, with closures as the host (this refines finding 6216).
- **Calling Node when it is present** for a type read or `mermaidParser()`. The verdict would
  depend on what is installed on the machine, a hidden second path of the kind
  [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) rejected as a
  fallback. A refusal by name says what the rule needs.
- **The description as the source from today.** eess-ts's step bodies still build JavaScript, and
  the TypeScript builders still carry the docs and the type-level tests the published API is proven
  by. Extracting first keeps the published TypeScript API the reference until its bodies are empty.
- **Choosing a host for speed.** The same engine requests take as long from Python as from Node
  (finding 6222); a gate gets faster when its requests get cheaper or fewer, in every host.

## Consequences

- **A new host language costs about 10 to 14 tasks,** not the builders again: its library loader,
  its dispatcher of host calls, its adapter for the kernel's compiled predicates, its emitter, its
  runtime, its element views, its command line, its case replay, its packaging and its docs.
- **An API change is one edit,** to the TypeScript during phase 1, then regenerated. The gate fails
  until the descriptions and every host's generated builders follow. During phase 1, an API idea
  that starts in another host is written in TypeScript first.
- **Docs and type tests are emitted too.** The doc comments become docstrings and rustdoc; each
  step's return type in the description gives a host its type-level tests (`assert_type` under mypy
  `--strict` in Python; compiling in Rust; `tsc` in TypeScript). A guide's examples stay written by
  hand, per language.
- **Element views are emitted** from the dialects' TypeScript interfaces, as dataclasses in Python
  and `serde` structs in Rust. eess-ts's views outside Node are syntax only (clause 5).
- **A Python project gets every dialect from PyPI,** with no Node: [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) is amended to build
  the generator before its builder tasks, the Python builders of eess-md, eess-gherkin,
  eess-mermaid, eess-crossvalidate and eess-py, `judge_with` in the Python binding and one
  `eess check` command, and to prove them on a machine image without Node.
- **The eess-rs plan, not yet written** (finding 6216), takes the Rust emitter, runtime and views
  on the same descriptions.

## Open, for the owner

- **A C ABI library for the hosts that load one** (Go, Java, C# and Kotlin would share it: `judge`,
  `judge_with` with a call-back and its context, and `free`). It is a thin layer over strings, but
  it needs `unsafe` in a new crate, which eess admits only with the owner's agreement. Neither
  Python nor Rust needs it, so this is decided when the first such host is proposed, not here.

## Enforcement

Built by [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), as
amended, and by the eess-rs plan for Rust. A row waits for its task: `check:api`'s three (task 76) and
`py-no-node`'s (task 90) are built. Set from the tree on 2026-12-27: the case replay (clause 4), the
binding's call-back and the one command (clause 6) are `gated`; two rows stay `pending`, each saying
what is not there (the other argument checks of clause 4, and clause 5's refusal of a type read, which
comes with the first such host's eess-ts builders).

| Clause                                                                                                                            | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Status  |
| --------------------------------------------------------------------------------------------------------------------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------- |
| **1** — a project needs only its own language's toolchain                                                                         | 3    | per host, a CI job on a machine image without the other hosts' toolchains; for Python, a venv on an image with no Node, judging rules of eess-py, eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate written in Python, with Node's absence asserted ([plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 90): the `py-no-node` job of `.github/workflows/ci.yml` runs `native/ci/no_node.py`, which judges `corpus_rules.py` and `arch_rules.py` from the installed wheels and holds a planted violation of each dialect to be found                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | gated   |
| **1** — every host has builders for every dialect; a later host or dialect comes to all of them                                   | 1    | `npm run check:api` (`scripts/check-api.mjs`): a host with no generated builders for a dialect is a finding (`api/host-without-a-dialect`), unless the gate's `NOT_YET` names the combination with its home, a plan's task or what a plan's "Out of scope" says of it. The home is read: a plan that is not there or is closed, a task it lacks or has built, or words it does not have is a finding (`api/not-yet-without-a-home`), and so is a name there no longer needs (`api/not-yet-stale`); a fixture of each in `scripts/nonvacuity/bad-api.mjs`. Named today: Python's builders of eess-ts, and eess-py's TypeScript builders ([plan 1062](../work/plans/1062-eess-py-after-its-first-release.md), "Out of scope", where they stand since [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) closed). That a later host is added to the gate's hosts is review's                                                                                                                                                                                                                                                                                                                                                                                    | gated   |
| **2** — the generated builders are what the emitters write from the descriptions                                                  | 1    | `npm run check:api` (`scripts/check-api.mjs`) writes every generated file again from the checked-in descriptions and fails on a difference (`api/builder-differs`), with a fixture that edits one generated method (`scripts/nonvacuity/bad-api.mjs`); today the files are the Python builders of the kernel (`packages/core/python/src/eess/_builder.py`), of eess-md (`packages/md/python/src/eess_md/_builder.py`, and those of its two presets' modules), of eess-gherkin (`packages/gherkin/python/src/eess_gherkin/_builder.py`), of eess-mermaid (`packages/mermaid/python/src/eess_mermaid/_builder.py`), of eess-crossvalidate (`packages/crossvalidate/python/src/eess_crossvalidate/_builder.py`) and of eess-py (`packages/py/src/eess_py/_builder.py`), and how each spells what a plan names (`packages/py/src/eess_py/_steps.py`, and the file of that name beside each other builder)                                                                                                                                                                                                                                                                                                                                                                                                  | gated   |
| **2** — no builder method is written by hand in any host; what a host's runtime writes is in the description                      | 5    | review: no gate finds a builder written beside the generated ones. In part held: what eess-py's runtime writes of a rule, `check()`, `warn()` and `violations()`, is listed in `native/api/eess-py.json`, and `packages/py/tests/test_builder.py` holds that list to the runtime's class, both ways                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | manual  |
| **3** — in phase 1 the description equals TypeScript's builders                                                                   | 1    | `npm run check:api` (`scripts/check-api.mjs`) extracts each description again with TypeScript's checker (`scripts/api/extract.mjs`) and fails on a difference (`api/description-differs`) and on each form the extractor knows it cannot read (`api/not-read`), with fixtures of both (`scripts/nonvacuity/bad-api.mjs`). What it passes over without knowing is looked for by what reads no TypeScript: the built packages, each builder class's own members and each entry point's keys against the description (`scripts/api/built.test.mjs`), and the recorded plans, each name, role and argument against it (`scripts/api/api.test.mjs`). Neither sees a parameter's or an option's type that is wrong and that no recorded plan gives a value of. That a description is in the format is held by `native/crates/eess-seam/tests/seam/api_schema.rs`                                                                                                                                                                                                                                                                                                                                                                                                                                             | gated   |
| **3** — phase 2 starts when eess-ts's builder bodies are empty                                                                    | 5    | governance: the plan that empties them moves the source and changes the gate                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | manual  |
| **4** — each host's plans equal the recorded cases' plans, canonically                                                            | 2    | the case replay per host (`scripts/api/replay.mjs`): each recorded case's plan written back as the rule in the host language, run, and compared canonically, failing on a difference. Built for TypeScript, over the plans of eess-md, eess-gherkin, eess-mermaid and eess-ts (`scripts/api/replay.test.mjs`, in `check:api`), and for Python over the first three's (`scripts/api/replay-python.test.mjs`, in CI's `py-tests`); eess-crossvalidate's functions make no rule: its recorded calls are asked again from Python and find what they found (`packages/crossvalidate/python/tests/test_crossvalidate.py`). Python's of eess-ts come with its builders ([plan 1062](../work/plans/1062-eess-py-after-its-first-release.md), "Out of scope", where they stand since [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) closed)                                                                                                                                                                                                                                                                                                                                                                                                                       | gated   |
| **4** — the kernel's `rule` of a correspondence written as steps means what TypeScript's plan of facts means (amended 2026-12-28) | 2    | the kernel's own test under `cargo test`, in CI's native jobs (`native/crates/eess-kernel-native/tests/host_rule_refusals.rs`, `a_correspondence_written_as_steps_is_judged_as_the_one_written_as_facts`): one correspondence asked both ways, the same findings, the same evidence and the rule's id, reason and suggestion; beside it, each fact said in both forms at once is refused (`steps_and_the_context_they_are_answered_with_go_together`), and the request's two shapes are the schema's (`native/conformance/eess-plan-1.schema.json`, `eess-rule`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | gated   |
| **4** — the schema settles the regex, the function's `source`, absent arguments and argument checks                               | 2    | the seam's schema tests (`native/crates/eess-seam/tests/seam/plan_values.rs`, the schema `native/conformance/eess-plan-1.schema.json`): a regex the engine cannot read, its flags among it, refused by eess-ts, eess-mermaid and eess-md with its text and its step, and every recorded one read, a function taken with no `source`, an argument given as `null` refused in a plan of eess-py's, and every recorded plan taken. An argument check at the call is the engine's for a pattern: a host whose own patterns are not ECMAScript's asks the kernel of each as it is written (`patternFault`), held to CPython's own answers (`native/crates/eess-kernel-native/src/jsre/python.rs`) and asked by eess-py's `pattern()` (`packages/py/tests/test_patterns.py`), which refuses a compiled `re.Pattern` by name. An option given `None` is refused in Python by its name, in the reader every dialect's builder shares (`packages/core/python/tests/test_values.py`), and a rule that was green with one lost is red (`packages/py/tests/test_fail_closed.py`). Not there yet: the other argument checks (eess-ts's are partly in TypeScript, so its engine takes `areOfKind()` with no kind and passes: [bug 0867](../work/bugs/0867-a-kind-filter-with-no-kind-selects-nothing-and-passes.md)) | pending |
| **5** — a host that is not JavaScript refuses type reads and `mermaidParser()` by name and never starts Node                      | 2    | a test in each such host per refusal: the run fails with the refusal's name and remedy, and no process is started. Written for `mermaid_parser()` in Python (`packages/mermaid/python/tests/test_mermaid.py`); a type read's comes with the first such host's eess-ts builders                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | pending |
| **6** — each host's library has the seam's whole surface, the host call-back included                                             | 2    | in CI's `py-tests`: the Python binding's own tests of `judge_with`, `judge_texts` and `judge_texts_with` (`native/crates/eess-seam-python/tests/test_host_calls.py`): the calls Node's host was recorded with, the seam's host call-back cases (`native/crates/eess-seam/tests/seam/host_callback.rs`), what a function raises, and requests made while one runs; and that the extension has what its stub says (`native/crates/eess-seam-python/tests/test_wheel.py`). No test holds one host's surface to another's                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | gated   |
| **6** — one command for every dialect, printing the kernel's report and exiting with its code                                     | 2    | in CI's `py-tests`: one `eess check` over a rule file of eess-md's, one of eess-py's and one of eess-gherkin's, a function of the author's among the rules: one report, the kernel's count and exit, as JSON and as text (`packages/md/python/tests/test_md_judged.py`, `test_rule_files_of_several_dialects_are_one_run_and_one_report`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated   |
| Open: a C ABI library and its `unsafe`                                                                                            | 5    | the owner's decision when the first host that needs it is proposed                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | n/a     |
| Rationale: why not builders by hand, own-dialect builders, typed engine APIs, calling Node, or the source today                   | 5    | Context; the measurements are lab findings 6220 to 6223                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | n/a     |
