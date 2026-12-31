# Proposal 046 — py: a call inside the functions a rule selects

**State:** Draft — filed 2026-12-30, not reviewed, no ruling. Surveyed in eess-py's builders and engine, eess-ts and the records; what eess-ts and the stopgap answer was run; no design spiked.
**Priority:** Medium — a missing capability and no false green; the shape "a function of this kind does not call that" is eess-ts's most ordinary rule. **No project has asked for it in these words**; the nearest asks are A, B and E of [proposal 042](./042-py-five-things-a-rule-cannot-yet-say.md).
**Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30.
**Affects:** `eess-py` (`functions(…).should()`) and its engine. Nothing in the kernel.

## Problem

eess-py can forbid a call in a folder and can select functions, and cannot put the two together: "no `async` function calls `time.sleep`", "every endpoint calls
`authorize`", "a function marked as a task opens no connection of its own".

## Evidence

**The survey, 2026-12-30**, on eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13). `functions(p).should()` offers `have_type_hints`, `not_have_type_hints`, `not_exist`, `satisfy` and the two
declarations; `calls(p).that()` offers `call`, `reside_in` and `do_not_reside_in`. `functions(p).should().not_call` and `calls(p).that().are_async` are each an
`AttributeError`. The author's `Function` has no calls and no body.

**What can be written today**, over one file with a function of each kind:

| the function                                                                          | `calls(p)` … `not_call("time.sleep")` | by hand, on `async` functions                  |
| ------------------------------------------------------------------------------------- | ------------------------------------- | ---------------------------------------------- |
| `async def direct`: `time.sleep(1)`                                                   | finds                                 | finds                                          |
| `async def renamed`: `pause(1)`, from `from time import sleep as pause`               | finds                                 | **misses**                                     |
| `def plain`: `time.sleep(1)`                                                          | finds, and the rule does not mean it  | passes                                         |
| `async def handed_over`: `def work(): time.sleep(1)`, `await asyncio.to_thread(work)` | finds, and it is the right way        | **finds, and it is the right way**             |
| `async def in_place`: `[time.sleep(n) for n in range(3)]`                             | finds                                 | finds                                          |
| `async def by_default(n=time.sleep(0))`                                               | finds                                 | finds, and it runs when the module is imported |

"By hand" is `satisfy()` with a function of ten lines that opens `f.file`, parses it with Python's `ast`, finds the function by its line and walks it. It needs no
promise from eess-py, and it loses what the engine knows of names (row 2).

**What eess-ts does.** `functions(p).that().areAsync().should().notContain(call('sleepSync'))` on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm, TypeScript 5.9, Node 24) reports the call directly in the body, in an arrow
function handed to `forEach`, in a named function inside, in one handed to `setTimeout`, in a parameter's default, and in a method: whatever is written between
the function's first and last character is its own.

**What the engine has.** It lists each call with its place and what its name resolves to, and each `def` with its line; a call does not say which `def` holds it.
For `except` handlers it has answered the question below once: what a handler "runs" leaves out "the functions and lambdas it defines"
(`native/crates/eess-py-native/src/facts.rs:321`), and a handler does say which function it is in.

## Proposed API

A shape to argue with, not a design:

```python
functions(p).that().are_async().should().not_call("time.sleep", "requests.get")
functions(p).that().have_decorator("app.api.endpoint").should().call("app.auth.authorize")
```

- The names are read as `calls(p).should().not_call(…)` reads them: through imports, aliases and the project's own modules; a name that names nothing fails the rule.
- The finding of `not_call` is at the call and names the function; the finding of `call` is at the function.
- **A call belongs to the innermost function that runs it**, which is the recommendation of this proposal on its main question, below.

## How it stands to the two tasks that are Held

[plan 1062](../plans/1062-eess-py-after-its-first-release.md) holds both: 104b is `.node`, Python's own syntax tree on `Function` and `Call`, and 110 is the question "how does an author ask what a name in a body
means". Both are Held until "a rule from an adopter's own documents that needs a function's body" ([proposal 035](./035-py-whether-a-records-node-is-promised.md)).

This needs neither. Its answer is a word whose meaning the engine settles, names and all, and no tree is handed out. It unholds neither, for no adopter's rule is
behind it. What it takes away from them: the commonest reason to want a body would have a word, and what is left to 104b is what no word says.

## Alternatives considered

- **A filter on calls:** `calls(p).that().call("time.sleep").and_().are_in(functions(p).that().are_async()).should().not_exist()`. It says the ban and never "every endpoint calls `authorize`".
- **A field `calls` on `Function`** for the author's own function, each by the name it resolves to. Cheaper, and the first rule to need more than a name would use it. It could come first, or beside.
- **eess-ts's words, `contain(call(…))` and `not_contain(call(…))`.** In Python `call(…)` is a step and no value; eess-py has had `not_call` since its first release.
- **The recipe on the page**, the ten lines above, with its two faults said.

## Acceptance criteria

- The six rows above, by the reading that is chosen; each is a break class of its own, for the wrong reading passes or reds exactly one of them.
- **A call whose name is not known, in a selected function, is a cause**, as in `not_call` today ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
- **`call(…)` over a function that calls nothing is a finding**, and over a function whose one candidate is not known is a cause, never a pass.
- **The count** is of the functions selected; a rule that selects none says so.
- Recorded by the oracle on each Python eess-py claims, with a sabotage row for each branch that decides.

## Open questions

- **What a nested function counts as.** Two readings. _All that is written inside_ is eess-ts's, and one word would mean one thing in the family. It reds
  `handed_over`, which is how a blocking call is made right in Python. _What the function runs itself_ is what eess-py says of a handler; a nested `def` or a `lambda` is then
  a function of its own, which `functions(p)` selects by itself, and a nested helper that is called in place passes. The recommendation is the second, with the guide saying
  what it passes over. A `lambda` is no element of `functions(p)` today, so a call in one would be judged by nobody: that has to be settled with it.
- **What is evaluated where:** a comprehension runs in place and a generator expression later; a decorator and a parameter's default run when the `def` is met, so
  they are the outer scope's; a class body in a function runs in place. Python decides each, and the oracle can say it.
- **The words.** `call` is a filter on `calls(p)` and would be a condition here ([ADR-023](../../adr/023-a-predicate-and-a-condition-that-share-a-word.md) on a word of two kinds, and [ADR-003](../../adr/003-fluent-builder-dsl.md)).
- Whether a function passed by its name (`await asyncio.to_thread(time.sleep, 1)`) is a call. It is not one as written, and `not_call` passes it today.

## Scope

Calls written in the selected functions. Not: what a function reaches through the functions it calls (ask E of [proposal 042](./042-py-five-things-a-rule-cannot-yet-say.md)), a call's arguments
([plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)), or a call inside the methods of a selected class, which would follow from [proposal 045](./045-py-a-class-is-a-subject-of-its-own.md).
