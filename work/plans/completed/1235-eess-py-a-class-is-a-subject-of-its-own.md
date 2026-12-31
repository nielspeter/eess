# Plan 1235: eess-py: a class is a subject of its own

## Status

- **State:** Done — built 2026-12-31. Before that: Ready — frozen 2026-12-30, the day its one need outside itself was met ([plan 1069](./1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)). The design is the review's of
  [proposal 045](../../proposals/045-py-a-class-is-a-subject-of-its-own.md): what it settled stands in the decisions below, and nothing a task needs is read from there. **The freeze corrected task 2:** it closes one bug and not two, since a count
  showed that telling an exception taken of a value would find next to nothing but narrow ones.
- **Implements:** [proposal 045](../../proposals/045-py-a-class-is-a-subject-of-its-own.md)
- **Priority:** Medium — a missing capability and no false green. An adopter's decision records speak of classes, and no rule can.
- **Effort:** Medium — ten tasks of about an hour each, of which three (2, 3 and 5) may take two.
- **Created:** 2026-12-30
- **Needs:** nothing that is not here. Met: the amendment of [ADR-017](../../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) of 2026-12-30 (rule 8), written with this plan, and the build of
  [plan 1069](./1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md), done 2026-12-30. The amendment of [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1 is task 7's own first step.

## Problem

"A repository extends the base of the repositories and lives under `app/db`." "Every exception of ours derives from `AppError`." "One kind of
object is made in one place, and a subclass is another way to make one." eess-py has no subject for a class. `references(p)…not_read("httpx.Client")` finds
`class Ours(httpx.Client)` today, but a type hint too, no grandchild whose parent stands in an allowed file, and it cannot require a base.

## What a rule can say when this is done

```python
classes(p).that().extend("app.db.base.Repository").and_().do_not_reside_in("app/db/**").should().not_exist()
classes(p).that().extend("Exception").and_().reside_in("app/**").should().extend("app.errors.AppError")  # and AppError itself excluded
classes(p).that().have_name_matching(pattern(r"Repository$")).should().extend("app.db.base.Repository")  # and the base excluded
```

**Words.** Filters: `extend`, `reside_in`, `do_not_reside_in`, `have_name_matching`. Conditions: `extend`, `have_name_matching`, `not_exist`. Declarations: `expect_empty`, `expect_non_empty`,
`expect_missing`. Every other word waits for a rule that asks: `reside_in` as a condition (no subject of eess-py has it, and the first line above says it), `have_decorator`
(ask B of [proposal 042](../../proposals/042-py-five-things-a-rule-cannot-yet-say.md)), `satisfy()` with a record, `select()`.

## Decisions

Each is from the three reviews, which agree on it unless it is said otherwise. The numbers are the reviewers' own counts by a reader over Python's `ast`; they are sizes, not
verdicts.

1. **The relation is the bases as the `class` statements write them**, each by the name it resolves to, at any depth. A class does not extend itself, a metaclass is no base,
   `ABCMeta.register` and a structural `Protocol` are not seen. `issubclass` is another relation: it says yes of all four, and of the class itself.
2. **What a base outside the project means depends on whose class the rule names.** Classes have a rank: a builtin is lowest, then the standard library, an installed package, the project. A class extends one of its own rank or of a lower
   one, never of a higher.

   | the base is                                                    | the answer                    |
   | -------------------------------------------------------------- | ----------------------------- |
   | of a lower rank than the class named                           | no, and nothing of it is read |
   | of the same rank or a higher one, with its source              | its source is followed        |
   | the same, without a source that says (not installed, compiled) | not known                     |
   | of a module of the project's own that is not found             | not known                     |
   | a value, what a call gives, other than the one the rule names  | not known                     |

   So `extend("enum.Enum")` finds `class C(IntEnum)`, `extend("Exception")` finds `class E(json.JSONDecodeError)`, and a rule about a class of the project's own reads nothing outside. **Whose class it is, is decided where the
   name ends**, not by its text: `app.compat.BaseModel` that hands on pydantic's is pydantic's. Taken as the proposal had it, 58 % of the classes of 308 projects with nothing installed would be "not known"; by whose class the rule names it is
   2.3 %, and none in the median project. The limit to state on the page: an installed plugin that extends the application.
   As built, whose class a name is, is asked again of each source that is read, until it falls no further: `typing_extensions` hands `typing.Protocol` on from Python 3.14, which only its source says. Asked once, before that was read,
   `extend("typing_extensions.Protocol")` was green over `class Port(typing.Protocol)`; the review of 2026-12-31 found it, and both halves had it.

3. **What a builtin and a compiled class of Python's extend is the interpreter's to say**, since no source has it (`class E(ValueError)` is an `Exception`). The host sends it beside the builtins' names, as
   [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1 has the names, by an amendment of that clause written with task 7. `IOError` and `OSError` are one class. The engine asks for the new data only for a rule with `extend`,
   so that an older eess-py is judged as before. **Widened with task 7, 2026-12-31,** from the builtins to the standard library's compiled modules: `typing.Generic` is a class of `_typing` and `struct.error` one of `_struct`, and with the builtins alone
   52 of 143 applications with common libraries installed had a cause under `enum.Enum` that nobody could mend, and 51 under `abc.ABC`.
4. **`extend` may name whatever a module binds to a value**, `Base = declarative_base()` and `db.Model` too (22 of 181 applications), and is held to that binding, not to the class that the call returns. A module, a function
   (`typing.NamedTuple` and `typing.TypedDict` excepted, which are written as bases) and a name that nothing binds fail the rule, as in `not_call`.
5. **A name bound more than once** answers yes where every binding does and no where none does; else it is not known. One certain yes among a class's bases is enough, whatever the others are.
   `class Order(Order)` has the earlier `Order` as its base. What the class that is named extends for certain cannot extend it, so none of that is in doubt: with `Base = declarative_base()` and `class Timestamped(Base)`, `extend("app.db.Timestamped")` asks nothing
   of `Base`, where 22 of 185 applications have such a value (the review of 2026-12-31). A value is certain where one assignment binds it: with two, the second may give a class made of the first's. As built with task 3: this speaks of the bindings that count, and which count is for `names/` to say, as for every other word (decision 10). An import is what a name is, whatever defines
   it too, but where a `try` says that it may fail; so is an alias beside a class of the name. Counting every binding alike cost 416 wrong findings in one of 185 applications, against none: it has `if TYPE_CHECKING: Enum = _Enum`, and a class
   `Enum` of its own for the run.
6. **One finding for one break.** A cause stands where the chain breaks and does not name the class asked about, so that forty models under one `Base = make()` are one finding, which says how many wait on it. It
   names two of them, by the module's name and their own. It can be neither waived nor baselined ([ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5), as a condition too: "not known" is never "does not extend".
7. **A run says what it selected**, `0 of 125 classes extend "httpx.Client"`, above all under `not_exist()`, where none is green. It is the kernel's note of what a rule looked at (`native/crates/eess-kernel-native/src/notes.rs`), and no new door.
   As built with task 4: the count is in the JSON report, as every subject's is (`"examined": 0, "of": 125`). The line for a person does not say it for any subject; that is [bug 1044](../../bugs/1044-a-green-rule-of-absence-over-a-dead-glob-says-nothing-to-a-person.md), which gives it to all of them at once.
8. **A nested class and one in a function are elements** as methods are of `functions(p)`; their bases are looked up in their own scope.
9. **One word for the filter and the condition**, `extend`. The plan's reader gives the kind by the phase; it is built once, and
   [proposal 046](../../proposals/046-py-a-call-inside-the-functions-a-rule-selects.md) and ask B of [proposal 042](../../proposals/042-py-five-things-a-rule-cannot-yet-say.md) can use it. The architect named the alternative, two words as in `eess_mermaid`.
10. **No third way to follow a name.** `is_enumeration` (`native/crates/eess-py-native/src/variables.rs:95`) climbs bases for one question and `classes.rs` for another. One module, `heritage.rs`, on `names/` and
    `settle.rs`, three-valued; `is_enumeration` is its first caller.
11. **`have_name_matching` is in the first version**, against the architect's shorter list: only a name selects the class that forgot its base. It takes `pattern(…)`, as `eess_mermaid`'s.

**What proves it.** The recorder's evaluator reads and runs nothing; it is held against Python by the written bases (`types.get_original_bases`, walked upwards), in this repository's own fixtures. An import that fails shows Python
nothing, and that is where the easiest mistake would hide. So each "not known" for a missing module is recorded in **two worlds**: the module supplied once so that the class extends what is named, and once so that it does
not. "Not known" is right where the two differ, and "no" where both say no.

**What both halves decide by one rule.** The evaluator and the engine were written from one plan, so an error of the plan is in both, and only Python's `__mro__` finds it. After the review found the first one I asked of each such rule whether `__mro__` had been asked of it:

| the rule                                                                             | asked of `__mro__`                                                                                                                               |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| whose class a name is                                                                | not of a name that a package hands on: now of five such names, and of the random classes                                                         |
| what a class that is named extends does not extend it                                | new with the review: a class under a value, under another, and under a name that two calls give                                                  |
| a class is none of its own, `class Order(Order)` too                                 | yes, since task 5                                                                                                                                |
| `typing.NamedTuple` and `typing.TypedDict` stand for `tuple`, `dict`                 | yes, since task 7                                                                                                                                |
| a package extends no class of the project's                                          | no, and it cannot be: a plugin that is installed may. A limit, on the page, with the way out                                                     |
| one file is one class, by whichever name it is imported                              | no: Python makes a second class where two names lead to one file. eess says yes of both, which is a finding too many and never one too few       |
| a name that holds a value is that name, whatever the value is                        | no, by decision 4. A compiled module of a package is the same: `orjson.JSONEncodeError` is `TypeError`, and nothing that eess-py reads says so   |
| a builtin's name that a module binds only where a condition holds may be the builtin | new: random projects found that eess said nothing of the classes above that builtin. `class KeyError` under an `if`, and `extend("LookupError")` |

Asked of real packages too: 178 of the libraries that the applications use hand on 1,195 classes of others' under 6,662 names. For each name, a rule that asks for it was run over a class that is written by the class's own name, on Python 3.13. 5,332 find it. 911 say that it
is not known, and 264 that the name itself is not known or is refused. The other 155 say nothing: 80 are of a compiled module (`pandas._libs`, `yaml._yaml`), 40 of a module that `sys.modules` serves under another name (`requests.packages.chardet`, `py.path`), 23 hold a value
(`GenericAlias = type(List[Any])`), which is decision 4, and 12 give a builtin's name to itself (`ConnectionError = ConnectionError`), which is [bug 1288](../../bugs/1288-py-a-module-that-gives-a-builtins-name-to-itself-hides-the-builtin.md).

**The causes of the wide comparison.** The three rules with `extend` were asked of fastapi, pydantic, attrs, Django and langchain-core, on Python 3.12 and 3.15, and leave 0 to 17 causes in a project. Each says to leave the classes that wait on it out, so none holds a rule up. What else a reader can do:

- **21 of the 36 go when a package is installed:** `mypy`, and on Python 3.15 `pydantic`, `starlette`, `httpx`, `opentelemetry` and `typing_extensions`, which those environments lack.
- **The other 15 a reader cannot mend, only leave out**, or name in the rule beside where the finding has a name for it. Seven are bases that the program makes while it runs: what a function is given (`superclass`), or what a call returns (`BaseManager.from_queryset(QuerySet)`). Five are of Django's `try: import psycopg as Database`,
  `except ImportError: import psycopg2 as Database`: the class is taken of both, and `psycopg2` has no such class, installed or not. `_typeshed` is a module that only type checkers have, and `yaml._yaml` is compiled.
- **One of these 15 eess-py could know:** `sqlite3`'s `Cursor`, of a compiled module of Python's own. It is [bug 1219](../../bugs/1219-py-what-a-class-of-sqlite3-extends-is-not-known.md).

**What became of the rows.** A sabotage row that survives is a test that is missing, until a run shows that both texts answer alike. One was dropped here with the code that it breaks, because the nearest tests passed without it, and that was a false pass: a class under a builtin whose name a `*` import may take. So each row that is not as it was is listed.

_Shown dead by running_, with the other text in the code: the crate's unit tests, its recorded rules and the runs of one rule pass, and of 80 random projects none differs.

- `own: why a body's own may be another is said of what is around it`. The reason of a name that a body defines had an arm of its own. The two arms can only part where a rule asks for what a module holds, and projects made for that difference answer alike too.
- `extend: a class not known kept`. What is not known is told as a cause before the classes are kept.
- `compiled: a name that ends nowhere is no class`. A name always ends somewhere: where nothing else says, at what the file has by it.
- `ours: a value beside a definition is nothing`. That a name holds a value too was said twice since task 5, and the older line moved nothing any more: the whole matrix passed without it. The line went with its row.

_The code that it named is gone:_ `extend: the highest rank of what one name is`. Of one name and of several the rank is found in one place now, and `extend: the highest rank of what the names are` breaks it.

_Lives on under a new text_, for the lines were moved or have a new shape: of `hints`, a finding on the `def`; of `ways`, what a module's `*` import gives; of `walk`, what no module has, what no way says, and many parts; of `reasons`, what another way says, where the ways part, ways that do not part, and what is taken of a name; of `review`, an enumeration's bases above the first; of `variables`, a member of one of the project's; the four of `heritage` on what a base may be; the four of `ours` that are left; of `nothing kept`, a filter by what is called, and an author's predicate; of `classes`, a function, a file that is not read, and a decorated class; of `correct`, a private class, and a method. The six of this branch's own that have another text since the review are `extend: the highest rank of what the names are`, `extend: a break above not climbed to`, `extend: the classes that wait not counted`, and the three of `sources`.
Task 8 gave four another text: `extend: what every class extends asked for`, `extend: the classes that wait not counted`, `extend: written after should`, and `rests: a filter of two names taken to prove both`.

**What the last three tasks are for**, counted 2026-12-31, before anything more was built on them: over the 185 open-source applications of the wide comparison, of which only the `.py` files are at hand, and in what the first adopter asked.

| what                                                                | the rules it is for                                                                                                                                                                            | so        |
| ------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------- |
| `extend` as a condition, and the page's section and table row on it | nine rules that two applications check by hand, in tests that import each class and ask `issubclass`                                                                                           | built     |
| the table's row on a class under it                                 | the adopter's "one kind of object is made in one place", where a subclass is another way to make one; by hand in none of the applications                                                      | built     |
| the table's two rows on a call and on any use                       | the same sentence; and one application holds its architecture by 29 test files of its own, 10 of which have a test that one place alone may call, read or open something                       | built     |
| `have_name_matching` as a condition                                 | by hand in none. But 511 bases in 66 applications have five direct subclasses or more, of which four in five or more end in the base's last word                                               | built     |
| task 9's rule on an exception                                       | [bug 0887](../../bugs/fixed/0887-a-child-forked-while-another-thread-judges-can-hang.md): an exception that did not come out of a worker left its parent waiting for ever. Eight classes today | built     |
| task 9's rule on a dialect's hook                                   | none: each of the five hooks is in its `_runtime.py` since its first commit, no record asks for it, and nothing finds that file by its name                                                    | taken out |
| task 10's note that `eess_mermaid` has a `classes` too              | none: no rule file is known that reads both, and nobody had picked that binding when [proposal 016](../../proposals/promoted/016-eess-py-a-python-dialect.md) was reviewed (ask D)             | taken out |

**The nine rules, as rules of eess-py**, were run over the two applications, and each finds what a separate reading by Python's `ast` finds.

- **One is said whole:** 168 models in one file, of what an event may hold, extend the application's own base, which forbids fields that nobody declared, and the base is left out.
- **The other eight** are of forms, filter sets, tables, serializers and GraphQL types, 116 to 195 classes each. That each extends one of the bases of its kind can be said. Which of them it must be follows from the model that it belongs to, and that cannot.
  So 8 to 89 classes that belong to no such model are found too, and have to be left out by name.
- **They changed the page.** It said to leave the base out by its file. In the event models' file the base stands among its subclasses, and so do 285 of the 511 bases with one of theirs. It says now how to leave it out by its name.

## Tasks

Each carries its recorded cases, Rust tests and a sabotage row for each branch that decides, and each is safe to merge alone, but for task 5: until task 6 a base outside the project that could lead to the class named is a cause.

**5 is not released without 6 and 7:** `extend("enum.Enum")` would be red on each `IntEnum`, and nothing lowers it. So 5 waits on its branch until the release that is being made is cut, and 6 and 7 follow it in.

- [x] **1. The base under a subscript is a fact.** `Repository[Order]` has the name `Repository` in `base_names` (`native/crates/eess-py-native/src/facts.rs`, `native/conformance/record/py/facts.py`), recorded on four Pythons.
- [x] **2. `names/` says what else a name may be:** a base that stands in a class's body or in a function, which closes [bug 1233](../../bugs/fixed/1233-py-a-base-in-a-classs-body-is-read-as-the-modules-class.md), red first through `variables`; and that
      what is taken of a value (`held.Error`, `db.Model`) is taken of one, which task 5 needs and no word asks yet. `except_handlers` keeps passing it over, a limit that the page states, and
      [bug 1234](../../bugs/rejected/1234-py-an-exception-taken-of-a-value-is-passed-over.md) is closed as that limit, with the counts.
- [x] **3. `heritage.rs` over the project's own classes**, with `is_enumeration` as its first caller, and the evaluator's half. The recorded `variables` cases stay as they are, but for one that task 2 had added against decision 5: a class whose
      base is an enumeration under a condition, and a plain class without it, is asked for its hints.
- [x] **4. `classes(p)`** with the folder filters, `have_name_matching` as a filter, `not_exist`, `expect_empty` and `expect_non_empty`, and the count of decision 7. Beside 2 and 3. `expect_missing` moved to task 5: no step of
      this one asks for a name that could be missing, so the word could only have been red.
- [x] **5. `extend` as a filter:** `expect_missing` for its name, the check of its name, the causes at their place, the ranks of decision 2 with nothing outside the project read yet. The evaluator held against Python by the `__mro__` of each class
      as Python made it, from the first rule on, and an installed Django, Pydantic and SQLAlchemy project under a rule about a class of its own: no cause.
      As built: a cause that is no statement of the project's (a module that is not found) stands at the first class that needs it of those the other filters leave in. A name that is one of two of the project's own classes is asked of both, and a
      class is known to extend it where it is under both. A base that only a `*` import gives is of the
      module that is taken all of: a package that is not installed extends none of the project's classes, and a module of the project's that is not found is one cause. A base is read as `have_type_hints()` reads it, so the question of [bug 1215](../../bugs/1215-py-an-enum-imported-beside-a-class-of-its-name-is-none-in-another-file.md) is one for both words.
- [x] **6. The source of an installed package and of the standard library**, with the two worlds for each base that is missing.
      As built: each source is read only where the rule's names ask for it: a package's for a package's class, Python's own too for one of Python's. What has no source says why (not installed, compiled, a syntax error in it), and a package that is not installed
      is to be installed. The recorder runs each of the two worlds, one where the missing package's class extends what is named and one where it does not. `have_type_hints()` climbs the same way, so the members of an installed package's enumeration are not asked for hints.
      That closes the part of [bug 1214](../../bugs/fixed/1214-py-the-members-of-another-packages-enumeration-are-asked-for-hints.md) that is of installed packages: of its 599 wrong findings in 185 applications the 591 under Django's `TextChoices` and `IntegerChoices` go where Django is installed,
      the 8 under `strenum.StrEnum` where that is, and no other finding moves. What remains of it is a run without the packages, for which the rule names the class (`have_type_hints(enumerations=[…])`), built by the record and not by this plan.
- [x] **7. The classes that only the interpreter knows** from the host: the amendment of [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md), the request, the engine, the evaluator.
      As built: `compiled_classes` of the environment, by decision 3 as it was widened. A child interpreter imports the modules with its answer on a way of its own; one that cannot be imported or that ends the child is a cause with the reason.
      One that waits is refused by its name after 60 s, where a whole answer takes a tenth of one (none waits on Linux; CI asks macOS and linux-arm64 too, and Windows is not claimed): a run that hangs with no word costs its reader more than these lines, and a time is no fact of the environment, so it is a refusal and no cause ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)). A class is known by its own name,
      however it is reached. `extend("object")` is refused, since every class extends it. A `*` import of a compiled module gives each class of it, and no builtin that it has not.
      Left as a limit, on the page: a class that Python has twice, compiled and in Python (`datetime`), is one of the two, and no source says which, so a class under `datetime.datetime` is not known to extend `datetime.date`.
- [x] **8. The kind of a word by its phase** (decision 9): `extend` and `have_name_matching` as conditions. It turns the recorded case "a filter after should narrows, and asserts nothing" (`py-rules/classes`) and a line of `packages/py/tests/fixtures/typed/wrong_chains.py`, both of task 4.
      What a cause advises needs a text of its own here: to the filter it says to name the unread base too, which selects each class under it; a condition that took that advice would pass a class that does not extend what was asked.
      As built: the steps' table has each of the two words twice, and the reader gives it the kind of the phase it stands in, also after a second `that`. A word that only filters is still a filter after `should`, which asserts nothing and is a finding.
      The causes of a condition are counted as a filter's are, one for each break with how many classes wait on it.
- [x] **9. A rule of this repository's own** in `arch_rules.py`, with a planted class that fails it: an exception of `eess`'s extends `_Sent`
      (`packages/core/python/src/eess/_refusals.py:24` has the reason: without it a pool of processes never answers).
      As built, a rule for each of the two packages that raise. It takes `Warning` beside `_Sent`, since `warnings.warn` makes a warning from its message alone: so it needed no waiver on the day it was written.
      A second rule, that a dialect's hook is in its `_runtime.py`, was dropped on purpose: it has no use (above).
- [x] **10. The page, the README and the changesets.** A choice table (to forbid making one, any mention, a subclass; to require a base), the base itself excluded in the first example, what is not seen. The recipe with `not_read` can go in before all else.
      The README names the subject, and the rest is the page's. The clash of `eess_mermaid.classes` with `eess_py.classes` was to be told too, and was dropped on purpose: nobody is known to meet it (above).

## Test inventory

| break class                                                                                                      | what holds it                                                                                         |
| ---------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| a grandchild, an alias, a base in another module, a subscript, a nested base are missed                          | tasks 1 to 5: recorded rules, a row each                                                              |
| the class itself, a metaclass, a same-named class elsewhere, one binding of two count                            | tasks 3 and 5: recorded rules, a row each                                                             |
| a library's missing base is "no" though the rule names another library's class                                   | task 6: the two worlds, a row                                                                         |
| a class of the same or a higher rank is "no" (`IntEnum` for `enum.Enum`), a name handed on is judged by its text | tasks 5 to 7: recorded rules, a row each                                                              |
| a missing module of the project's own is taken for somebody else's                                               | task 5: a recorded rule, a row                                                                        |
| an ordinary project is noisy                                                                                     | task 5: Django, Pydantic and SQLAlchemy installed, `extend` of a class of the project's own, no cause |
| a name that is a module, a function or nothing is accepted                                                       | task 5: a recorded rule and its `Fix:`, applied                                                       |
| none is selected and nothing says so                                                                             | task 4: the run's line                                                                                |

## Out of scope

- What a class's methods call ([proposal 046](../../proposals/046-py-a-call-inside-the-functions-a-rule-selects.md)), its members, a decorator's arguments, what an object's class is where it is used.
- "A call of X or of any subclass of X": it cannot be said, and the page says so.
- A class made by a call (`type("X", (Base,), {})`, `NamedTuple("X", …)`) as a subject: `classes(p)` is each `class` statement.
- "Directly extends": [ADR-017](../../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) rule 7 gives it a word of its own when a rule asks.
- A Mermaid diagram held to Python's classes: it needs `select()` and a record first.
