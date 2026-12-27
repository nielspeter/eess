# Spike 0759: whether a name is settled from the one a rule asks for

Run 2026-12-17, time-boxed at three hours, on `eess-py-names-spike` at d127ad2f:
[plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 93 and 95 as one piece. No source changed: the
prototype stood beside the present code, both answered every question, and it was taken out again.
It used two hours of wall clock.

**Recommended: build both**, the names first. They are settled without a bound, in the time of today, and
the walk finds what today's passes in two of 285 packages. The same walk reads what a tuple holds:
11 of the 13 avoidable causes go, and of 12,000 projects made at random no broad handler turned from a cause
to green. It is more code, not less. The decision is the owner's.

**Since then** (2026-12-17): the owner had pieces 1 and 2 built, the names; [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
entry for task 93 says what was built, and where it differs: no second pass was needed. Piece 3, the tuples, waits.

## The question

Today a read is followed forwards to every name it may be, with three bounds (`TAKEN`, `READS` and
`MOST` of `src/names.rs`), and a bound that runs out has been wrong in both directions. Is it better to
ask backwards: can this read be `a.b.c`, its parts matched from the last? And does the same walk say
what a name holds (`RETRYABLE = (ConnectionError, TimeoutError)`)?

## Measured

Both answers were asked of every question a rule puts to a name (`notCall`, `notRead`,
`haveDecorator`, `catchBroadly`, `importing`, the types and the enumerations of `variables()`), and each
difference was found by machine.

| asked on                                                             |  questions |            differ in verdict |
| -------------------------------------------------------------------- | ---------: | ---------------------------: |
| the recorded rule cases, four Pythons                                |     13,448 |                          128 |
| the five wide projects, 72 rules                                     |  1,279,082 |                            0 |
| 285 installed packages, each as a project, 14 rules                  | 11,748,234 |                          106 |
| 1,600 random projects of each kind                                   |  1,207,351 |                        5,236 |
| 3,000 loops over one to three variables, against a search of its own |      3,000 | the new: 0 from the search's |

As rules, the five projects' 72 gave the same 22,320 findings, word for word. The packages' 3,990 gave
202,793, of which 46 differ in place or in kind: jieba's and fqdn's below, and 15 of debugpy's and tornado's
that were causes and are findings.

### Where they differ, and who was right

| today → new         | where                                                                                                                                                                                                        | who is right                                                                                                                                                     |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| cause → green       | six recorded reads (`forks`, `whole` three times, `spiral`, `spiral_end`)                                                                                                                                    | the new: each is a bound that ran out, and the name asked for is on no way                                                                                       |
| cause → finding     | `TypeVar` and its like of `typing` or `typing_extensions` (70 reads); `os.path` by two ways and `sys.argv` by two (debugpy, tornado: 15); in the recorded cases the same, and `Exception` or `BaseException` | the new: each way is one of the names asked for. Of the random ones, Python held the thing asked for in each of the 24 it could be asked about at a module's top |
| **green → finding** | jieba: `os.path`, `os.name`, `logging.getLogger` (11 reads)                                                                                                                                                  | **the new: a false green of today** (below)                                                                                                                      |
| green → cause       | fqdn: a decorator that is `functools`' or another's (10 reads)                                                                                                                                               | the new: the same false green                                                                                                                                    |
| finding → cause     | random projects only (33 reads): a name assigned here that a `*` import gives too                                                                                                                            | the new: today says it for certain, and in 5 of the 14 that Python could be asked about it held another thing                                                    |

In the loops, today's answer was a cause in 1,630 of the 2,867 that cannot be the name, each from a
bound; the new one in none, and it found all 133 that can.

### No bound is needed for a read

The state in the task's row, (binding, parts left), is not enough. `c.load()`, where `compat` has
`from importlib import import_module as load`, ends in no part of the name asked for. What is needed
beside it is **which modules of the project a read may be**, so that a part taken of one is looked up
in it. That is finite too: there are only so many modules. Two questions, each over finite states, and
no third: a loop (`node = node.next`) asks one it is being asked, and ends.

- A chain of 1,000 modules that hand one name on is found; today it is a cause past 256.
- One bound stays, and is another's: the orders of the roots ("too many roots hold modules of one name").
- One loop stays to be said: a name the rule asks for that a loop of its own module takes apart
  (`app.node`, where `node = node.next`). Today's cut says it once, as a cause of the rule. The prototype
  kept today's code for that side, and its bound.

### What a name holds

The reviews' 411 projects of one handler each, and 12,000 made at random of tuples, lists, sums, `*`, classes,
functions, `global` and `*` imports in three modules, each run by Python 3.12 with an exception nobody names:

|                                                     | today | new                                                                                    |
| --------------------------------------------------- | ----: | -------------------------------------------------------------------------------------- |
| causes in the 285 packages                          |    32 | 21, none of them new                                                                   |
| of the 13 that could be avoided                     |    13 | 2                                                                                      |
| findings there                                      | 1,095 | 1,096: `_pytest`'s tuple with `Exception`                                              |
| the reviews' projects: broad, a cause today         |   252 | 43 findings, 208 causes, 1 green                                                       |
| the same: narrow, a cause today                     |    68 | 15 green, 53 causes, no finding                                                        |
| the random ones: broad, a cause today               |   681 | 216 findings, 465 causes, **none green**                                               |
| the same: narrow, a cause today                     | 1,300 | 568 green, 732 causes, no finding                                                      |
| the same: broad and green, by a limit that stands   |   280 | 280: an attribute 218, a decorated class 44, a name set by `globals()` or `setattr` 18 |
| the set `handlers`, as Python ran it: a cause today |    49 | 12 findings and 5 green, each right; 32 causes                                         |

N1, N2, N4, W1 and C1 of the reviews are each answered as Python has it or by a cause, and no handler
that was green became a cause in the packages. The two left of the 13 are sentry's: its tuple holds
Django's `RawPostDataException`, and Django is not there. The one green among the reviews' is
`n = importlib.import_module("n")`, `except n.E:`, which was a cause because the local has the module's own
name; `except m.E:` was green already, as `except self.errors:` is.

The first rules of the prototype passed a broad handler in five shapes, each found by the random
projects and by none of the cases: a name that a module's source does not give, taken by a `*`; a tuple in
one module beside a decorated class in another; a tuple beside an object's attribute; a name set
through `globals()`, two modules away; and a class that a decorator replaced, taken by a `*`. What ended
it is one rule in place of five: **what is green only by a limit is unknown as soon as a tuple is among
what the name may be.**

### Cost

On Django (Linux x64, a build without link-time optimisation; the machine was shared, so each is the best of three or four and read
as a ratio). "Names" is the time spent on what names name, and not on reading the files.

|                                                  |           today |             new |
| ------------------------------------------------ | --------------: | --------------: |
| `notCall`, 1 name: names / whole rule            | 0.89 s / 1.96 s | 0.89 s / 1.96 s |
| `notCall`, 20 names: names / whole rule          | 0.84 s / 2.00 s | 0.76 s / 1.98 s |
| `notRead`, 1 name: names / whole rule            | 1.62 s / 2.67 s | 1.68 s / 2.63 s |
| `notRead`, 20 names: names / whole rule          | 1.58 s / 2.70 s | 1.27 s / 2.66 s |
| peak memory, calls / reads                       |    544 / 614 MB |    581 / 690 MB |
| a second rule on the same project, calls / reads | 0.045 / 0.145 s | 0.045 / 0.134 s |
| 3,000 loops                                      |            84 s |             5 s |
| the 13 laws, each answer run after the other     |            59 s |            62 s |

The rows of one name are from before the last parts were kept (below), which is what brought a second rule from
0.21 s and 0.66 s to today's time. The memory is the prototype's, which keeps the last parts as sets.

## The design

### What is asked about

A **node** is one of four, each made once for a project and known by its number:

| node                 | what it is                                                                                             |
| -------------------- | ------------------------------------------------------------------------------------------------------ |
| `Read(file, name)`   | a first name as a file reads it: told by the imports, the assignments and the lookup the facts give it |
| `Bind(module, name)` | a name of a module of the project, as others take it                                                   |
| `Dotted(a.b.c)`      | a name written in full: what an import gives                                                           |
| `Attr(node, part)`   | a part taken of any of them                                                                            |

All come from the source, or are a module with a part of the source after it, so there are finitely many.

A **way** is one thing that gives a node its value. Each is **sure**, or **doubted** with the reason.

| binding                                           | its ways                                                                                                                                                                       |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| one import, or several                            | each a sure `Dotted`; a module nobody finds besides a **gap**: the module, and the part taken of it                                                                            |
| an assignment of a name                           | a sure node; beside an import of the name, a doubted one ([spike 0693](./0693-how-eess-py-proves-what-a-name-resolves-to.md): an import is what it is, whatever else binds it) |
| a `*` import of a name nothing here binds         | the one module that gives it, sure; of several, or where one is not read, each doubted, with the name itself                                                                   |
| a `*` import beside a binding of the module's own | doubted; and where an assignment says one thing and the `*` another, neither is certain                                                                                        |
| a builtin's name bound only under a condition     | the builtin besides, doubted                                                                                                                                                   |
| `global`, `nonlocal`, a class's name              | as the facts give them: the assignments of the scope whose binding the read reads                                                                                              |
| nothing but a definition, a literal or a value    | no way: it is its own name, `module.name`, and no other                                                                                                                        |
| a `Dotted` that is a module                       | the module; and what its package binds by that name besides                                                                                                                    |
| a `Dotted` in a module of the project             | `Bind`, or `Attr` of the one before                                                                                                                                            |
| a `Dotted` anywhere else                          | itself: what another's package hands on is not read                                                                                                                            |

### The questions

1. **Ground(node)**, whatever a rule asks: the modules it may be, the project's classes and functions it
   may be, the gaps, whether it may be anything else, and the last parts of its names. It is the same for
   every rule, so it is kept with the project.
2. **Is(node, names)**: whether it is one of these. Of a `Dotted`, by every name of its file. Of an
   `Attr`: for each module the node before may be, `Is(Dotted(module.part), names)`; and where it may be no
   module, the names that end in the part, with the part taken off, asked of the node before. Of the
   others, each way. `notRead` asks besides whether it is _under_ one.
3. **Holds(node, how it came)**, for `catchBroadly`.

**Certain or possible.** It is found where every sure way is one of the names; a cause where some way is,
or a gap may be (its last part is the last of a name, and the module's name does not settle it); else
no. A value that nobody reads beside the name (`g = os.getenv`, `g = f()`) does not take the certainty
away, as today. All orders of the roots that decide it are asked, and found means found under each.

**Solving.** A question that comes back to one being asked takes what is known of that one, and the
whole is asked again until nothing changes. "Found" first; then "and may it be another", from none, with
"found" settled, because the second turns on the first. Only what has settled is kept. The walk must hold
its own stack (below).

**Last parts first.** Before `Is` is asked, the last parts that Ground keeps are compared with the names'.
That is what makes a second rule as cheap as today's, and it replaces the search by names alone in front
of `importing` (`called_by`, `may_be_one`) where the project is kept between rules.

### What a tuple holds

Read: a tuple written out, a sum (`+`) of such, `+=` of one, a `*` in one, and a name of any of these,
wherever in the project it is. A tuple is broad where one of its elements is, and narrow where all are.
What a name is given more than once is broad where each is, narrow where each is, else a cause.

| what is reached                                                    | named in the handler      | in a tuple that has a name | after a `*`, in a sum    |
| ------------------------------------------------------------------ | ------------------------- | -------------------------- | ------------------------ |
| `Exception`, `BaseException`                                       | broad                     | broad                      | broad                    |
| another builtin; a class of the project's                          | narrow                    | narrow                     | narrow                   |
| a name of a module of the standard library                         | narrow                    | narrow                     | narrow                   |
| another package's name, a name nothing gives, a decorated class    | narrow, by a limit        | **unknown**                | **unknown**              |
| an object's or a class's attribute                                 | narrow, by a limit        | **unknown**                | **unknown**              |
| a parameter, a call, an item, a `for`'s, a `with`'s, a conditional | **unknown**               | **unknown**                | **unknown**              |
| a list, a set, a dict, a comprehension                             | narrow: Python refuses it | narrow                     | **unknown**: it may grow |
| what a decorated function gives                                    | **unknown**               | **unknown**                | **unknown**              |

And a tuple is unknown where something may set the name that the source does not show as an assignment:
its module uses `globals`, `locals`, `vars`, `exec` or `setattr`; some file of the project stores an
attribute of that name (`errors.E = …`, or `setattr(…, "E", …)`); a `*` import beside it is not read; or
anything else the name may be is narrow only by a limit. Every form that is not in this table is unknown.

The standard library's column is measured: of 24,574 names of 679 modules on 3.12, and as many on 3.13 to
3.15, only `builtins` holds `Exception` or `BaseException`, alone or in a collection. `wide_names.py` should
ask it on each Python.

The facts need one new thing, the shape of each value that is a tuple or a sum, and the names stored as
attributes.

### What a finding says

"Calls `os.getenv`" is the rule's own name, and needs no forward reading. The reason of a cause comes from
the binding where the ways part: "`x` is assigned `node.next` and `tree`", the names as they are written
there. Today it lists the names they come to. In the packages 99 reasons read otherwise, for the prototype says the first of several by its words; the build takes the one of
the way that was found. The one thing read forwards is which definitions of the project a name may be (an enumeration's base, a class
beside the builtin), and Ground has it.

## What it replaces

Of `src/names.rs` (1,265 lines) about 650 go: the three bounds, `Followed`, `Candidates`, most of `Held`,
`follow`, `comes_back`, `parts_taken`, `names_nothing`, `is_given_a_value`, `is_always_one_of`. The readers of one
binding stay (`imported`, `given_by_stars`, `may_be_a_builtin`, `gone`). More come in: the walk was 1,260 lines as a
prototype, which tidied may be 900, an estimate. So it is **larger by some hundreds of lines, not smaller**; what
is simpler is that no part of it asks how far. Task 95 adds about 500 lines, 140 of them facts. Eleven verdicts by hand are
decided again: five that a bound made a cause are green, two gain a finding (each way is a name asked for), and
four are causes in other words.

`Is` keeps nothing that Ground does not but what one rule asked, so task 42 can hold one Ground for the
project and one `Is` for each rule.

## What could go wrong that today cannot

- **Dropping what else a name may be, at one node of the walk, makes it certain.** The prototype did so for a module
  whose package binds its name to something else, and said graphql's `cached_property` is `functools`' for certain. The
  comparison counted it, among 93 that were right; only the rules' findings, compared whole, showed it. So both are
  compared, and each difference is read.
- **An answer kept before it settled is a false green**, and turns on which read was asked first. The law for it:
  each read asked alone, in a project of its own, answers as among all.
- **The second pass is easy to leave out.** The prototype first did, and said `environ` for certain where
  Python held another: found only by running the random projects' modules.
- **A node told by too little.** Two functions of one file may each have a name `E` with another tuple: what the node is
  told by must hold all that its ways are read from.
- **The law of several names changes**: two names that a read may be are a cause alone and a finding
  together. With the law restated (the same places; a finding alone is one together) all 13 hold.
- The evaluator must not become the same walk. It can keep its forward sets, cut to the beginnings of the
  names asked for, which are finite as well: another method for one answer.

## Found on the way, in the present code

Each is wrong today and gone in the prototype. They are not fixed here.

1. **A package's `__init__` that uses what it takes from its own module is green.** `app/__init__.py`:
   `from .compat import ge`, then `ge("A")`; `app/compat.py`: `from os import getenv as ge`. `notCall("os.getenv")`
   passes; the same code one file down is found. `Held::follow` leaves out any name under one of the
   reading module's own, and `app.compat.ge` is under `app`. Real: jieba, fqdn.
2. **A name that a package gives its own module is not seen past it.** `p/__init__.py`: `from .x import x`, where `p/x.py` has `x = os`;
   `from p import x`, then `x.getenv("A")`: green, and a call of `os.getenv`. The new answer is a cause.
3. **A module nobody finds is a cause, and not through a re-export.** `from lost import getenv` in
   `app/compat.py`, taken from there: green. Read as a gap, it is a cause; in the 285 packages and the five projects it
   adds none.
4. **800 assignments in a row (`a1 = a0`, `a2 = a1`, …) abort the process** by the stack's end. The prototype
   recursed too, and aborted past 3,000; so the design says an own stack.

## Limits that stay

`except self.errors:`, `except lib.ERRORS:` and a name that a module serves by its `__getattr__`, named in
the handler itself; a name set through a computed `setattr` or another module's `globals()`; the order of two
statements (`E = (ValueError,)` after `E += (Exception,)` is a cause); a tuple in a tuple, which Python refuses,
is a cause; what another's package hands on.

## If it is built

In three pieces, each reviewed before the next:

1. **The questions, beside today's**: nodes, ways, Ground and Is, both answers compared in a test build over the recorded cases
   and the random projects. Proof: no difference but those above; a planted fault for an answer kept before it settled,
   one for the second pass, and one for a node that drops what else it may be.
2. **The change over**: each asker moved, the old code and its bounds gone, the eleven verdicts and the law decided again,
   the evaluator cut to the beginnings of the names, the side of the asked name walked as well. Proof: the cases, with the four
   defects above among them; 1,600 random projects of each kind; the wide run with its counts unchanged.
3. **What a tuple holds**: the facts of shapes, the table, the standard library's names asked by the wide run. Proof: the set
   `handlers`, the shapes of the reviews as cases, and random projects that make tuples, each run by Python: no broad handler green
   but by a limit named here.

The first two before task 42, which shares what they keep. The third can wait, and can be refused
without touching the others.
