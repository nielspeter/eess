# Plan 1075: eess-crossvalidate's own rule in Python

## Status

- **State:** Done — built 2026-12-28 in one pull request into `eess-py-next`, its three pieces reviewed one after another, and closed with the third. Before that: Ready — group E of [plan 1062](../1062-eess-py-after-its-first-release.md), split out as
  that plan asks before any of it is Ready. Its three pieces are that plan's rows 120, 1 to 120, 3,
  each a pull request into `eess-py-next`.
- **Priority:** Medium — nothing here changes what a green run means. It is what an author cannot yet
  write in Python and is told so by name.
- **Effort:** Medium — [plan 0686](./0686-eess-py-the-python-dialect-on-the-native-engine.md)
  sized the three pieces at half a day, a day and a day.
- **Created:** 2026-12-28
- **Context:** the rest of task 120 of
  [plan 0686](./0686-eess-py-the-python-dialect-on-the-native-engine.md), whose entry under
  Progress sizes it. Its first part is built: `table_er_agree(entity=…)` and
  `scenario_citations_resolve(extract=…)`, asked through the runtime's one dispatcher
  (`packages/core/python/src/eess/_functions.py`).

## Problem

`correspondence()` is the rule eess-crossvalidate is named for: two selections, each identified by a
function of the author's, joined by a key, and held to be complete and to keep their relations. In
Python it is left out (`LEFT_OUT`, `scripts/api/python-layout.mjs`), and so are `files()` and the
`select()` of eess-md, eess-gherkin and eess-mermaid, which make its sides.

It is the kernel's own rule (`{"op": "rule"}`, `native/crates/eess-kernel-native/src/host_rule.rs`).
That operation answers findings and evidence, and no rule as the kernel's `terminal` takes one (its
id, its sentence, its exclusions). Every terminal of Python's ends on such an answer
(`packages/core/python/src/eess/_engine.py`, `reported`): the engine that judged the rule says what
it is filtered by, so that no exclusion is lost between two readers. TypeScript's builder keeps the
rule's reason, id and exclusions in its own fields and hands them to the terminal itself; Python's
keeps the steps as they were written and has no second reader of them.

## Decisions

- **The rule's steps are read by the kernel, once.** A kernel rule's plan may hold `steps`: the
  rule's steps after its head, as its chain writes them. The kernel reads them with the reader the
  family has for the steps every builder shares (`read_rule_steps`,
  `native/crates/eess-kernel-native/src/recorded_rule.rs`), and they say what TypeScript's plan says
  as facts (`reason`, `id`, `suggestion`, `docs`, `expectEmpty`), the correspondence's `checks`
  (`beComplete()`, `preserveRelations()`), and what the filters read (`excluding()`,
  `expectAllExcluded()`). The other way, Python working those out of its steps and writing them into
  the plan as facts, would be a second reading of what `rule()` replaces and `because()` sets.
- **This is an exception to [ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md)
  clause 4**, which says a host's builder writes the plan TypeScript's builder writes for the same
  rule, and it is recorded there as an amendment of 2026-12-28, for the owner's word when this branch
  goes to `main`. For this one operation the two hosts write two forms: TypeScript's plan is facts
  read off its builder's fields, with `describe` asked back and `checks`; Python's is `steps`. They
  are held to one meaning in the kernel: `written()` (`native/crates/eess-kernel-native/src/host_rule.rs`)
  is the translation of the one into the other, and the test
  `a_correspondence_written_as_steps_is_judged_as_the_one_written_as_facts` is its proof.
- **`steps` and `"context": true` go together, and a fact is said once.** A plan with steps is
  answered as every dialect's engine answers `"context": true` (`terminal_answer`: the receipt before
  the filters and the rule they filter by, `RuleContext::said`). A request that asks for the context
  of a plan with no steps, steps with no context asked, steps beside a fact they say (its `describe` among
  them), and steps with `select` or `collect` are each refused by name: nothing is answered that leaves an exclusion out.
- **Steps are read of a correspondence alone.** A builder that extends the kernel's `RuleBuilder`
  outside eess (`rule`, `collected`) is written in TypeScript only; its plan with steps is refused by
  name.
- **The words are the request's host's** (`Words::of_host`), as in every dialect's engine: a finding
  of the kernel's own (nothing examined, a declaration the selection breaks) names what to write in
  Python's spelling. A request with no `host` is said in TypeScript's, as before.
- **A request TypeScript writes is answered as it was.** It has no `steps`, no `context` and no
  `host`, and none of its recorded cases moves.

## Piece 1 — the seam (row 120, 1)

Rust only. `host_rule::answer_read` takes the request; `steps` read into the plan's facts and
checks; the answer with its context; the words of the request's host; the schema's `eess-rule` and
its answer (`native/conformance/eess-plan-1.schema.json`).

## Piece 2 — the kernel's rule in Python (row 120, 2)

A selection (`elements`, `label`, `identify`); `correspondence(left=, right=, key_by=, match_by=,
suggest=)` with `be_complete()` and `preserve_relations()`; the calls the kernel asks (`identify`,
`key`, `match`, `suggest`, `relations`) in the runtime's dispatcher, each with what a wrong answer
refuses; `files()` in `eess_crossvalidate`. A function's answer of another kind is refused as
[bug 1040](../../bugs/fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) has it.
The row of an ADR's Enforcement table for "no document is passed over for it".

## Piece 3 — a side that is a rule's selection (row 120, 3)

`select()` of eess-md, eess-gherkin and eess-mermaid in Python, out of `LEFT_OUT`.

## Files changed

| piece | files                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1     | `native/crates/eess-kernel-native/src/host_rule.rs`, `tests/host_rule_refusals.rs`; `native/crates/eess-seam/src/kernel.rs`, `tests/seam/kernel.rs`; `native/conformance/eess-plan-1.schema.json`                                                                                                                                                                                                                                                                                                      |
| 2     | `packages/core/python/src/eess/` (the hook, the dispatcher, the generated builder); `packages/crossvalidate/python/`; each dialect's `__init__.py`; `scripts/api/` (the layout, the emitter, the words, the extractor); `packages/crossvalidate/tests/fixtures/a-correspondence`; `docs/python.md`; the Enforcement tables of [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) and [ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md) |
| 3     | `packages/md/python/`, `packages/gherkin/python/`, `packages/mermaid/python/`; `scripts/api/python-layout.mjs`                                                                                                                                                                                                                                                                                                                                                                                         |

## Test inventory

| piece | test                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1     | red first, through the seam's `judge_with`: a correspondence asked with its context answers a line with no rule. Then the seam's test of the answer with its context, held to the schema; the kernel's tests of each refusal and of the steps read; the kernel's recorded cases and the seam's test of a host rule as TypeScript asks it, unchanged; each deciding branch broken in place once, and red                                             |
| 2     | red first, as task 117's: whatever a function of the five raises, and an answer of another kind, refuses the rule by name through `check()`, `warn()` and `violations()`, at each of the ten places a function stands; through `eess check`, which ends on the same dispatcher, `identify` in three forms and `match_by` in one; each call with its twin in TypeScript over the same files, held to one file of answers that TypeScript's run wrote |
| 3     | each `select()` with its twin in TypeScript, as a side of one correspondence                                                                                                                                                                                                                                                                                                                                                                        |

## Out of scope

- A builder extending the kernel's `RuleBuilder` in Python (`rule`, `collected`).
- eess-ts's Python builders, and so a side that is eess-ts's selection:
  [plan 1062](../1062-eess-py-after-its-first-release.md), "Out of scope".
- Moving the dialects' own readers of the shared steps onto `read_rule_steps`:
  [bug 0738](../../bugs/0738-the-family-reads-the-shared-rule-steps-six-ways.md).

## Progress

- [x] Piece 1 — the seam (2026-12-28). `host_rule::answer_read` takes the request where `judge_read`
      took its plan: a correspondence's `steps` are read once, by `read_rule_steps`, into the facts and
      the checks that a plan of TypeScript's says, and the request is answered with the receipt before
      the filters and the rule they filter by (`terminal_answer`), in the words of its `host`.
      **Red first**, through the seam's `judge_with`: asked with its steps and its context, the kernel
      read neither, so a correspondence with a `beComplete()` asserted nothing and was answered
      "examined zero units" under no id, telling its author to write `.expectEmpty()`. **Handed on
      unread**, the kernel's `terminal` fails by the finding under the rule's id and reason, and passes
      where the rule's `excluding()` waives it. **Refused by name:** the context of a plan with no
      steps, steps with no context asked, steps of a `rule` or a `collected`, steps with `select` or
      `collect`, steps beside a fact they say, a step that is none of a correspondence's (`that()`,
      `and()`, any other), and a check given what nothing reads. **`should()` is a correspondence's
      marker**, so it is taken out before the shared reader, whose `should()` is a rule builder's and
      takes the reason back from `rule()`. **Measured:** twenty-six branches broken in place once,
      each red in the kernel's `tests/host_rule_refusals.rs`; one has no row, for no correspondence
      reaches it (a finding the host answered by its count alone, which only a `rule` or a
      `collected` gives). A request of TypeScript's has no steps, no context and no host: the kernel's
      recorded cases and the seam's replay of them against stock, the seam's own test of a host rule,
      and the TypeScript suites of the kernel (380 tests) and of eess-crossvalidate (359) on a library
      built of this tree were run after the change and are green, none of them edited.
- [x] Piece 2 — the kernel's rule in Python (2026-12-28). `correspondence(left=, right=, key_by=, match_by=, suggest=)`
      with `be_complete()` and `preserve_relations()` is generated from the kernel's description
      (`packages/core/python/src/eess/_builder.py`): a class for each place, each of its two sides' elements
      (`Correspondence[L, R]`), and a correspondence with no check has no terminal. Its hook is written by hand
      (`packages/core/python/src/eess/_kernel.py`): the request of piece 1, and which function a call of the kernel's
      means. `files()` is written by hand (`packages/crossvalidate/python/src/eess_crossvalidate/_files.py`), and
      `LEFT_OUT` says so. **In the dispatcher, one way more** (`Reader.asks`, `Answering.applied`): the kernel's calls
      name what they ask (`identify`, `key`, `match`, `suggest`, `relations`) and no function, so the hook says which
      one, and it is then called, held and refused as every plain function is. **Each answer is held to its place
      before the kernel reads it.** Measured with the checks taken out: a `match_by` that answers `"yes"` or `None`
      is read by the kernel as "no match", in silence (TypeScript reads it by its truth); a line of `identify`
      that is a text is dropped; a key, a suggestion and relations of another kind are refused, but as
      `rule-kind-not-ported`, which names nothing of the author's. **Red first:** `packages/crossvalidate/python/tests/test_correspondence.py`
      imported nothing before the change; each of the ten places a function stands is asked with six things raised,
      `CannotJudge`, a coroutine and answers of another kind, through `check()`, `warn()` and `violations()`;
      `eess check`, which ends on the same dispatcher, is asked of `identify` in three forms and of a `match_by`
      that answers `"yes"`; twenty branches of the Python half broken in place once, each red. **Python beside
      TypeScript:** fifteen rules written in both over `packages/crossvalidate/tests/fixtures/a-correspondence`, held
      to one file of answers that TypeScript's run wrote, fourteen of which find something; CI runs Python's half
      when TypeScript's changes. **The kinds:** `beComplete()` and `preserveRelations()` are conditions in the
      kernel's description, read from the source (a step that adds to the builder's checks), so `KINDLESS` fell
      from 20 to 18. `SelectionDict` and `ElementInfo` are `eess`'s, and eess-md takes them from there. The row for
      "no element, document or line is passed over for it" is in
      [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s table, clause 6.
      **Decided, and said to the author:** what `identify` answers is what a finding says of an element, and eess
      holds nothing to compare it with, so a file or a line named wrongly is shown as named
      (`docs/python.md`, the docstring). **After the review of piece 1:** a plan of steps that describes itself is
      refused, the schema says "steps and context together", `native/conformance/SCHEMA.md` names the three shapes
      now refused, and the exception to [ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md) clause 4
      is in that ADR.
- [x] Piece 3 — a side that is a rule's selection (2026-12-28). `select(label=, identify=)` stands among the filters
      of each rule of eess-md, eess-gherkin and eess-mermaid in Python, generated from the kernel's description of
      `RuleBuilder.select` with the builder's own element in its types, and out of `LEFT_OUT`. One half is the
      runtime's (`Chain._selected`): the dialect's engine is asked what the filters admit, with each filter of the
      author's asked back as a rule's is, and the records are handed back with the author's label and function. The
      other is each dialect's hook (`Dialect.selecting`, `Dialect.selected`): eess-md asks its engine's `select`,
      and eess-gherkin and eess-mermaid their `rule` with `select`, as TypeScript's do. Nothing is judged. **Never
      short in silence:** a filter that raises, answers no `bool`, or cannot judge an element refuses the selection
      by name, and an answer that says not both the elements and whether the source loaded nothing is a fault.
      **Not on eess-md's code blocks** (`NOT_SELECTED`): its engine selects none, and a step that always refuses is
      no step. **Each with its twin in TypeScript:** four rules more in the one file of answers, the links, the
      documents and the sections of a corpus, the scenarios with a tag and the classes of a diagram, each as a side;
      nineteen rules in all, seventeen of which find something, and the fifteen answers written before did not
      move. Nine branches of `select()` broken in place once, each red. Engine and seam were not touched.
