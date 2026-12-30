# [Spike 1123](./1123-what-a-rule-across-the-language-boundary-is-and-what-building-it-costs.md): what a rule across the language boundary is, and what building it costs

Run 2026-12-28, time-boxed to four hours (it used about two and a half), on `spike-across-the-language-boundary`, cut
from `main` at 4d5163d57. No product code: it brings a design back for a decision. The owner, told the same day that
eess-ts and eess-py run side by side in one repository and that nothing holds a rule across the two languages, answered
"Rules across the language boundary - well lets explore". So this is an exploration the owner asked for, and nothing
here is a decided feature. The question: what such a rule is in eess, what real projects would hold with it, and what
building it costs.

**Answer: the kernel already has the rule, and it does not know what a language is.** A `correspondence()` is two
lists the host holds, each element named by a function of the author's, joined by a key; which engine selected a side
is nothing the kernel reads. Measured on this tree: a selection of eess-ts's engine and one of eess-py's, asked in one
Python process, were joined by the kernel's rule and found what was planted, in under a second. What is missing is
all on the hosts' side: no host has builders of both dialects, and eess-py's builder has no `select()`, though its
engine answers one. **And most of what two real repositories state across the boundary needs no rule with two engines
at all.** Of 69 statements read in them, 28 are a name both sides spell alike and 10 are a contract with a document in
the middle; for both kinds each language can be held to one document by its own dialect, in its own host. The
TypeScript half of that can be written today with the released packages (run below). **Recommended: the document in
the middle first, as an example and no new API; then `select()` on eess-py's rules; the rule with two engines only
after [plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md), where it costs the kernel
nothing more.** Python builders of eess-ts are not asked for by this evidence.

## What the records decide, and what they do not

Decided:

1. **The rule is the kernel's, and its elements are the host's.** `correspondence()` is the kernel's own rule
   (`native/crates/eess-kernel-native/src/host_rule.rs`: "An element is its index in the list the host holds"); every
   function of the author's (`identify`, a key, `matchBy`, `suggest`, a relation) is called back on the host
   ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6). The kernel
   takes facts, not projects ([ADR-013](../../adr/013-the-kernel-takes-the-fact-not-the-project.md)): a side says
   whether its source loaded nothing, and nothing else of where it came from.
2. **A side is a rule's selection, or a list of the author's own.**
   [Plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md) built `correspondence(left=, right=,
key_by=, match_by=, suggest=)` in Python with `select(label=, identify=)` on eess-md's, eess-gherkin's and
   eess-mermaid's rules, and its layout says of a selection: "a rule's `select()` makes one, and a list of the author's
   own is one too" (`scripts/api/python-layout.mjs`). It names as out of scope "a side that is eess-ts's selection".
3. **Every host is to write every dialect** ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)
   clause 1), and two combinations are named as missing, each with its home (`NOT_YET`, `scripts/check-api.mjs`):
   TypeScript's builders of eess-py ([plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md),
   Draft, which first needs a decision on who reads the interpreter when the host is not Python), and Python's builders
   of eess-ts ([plan 1062](../plans/1062-eess-py-after-its-first-release.md), "Out of scope": they wait for eess-ts's
   syntax-only views and for its argument checks to move into the engine; "a project with TypeScript code has Node
   already").
4. **A host that is not JavaScript reads no type and starts no Node**
   ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5).
5. **Source is read as written, never evaluated**
   ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7, as
   [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md) applies it to a call's
   arguments: "A value that is a name says the name and not what it holds"), and what cannot be judged is a cause,
   never a pass ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
6. **A shape ships as an example, not as a preset**
   ([ADR-022](../../adr/022-eess-mds-root-fixes-no-documents-shape.md)).

Not decided by any record: that a rule may have sides from two languages; which host writes it; what an element is
when its key cannot be read (a route built from parts); and whether eess says anything about a generated file.

## Method

- **The evidence: two repositories that hold both languages**, read and not changed: the first Python adopter (Python
  services, TypeScript packages and tooling, contract packages with a schema in the middle, decision records) and a
  second Python adopter (a Python web service and a TypeScript site, a contract document written by the service and
  types generated from it, decision records, eess-py rules). In each: every decision record that touches the boundary,
  the documents, how the generated code is made and what checks it, the routes, the calls, and the names written on
  both sides. Each statement found was noted with where it stands, what holds it today, and its kind. Nothing of
  either repository is in this record: the cases below are in generic words, with invented names.
- **"Held" has three values here.** _Across_: one check that runs in CI reads both sides, or holds both to one
  document. _Apart_: each side, or one side, is checked, never against the other. _Not_: nothing, or review. Nothing
  was run in either repository, so "held" means the check exists, not that it was seen red.
- **This tree, built**: the Python wheels of 4d5163d57 (`native/crates/eess-seam-python/wheels.py --profile
binding-quick --only platform --only py`, 706 s at four cores; built again after `eess-py-next` was merged in, at 456b8fcf8, 341 s, for the run under "The reproductions"), installed by copy into a scratch environment on
  CPython 3.13. A throwaway script asked both engines through the one library and joined the answers with `eess`'s
  `correspondence()`. It is under "The reproductions".
- **The released packages**, from npm, in a scratch folder: `@nielspeter/eess-ts` 1.0.7 and
  `@nielspeter/eess-crossvalidate` 1.0.6 on Node 24.22.0, one rule file through `eess-ts check`.
- **Read, not run**: the seam's requests (`native/conformance/eess-plan-1.schema.json`), eess-py's and eess-ts's
  descriptions (`native/api/eess-py.json`, `native/api/eess-ts.json`), the Python runtime's selection
  (`packages/core/python/src/eess/_runtime.py`, `Chain._selected`).

## The evidence: what two projects state across the boundary

69 statements, 34 in the first adopter and 35 in the second.

| Kind                                                     | What it is, in an invented example                                                                                                                                                                                       | First | Second | Both | Held across | Held apart, or partly | Not held |
| -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- | ------ | ---- | ----------- | --------------------- | -------- |
| a. A contract with a document in the middle              | The service's models, a schema document, the site's generated types; "the generated files equal what the schema generates"; "a contract has one version, in three manifests"                                             | 7     | 3      | 10   | 3           | 4                     | 3        |
| b. A name both sides spell alike                         | A header `X-Depot-Session` set by the site and read by the service; a route `/orders/{id}/notes`; the role `clerk`; an error code; an event name of a stream; a column name the site reads off a table the service sends | 13    | 15     | 28   | 0           | 10                    | 18       |
| c. A set that must correspond                            | Every path the site calls is a route of the service; every route has a caller or is declared unused; every setting the local stack gives a service is a field of its settings; every value of an enumeration is handled  | 3     | 5      | 8    | 2           | 3                     | 3        |
| d. A layering statement that spans both                  | The browser's code calls only the site's own routes, never the service; the service's address and its token are read in one module; both sides take the contract's types and write no copy; no app imports another app   | 8     | 6      | 14   | 1           | 6                     | 7        |
| e. A number or a fact both restate (not in the brief)    | For example: a title is at most 80 characters, said in the service's model and again in the site's form; a cookie lives as long as the session it names; what a page of the site promises of a plan                      | 0     | 4      | 4    | 0           | 0                     | 4        |
| f. A behaviour or a procedure (not in the brief)         | For example: the site shows a notice before a download the service allows; a change that removes a field is deployed on both sides together                                                                              | 0     | 2      | 2    | 0           | 0                     | 2        |
| Other: one rule in two vocabularies; the workspace's own | The list of libraries no app may import, once for Python's linter and once for eess-ts; a folder with both manifests is in both workspaces                                                                               | 3     | 0      | 3    | 1           | 1                     | 1        |
| **All**                                                  |                                                                                                                                                                                                                          | 34    | 35     | 69   | 7           | 24                    | 38       |

What the counts say:

- **The four kinds of the brief are confirmed, and b is the largest**: 28 of 69, and the least held: none of the 28
  is held across, 18 by nothing. Two kinds were not foreseen: a number both sides restate (e), and a behaviour (f),
  which no static rule reaches.
- **All seven statements held across are the first adopter's, by tooling it wrote itself**: it generates again and
  compares (kind a, and "never edited by hand" with it), holds both sides to files both read, and in one case reads
  Python source as text to hold a set of names its TypeScript tooling passes. That last one is a rule across the
  boundary, written without eess, in one direction only.
- **In the second adopter nothing is held across.** Its contract is generated by hand in two steps, and no check
  generates again and compares. No generated client makes the calls: every path the site calls is written by hand, most
  of them as templates with a hole, against route declarations that are each one plain literal. All match today, by
  reading.
- **Kind b splits in three.** (1) The name is in the contract document, and the code spells it again instead of
  using the generated name: 4 statements in the second adopter. (2) The name is in no document. (3) The two sides do
  not spell it alike on purpose, and something between them joins the two (a deployment file, say, or a rewrite of a
  path): 3 statements. The third needs a mapping that someone declares, not equal spelling.
- **Drift was found by reading.** Reading the second adopter's two sides against each other for this inventory found
  five places where they no longer agree, each of kind b or e and each plain text on both sides. They are what such
  rules would find.
- **Kind d needs no rule with two engines in either repository.** Each of its 14 statements is one sentence over two
  rules, each in its own dialect ("the browser's code does not import the server's helper" is eess-ts's alone; "no app
  imports another" is one rule for each language; both are examples), or it is a matter of deployment or of data flow. What it asks of
  eess is that one decision record can name rules of two rule files in two hosts and be held to both, which the second
  adopter does today for its Python rules with eess-md and its own conditions.
- **The first adopter has almost no TypeScript that calls Python yet.** Its generated types are imported by nothing
  but their own tests, and its real callers are plain JavaScript outside every workspace, which no check reads. So its unheld statements of kind b are mostly between tooling, configuration and Python, not between a site
  and a service.

How readable the two sides are, which decides what a rule could honestly say: route declarations are plain literals in
the second adopter and computed in the first (a prefix built from a version and added to a literal: for example
`PREFIX + "/items"`, an invented fragment); the site's paths are mostly templates; headers, codes and event names are
plain literals on both sides; some names are derived by a library, and some stand inside a query's text.

## Measured: what eess has

| What                                                                                            | State on `main`                                                                                                                                                                                                                                                                                                                       | How known |
| ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------- |
| The kernel's rule over two lists of any origin                                                  | There, in both hosts (TypeScript since the family's start; Python since [plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md))                                                                                                                                                                               | run       |
| One library with every engine                                                                   | There: the Python wheel holds eess-ts's engine too. A request `{"dialect": "eess-ts", "op": "rule", "select": true}` sent from Python is answered                                                                                                                                                                                     | run       |
| eess-ts `select()` in TypeScript                                                                | There, for `calls()`, `modules()`, `classes()`, `types()`, `functions()` and `jsxElements()`; each element is a view the author reads                                                                                                                                                                                                 | run       |
| What eess-ts's engine sends of a call                                                           | The object and the method it is called on, and each argument that is one plain string literal, as written; none for a template with a hole, a name or a sum (`"args": [["'/orders'", "'/orders'"]]`, `"args": [null]`), beside the file's view                                                                                        | run       |
| eess-py's engine answering `select`                                                             | There: `{"element", "file", "line"}` for each element the filters keep, and a refusal where one cannot be judged or a glob is dead ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 6)                                                                                                             | run       |
| eess-py `select()` in Python's builder                                                          | Not there: `native/api/eess-py.json` has no such step, and the dialect's hook answers "this dialect's engine selects no elements for a correspondence"                                                                                                                                                                                | read      |
| A route's path on the Python side                                                               | The engine holds a decorator's text (`facts::Def.decorators`) and sends none of it: a `Function` has no decorators, and a call has no arguments until [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), which says "A decorator that is called (`@app.route("/")`) has those it writes" | read      |
| `have_decorator` naming a route's decorator                                                     | There: `have_decorator("depot.routing.router.get")` selected the handlers decorated `@router.get(…)`, the object named where a module binds it                                                                                                                                                                                        | run       |
| A host with builders of both dialects                                                           | None. TypeScript has eess-ts's and not eess-py's; Python has eess-py's and not eess-ts's (`NOT_YET`)                                                                                                                                                                                                                                  | read      |
| eess-ts without types                                                                           | Counted by name, not by reading each: of its 252 builder methods about 10 name a type (`haveReturnTypeMatching`, `acceptParameterOfType`, `onlyHaveTypeImportsFrom` and the like), and of its 261 exported functions about 20; the rest read syntax. A selection of calls, modules or classes asks no checker                         | read      |
| A string literal, a class, a setting's field as a subject of eess-py                            | Not there. A subject for a text in the code is ask D of [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md), filed and not reviewed; classes are its ask C                                                                                                                                                       | read      |
| A document that is neither Markdown, Gherkin nor Mermaid (a JSON schema, a YAML file) as a side | No dialect reads one. The rule file reads it with its own language and hands the list over, as a side written by hand                                                                                                                                                                                                                 | run       |
| A file of JavaScript outside every `tsconfig.json`                                              | Not read by eess-ts, whose project is a `tsconfig.json`                                                                                                                                                                                                                                                                               | read      |

**The prototype, in one paragraph.** An invented shop: a site whose module calls `api.get('/orders')` and four more,
one of them a route the service renamed, two of them built from parts; a service with five handlers under
`@router.get("…")` and `@router.post("…")`, one of which nothing calls. From one Python process, on the library of
this tree: eess-ts's engine selected the calls (asked as raw JSON, for Python has no builder of it); eess-py's engine
selected the handlers (its builder's own request, with `select` set by the script); the script read each handler's
path with Python's own `ast`, for the engine sends none; `correspondence(left=, right=).should().be_complete()` found
the renamed route from the site's side and the uncalled route from the service's side, each with its file and line,
under the rule's id and reason. 0.9 s. So the two selections meet at the seam today, and nothing in the kernel or in
either engine has to change for them to.

**It also showed the lie.** The two calls whose path is built from parts (a template with a hole; a name added to a
literal) could not be keyed, and the script left them out. The rule then said of two routes that they have no caller,
and both have one. Leaving out what cannot be read is a false finding in one direction and, in the other, a false
pass: the call nobody judged is the one that may name a route that is gone.

## The designs

### A. The document in the middle

Each language is held to one document by its own dialect, in its own host; no rule has two engines. The document is
the contract where there is one (the schema's paths, its enumerations, its headers), and where there is none it is a
table the project writes: the names both sides share, once, in a decision record or beside it.

- **TypeScript's half exists.** A side is the site's calls (`calls(p).that().onObject('api').select(…)`), the other a
  list the rule file reads from the document. Run on the released packages: it found the renamed route, and the two
  paths built from parts, which the rule file chose to name as findings.
- **Python's half waits for `select()` on eess-py's rules**, and for the path it waits on
  [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md); until then the author's
  function reads it with `ast`, as the prototype did. With a table in Markdown the other side is eess-md's `rows`,
  whose `select()` both hosts have.
- **What it holds of the evidence**: kind a's "the code uses the contract's names" (the 4 names of the second adopter
  that are in the document and written again), kind b wherever the two sides spell alike (all but the three that need a mapping), and kind c where
  the set is in the document (the routes). It does not hold "the document equals what the code generates", which is
  the generator's to say (below).
- **Its cost to an adopter**: where no document exists, one more thing to keep, though it is the thing a decision
  record wants to say anyway. Its gain: each half fails in the language whose author can mend it, and a project needs
  no host with two dialects.

### B. One rule, two engines

`correspondence()` with a side from each dialect, in a host that has builders of both.

- **In TypeScript**: after [plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md) gives it
  eess-py's builders, with `select()` in eess-py's description. The kernel's part is there.
- **In Python**: after Python has builders of eess-ts, which no plan builds and which need views of eess-ts's elements
  with no checker behind them.
- **What it adds to A**: nothing has to be written down a third time; and kind c without a document (every setting
  the stack passes is a field of the service's settings), which needs subjects eess-py does not have (a class's
  fields).
- **What it must decide first**: what an element is when its key cannot be read. Today a key function that raises
  `CannotJudge` ends the whole rule by name
  (the docstring of `correspondence`, `packages/core/python/src/eess/_builder.py:224`, generated from
  `scripts/api/python-words.mjs:151`: "what it raises, `CannotJudge` too, and an answer of another kind end the rule
  with an error that names the function"), which is fail closed and is also the end of the rule for a site most of
  whose paths are templates. The honest middle is the prototype's lesson: an element that cannot be keyed is a cause, it
  fails "every call is a route" for itself, and it makes "every route has a caller" undecided as a whole.

### C. A selection written to a file

Each language's rule file writes its selection as JSON, and one host reads the other's file as a side written by
hand. It needs no builder of a second dialect. It is not recommended: the verdict would rest on a file another run
wrote, and a file left from yesterday is a green about yesterday's code. Holding it fresh needs what the family has
for no file today, and it would be a decision of its own.

## The smallest thing that would be real

The statement that is most common and least held is kind b, and its plainest case, in both repositories, is the path:
**the site calls only routes the service declares.** In the second adopter every such path is written by hand, and nothing holds
it before the site runs.

Its rule, in the host that can write it first (TypeScript, today, design A), with invented names:

```ts
const site = calls(p)
  .that()
  .onObject('api')
  .select({ label: 'a call of the site', identify: (call) => named(call) })
const declared = operationsOf(JSON.parse(readFileSync('docs/contract.json', 'utf8')))

export default [
  correspondence({
    left: site,
    right: { elements: declared, label: 'an operation of the contract', identify: (o) => o },
  })
    .should()
    .beComplete({ direction: 'left-to-right' })
    .rule({ id: 'shop/site-calls-are-in-the-contract' })
    .because('the site calls only what the contract declares'),
]
```

- **The left side** selects the calls on the one object that speaks to the service. `named` is the author's: the
  method and the first argument, where that is a plain literal; a template whose holes are path parameters written to
  the contract's form (`/orders/${id}` to `/orders/{id}`), which is the author's convention and the author's
  function; anything else named as what it is, so that it is a finding and not a silence.
- **The right side** is the contract's operations, read by the rule file.
- **Keyed** by the name `identify` answers, `GET /orders/{id}`.
- **It waits on nothing.** With `direction: 'both'` it also says "every operation has a caller", and then needs a way
  to declare the ones that have none on purpose (`excluding()`, which notes one that excludes nothing).

The same sentence with the service's own declarations as the right side, design B, in Python:

```python
handlers = (functions(backend).that().have_decorator("depot.routing.router.get", "depot.routing.router.post")
            .select(label="a route of the service", identify=declared_route))
site = (ts.calls(web).that().on_object("api")
        .select(label="a call of the site", identify=called_route))
RULES = [correspondence(left=site, right=handlers).should().be_complete()
         .rule(id="shop/site-calls-are-routes").because("the site calls only routes the service declares")]
```

It waits on: `select()` in eess-py's description and hook (below); a handler's decorator arguments
([plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md) gives a call its arguments;
that a `Function` says its decorators is ask B of [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md)); and Python's builders of eess-ts
([plan 1062](../plans/1062-eess-py-after-its-first-release.md), "Out of scope"), which is the long wait. In TypeScript
the same rule waits on [plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md) in place of the
last.

## Sizes

In tasks of an hour or two, as [spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) counts them.
None is a plan's figure unless it says so.

| Step                                                                   | Tasks     | From                                                                                                                                                                                                                                                             |
| ---------------------------------------------------------------------- | --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A, TypeScript's half: an example with its test, and a page             | 2         | this spike's estimate; the rule file above ran as written                                                                                                                                                                                                        |
| `select()` on eess-py's rules in Python                                | 3         | this spike's estimate: the step in the description, the hook's two halves (`selecting`, `selected`), the twin tests. The engine's answer is there. Subjects other than `functions` hand back a name, a file and a line until their records exist                 |
| A call's arguments, a called decorator's among them                    | 6 to 8    | [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md): "two pull requests of about a day each"                                                                                                                          |
| A, Python's half: an example with its test, and a page                 | 2         | this spike's estimate, after the two rows above                                                                                                                                                                                                                  |
| A key that cannot be read, as a cause of the kernel's rule             | 3 to 4    | this spike's estimate: the kernel's reading of a key's "cannot judge" for each direction, both hosts' dispatchers, recorded cases. It needs a proposal first, for it changes what a correspondence says                                                          |
| B in TypeScript: eess-py's TypeScript builders                         | 12 to 14  | [plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md)'s table without eess-rs's two tasks ("about 14 to 16 tasks … Not final"), after its decision on the interpreter                                                                   |
| B in Python: Python's builders of eess-ts                              | 20 to 30  | no record sizes it. This spike's guess: the emitter exists (2 to 3 for eess-ts's description), the hook and its refusals of a type read (5 to 6), the argument checks into the engine (4 to 8), the replay (2), and views with no checker (6 to 10, the unknown) |
| A subject for a text in the code, classes and their fields, in eess-py | not sized | asked by [proposal 042](../proposals/042-py-five-things-a-rule-cannot-yet-say.md); each is its own                                                                                                                                                               |

## What it is not

- **Not an evaluator.** A path built from a version read out of a package's metadata, a prefix added in a function, a
  name read from configuration, a table's name that comes from the database, a route registered by a loop: the source
  does not write the name, and eess reads the source
  ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7). Each is declined by name,
  as an element whose key is not written, and a rule that rests on it is not green. In the first adopter the routes of its APIs
  are of this kind; in the second none is.
- **Not a follower of rewrites.** Where an edge strips a prefix or a deployment file joins two names, the two sides do
  not spell alike and no reading of them makes them. The mapping is a third fact the project declares, or the
  statement stays review's.
- **Not the generator's check.** "The generated files equal what the schema generates" is decided by running the
  generator and comparing, which the first adopter does in CI and the second does not. eess reads no generator. What
  eess can say beside it: nothing but one module imports the generated folder; the code uses the contract's names and
  writes no second copy.
- **Not a judge of behaviour or of prose** (kinds e in part, and f).
- **Not a text search.** "Both files mention the name" is eess-md's `mentions()` asked of code, and it would be a lie
  there: eess-md reads Markdown, so in a source file it cannot tell a call's argument from a comment, a test's
  fixture or a string that happens to hold the same letters, and a name that looks alike on the site's own routes
  (a site that serves paths of its own that look like the service's) would count. A rule across the
  boundary must know which side it reads and what kind of thing it found there, which is what a dialect's selection
  is.
- **The oracle.** Each engine keeps its own (TypeScript's compiler and ts-morph for what eess-ts selects; CPython for
  eess-py's facts); the join is the kernel's and has its recorded cases, with the twin rules in two hosts that
  [plan 1075](../plans/completed/1075-eess-crossvalidates-own-rule-in-python.md) holds to one file of answers.
  Nothing new plays the oracle for a rule with two engines, because nothing new is judged: only who selected a side.

## Recommended, in order

1. **Design A in TypeScript, now, as an example and a page** (2 tasks, no API, no release of an engine): the site's
   calls held to the contract document, with the unreadable path named and not dropped. It is real for the second
   adopter the day it is written, and it says in public that a correspondence takes a list of the author's own.
2. **`select()` on eess-py's rules** (3 tasks). The engine answers it and the builder does not offer it; it is the
   only dialect with Python builders that has none. It serves design A in Python and every correspondence with Python
   code on one side (a table of a decision record against the handlers), not only this question.
3. **[Plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md) as it stands**, which this
   evidence asks for a second time: a route's path, a header's name and a role are each an argument of a call.
4. **A proposal for a key that cannot be read**, before any rule with two engines is offered: it is what turns the
   prototype's false finding into a cause, and it is the kernel's, for every dialect.
5. **Design B in TypeScript, when
   [plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md) is built for its own reasons.** It
   then needs no work of its own beyond an example.
6. **Not on this evidence: Python's builders of eess-ts for the sake of this rule, and design C.**

## The decisions that are the owner's

Apart from what the records above already decide:

1. **Is a rule across the boundary wanted as something eess offers**, or is the document in the middle, shown as an
   example, the answer? The evidence fits the second for 38 of 69 statements and asks for the first only where no
   document can stand between.
   **Decided for an API by the owner, 2026-12-28:** the API contract is the answer, a file such as `openapi.json`
   that the backend already writes and that both sides can be held to. In the owner's words: "for api this is enough".
   A rule with two engines is not offered for an API. The rest of this item stays open: the names that stand in no
   contract file, such as environment variables, headers and roles. So do items 2 to 5.
2. **Which host writes the rule with two engines first.** TypeScript is nearer (12 to 14 tasks that
   [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) owes anyway); Python is the host both adopters
   write their eess-py rules in.
3. **Whether eess-ts rules are to be writable from Python at all.**
   [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 says every host writes every dialect,
   and [plan 1062](../plans/1062-eess-py-after-its-first-release.md) notes that a project with TypeScript has Node.
   If the answer is "not until a project asks", the ADR's clause wants an amendment that says so, and `NOT_YET`'s
   entry a home that is not a plan's "Out of scope".
4. **Whether plain JavaScript outside a `tsconfig.json` is eess-ts's to read.** The first adopter's only real callers
   of its services are two such files.
5. **Whether eess says anything about a generated file** (recommended: no; the generator's check is the project's).

## Risk

- Design A's document becomes a third place to forget. It is held from both sides or it is worth nothing: an example
  that shows one half only would teach the wrong thing, so step 1 says in its own words that the service's half is
  not held until step 2.
- An author's normalising function (a template's holes written as the contract writes parameters) is where a rule can
  be made to agree with anything. It is the author's code, and eess cannot hold it; the example should keep it to one
  line and name what it does not read.
- The counts are of two repositories, one of which has almost no TypeScript calling Python yet. They say which kinds
  exist; they do not say how often each will be met.

## Not measured

Nothing was run in either adopter's repository: every "matches today" is a comparison by reading. The Python half of
design A (there is no `select()` to run it with). A rule with two engines written with builders, in either host. A
correspondence over a real project's size (the prototype's sides are five elements each; eess-ts's answer carries the
view of every file a selected call lies in, which
`native/crates/eess-ts-native/tests/select_memory.rs` measures at tens of megabytes for a large program). eess-ts's
engine asked from Python on a platform other than Linux x64. What a key that cannot be read should say, which is a
design and was not built. Five of the first adopter's 90 decision records were not read.

## The reproductions

Every file is given whole, each under its path from one new, empty folder outside the repository. Both runs below were
made on files written out of this record, as they stand here.

**The invented project**, six files, for both runs.

`shop/web/tsconfig.json`:

```json
{
  "compilerOptions": {
    "strict": true,
    "module": "esnext",
    "moduleResolution": "bundler",
    "target": "es2022"
  },
  "include": ["src"]
}
```

`shop/web/src/api.ts`:

```ts
export const api = {
  get: async (path: string): Promise<unknown> => (await fetch(`/backend${path}`)).json(),
  post: async (path: string, body: unknown): Promise<unknown> =>
    (await fetch(`/backend${path}`, { method: 'POST', body: JSON.stringify(body) })).json(),
}
```

`shop/web/src/orders.ts`:

```ts
import { api } from './api'

export const listOrders = () => api.get('/orders')
export const oneOrder = (id: string) => api.get(`/orders/${id}`)
export const addNote = (id: string, text: string) =>
  api.post('/orders/{order_id}/notes', { id, text })
// The service renamed this route; nothing told the site.
export const listReturns = () => api.get('/returns')
const base = '/stock'
export const stock = () => api.get(base + '/levels')
```

`shop/backend/depot/routing.py`:

```python
class Router:
    def get(self, path: str):
        return lambda handler: handler

    def post(self, path: str):
        return lambda handler: handler


router = Router()
```

`shop/backend/depot/orders.py`:

```python
from depot.routing import router


@router.get("/orders")
def list_orders() -> list[str]:
    return []


@router.get("/orders/{order_id}")
def one_order(order_id: str) -> str:
    return order_id


@router.post("/orders/{order_id}/notes")
def add_note(order_id: str) -> None:
    return None


@router.get("/refunds")
def list_refunds() -> list[str]:
    return []


@router.get("/stock/levels")
def stock_levels() -> list[int]:
    return []
```

`shop/contract.json`:

```json
{
  "paths": {
    "/orders": { "get": {} },
    "/orders/{order_id}": { "get": {} },
    "/orders/{order_id}/notes": { "post": {} },
    "/refunds": { "get": {} },
    "/stock/levels": { "get": {} }
  }
}
```

**Two engines, one correspondence.** The wheels of this tree (`python3 native/crates/eess-seam-python/wheels.py --profile binding-quick --only platform --only py --out <wheels>`), installed by copy (`uv venv venv`, then `uv pip install --python venv/bin/python --link-mode=copy --no-cache --no-index --find-links <wheels> eess eess-py eess-crossvalidate`), then `venv/bin/python meet.py`. The eess-ts side is asked of the seam as raw JSON, for Python has no builder of it; eess-py's side is its builder's own request with `select` set by the script, for the builder has no `select()`; a handler's path is read by the script's own `ast`.

`meet.py`:

```python
import ast, json, pathlib
import eess_binding
from eess import correspondence
from eess_py import functions, project

SHOP = pathlib.Path(__file__).parent / "shop"
engine = eess_binding.Engine()

def asked(request):
    said = engine.judge(json.dumps(request))
    said = json.loads(said) if isinstance(said, str) else said
    return json.loads(said["stdout"]) if isinstance(said, dict) and isinstance(said.get("stdout"), str) else said

# eess-ts's engine, asked as raw JSON: Python has no builder of it.
line = asked({"version": "eess-plan/1", "dialect": "eess-ts", "op": "rule", "cwd": str(SHOP / "web"), "id": "(select)",
              "select": True, "plan": {"chain": [{"name": "calls", "from": "@nielspeter/eess-ts", "args": [{"chain": [
                  {"name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"]}]}]}]}})
views = {view["path"]: view for view in line["files"]}

def site_call(element):
    view, facts = views[element["file"]], element["facts"]
    first = facts["args"][0] if facts["args"] else None
    return {"callee": f'{facts["object"]}.{facts["method"]}', "path": first[0][1:-1] if first else None,
            "file": view["path"], "line": view["text"].count("\n", 0, view["start"][element["node"]]) + 1}

site = [c for c in map(site_call, line["select"]["elements"]) if c["callee"] in ("api.get", "api.post")]

# eess-py's engine: its builder's own request, with `select` set here, for the builder has no `select()`.
p = project(str(SHOP / "backend"))
chain = functions(p).that().have_decorator("depot.routing.router.get", "depot.routing.router.post")
writing = p.writing()
picked = asked({**p.request({"chain": chain._chain(writing)}, writing), "select": True})

def route(element):  # the path is read by the author's own `ast`: the engine sends none of a decorator
    for node in ast.walk(ast.parse(pathlib.Path(element["file"]).read_text())):
        if isinstance(node, ast.FunctionDef) and node.name == element["element"]:
            call = node.decorator_list[0]
            return {"method": call.func.attr, "path": call.args[0].value, **element}
    raise LookupError(element)

left = {"elements": [c for c in site if c["path"] is not None], "label": "a call of the site",
        "identify": lambda c: {"name": f'{c["callee"].split(".")[1].upper()} {c["path"]}', "file": c["file"], "line": c["line"]}}
right = {"elements": [route(e) for e in picked["elements"]], "label": "a route of the backend",
         "identify": lambda r: {"name": f'{r["method"].upper()} {r["path"]}', "file": r["file"], "line": r["line"]}}
for c in site:
    if c["path"] is None:
        print(f'left out, its path is no plain literal: {pathlib.Path(c["file"]).name}:{c["line"]} {c["callee"]}')
rule = (correspondence(left=left, right=right).should().be_complete().rule(id="shop/site-calls-are-routes")
        .because("the site calls only routes the backend declares, and every route has a caller"))
for finding in rule.violations():
    print(finding.message)
```

Its output, whole:

```text
left out, its path is no plain literal: orders.ts:4 api.get
left out, its path is no plain literal: orders.ts:10 api.get
a call of the site "GET /returns" has no matching a route of the backend
a route of the backend "GET /orders/{order_id}" has no matching a call of the site
a route of the backend "GET /refunds" has no matching a call of the site
a route of the backend "GET /stock/levels" has no matching a call of the site
```

The third line and the fifth are what was planted. The fourth and the sixth are the two calls the script could not
key and left out (the first two lines): false findings, and the reason for step 4.

**The document in the middle, in TypeScript.** In `hub/`: `npm install @nielspeter/eess-ts@1.0.7 @nielspeter/eess-crossvalidate@1.0.6 typescript@5.9`, then `npx eess-ts check hub.rules.ts --format terminal`. `correspondence` is taken from `/md-ts`, for the package has no root entry.

`hub/package.json`:

```json
{ "name": "hub", "private": true, "type": "module" }
```

`hub/hub.rules.ts`:

```ts
import { readFileSync } from 'node:fs'
import { project, calls } from '@nielspeter/eess-ts'
import { correspondence } from '@nielspeter/eess-crossvalidate/md-ts'

const shop = new URL('../shop/', import.meta.url).pathname
const p = project(shop + 'web/tsconfig.json')
const contract = JSON.parse(readFileSync(shop + 'contract.json', 'utf8'))
const declared = Object.entries(contract.paths).flatMap(([path, methods]) =>
  Object.keys(methods as object).map((method) => ({ name: `${method.toUpperCase()} ${path}` })),
)
const site = calls(p)
  .that()
  .onObject('api')
  .select({
    label: 'a call of the site',
    identify: (call) => {
      const node = call.getNode()
      const [first] = node.getArguments()
      const method = node.getExpression().getText().split('.')[1]?.toUpperCase()
      const kind = first?.getKindName()
      const path =
        kind === 'StringLiteral' || kind === 'NoSubstitutionTemplateLiteral'
          ? first?.getText().slice(1, -1)
          : `(not a plain literal: ${first?.getText()})`
      return {
        name: `${method} ${path}`,
        file: node.getSourceFile().getFilePath(),
        line: node.getStartLineNumber(),
      }
    },
  })
export default [
  correspondence({
    left: site,
    right: { elements: declared, label: 'an operation of the contract', identify: (o) => o },
  })
    .should()
    .beComplete({ direction: 'left-to-right' })
    .rule({ id: 'shop/site-calls-are-in-the-contract' })
    .because('the site calls only what the contract declares'),
]
```

Its output, whole:

```text
Architecture Violation [1 of 3]

  Rule: shop/site-calls-are-in-the-contract — correspondence

  a call of the site "GET (not a plain literal: `/orders/${id}`)" has no matching an operation of the contract
  ../shop/web/src/orders.ts:4 — GET (not a plain literal: `/orders/${id}`)
  Why: the site calls only what the contract declares

Architecture Violation [2 of 3]

  Rule: shop/site-calls-are-in-the-contract — correspondence

  a call of the site "GET /returns" has no matching an operation of the contract
  ../shop/web/src/orders.ts:8 — GET /returns
  Why: the site calls only what the contract declares

Architecture Violation [3 of 3]

  Rule: shop/site-calls-are-in-the-contract — correspondence

  a call of the site "GET (not a plain literal: base + '/levels')" has no matching an operation of the contract
  ../shop/web/src/orders.ts:10 — GET (not a plain literal: base + '/levels')
  Why: the site calls only what the contract declares

✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 3 violations (711ms)
```

## Artefacts (outside the repository)

The invented project, the two scripts, the wheels, the scratch environment and the npm folder were under
`~/.cache/spike-across-the-language-boundary` and are deleted with this branch's build folder. The notes on the two
adopters' repositories are not in this repository.
