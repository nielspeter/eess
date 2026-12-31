# Bug 1214: the members of an enumeration that another package defines are asked for a type hint, and a type checker refuses it

## Status

- **State:** Fixed: a rule names the enumerations of a package that is not installed (`have_type_hints(enumerations=[…])`), `StrEnum` of the two backports is known, and an installed package is read ([task 6 of the plan](../../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md)). Over the 185 applications with nothing installed, the 591 on Django's two go where the rule names them, the 8 on `strenum.StrEnum` go without a name, and no other finding moves
- **Severity:** High. No false pass, but a wrong red whose advice cannot be followed: 599 findings in 16 of 185 open-source applications.
- **Origin:** a question on `StrEnum` with a fallback, asked in the review of that task, 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-31

## Symptom

```python
from django.db import models


class Status(models.TextChoices):
    OPEN = "open"
```

`variables(p).should().have_type_hints()` says "`Status.OPEN` has no type hint", and to annotate the name. With `OPEN: str = "open"`, mypy 2.5.0 with `django-stubs` says "Enum members must be left unannotated".

The same with a fallback for an older Python, under `if sys.version_info` and in a `try … except ImportError`, with `backports.strenum` and with `strenum`, and for a class in another file that takes the name from this one:

```python
if sys.version_info >= (3, 11):
    from enum import StrEnum
else:
    from backports.strenum import StrEnum


class Color(StrEnum):
    RED = "red"
```

Whether the package is installed makes no difference. Where the project writes the fallback itself (`class StrEnum(str, Enum)`), the members are not asked, as is right.

## How often

`have_type_hints()` over all variables of 185 open-source applications gives 209,251 findings, 112,645 of them on fields of classes. Of these are on the members of an enumeration under this base:

| Base                                      | Findings | Applications |
| ----------------------------------------- | -------- | ------------ |
| Django's `TextChoices`                    | 515      | 14           |
| Django's `IntegerChoices`                 | 76       | 5            |
| `strenum.StrEnum`, under no condition     | 8        | 1            |
| `StrEnum`, with a fallback of a package's | 0        | 0            |

16 applications have one of them or more. The last row was looked for twice: by the syntax tree, and by a search of the text for an import of a backport. The bases were recognised by the name that they are imported by, so an enumeration of any other
package is not in the count.

## What an adopter writes today

Tried on a Django model file with the release 1.1.3. An exclusion that names the classes is the one that hides nothing else:

```python
variables(p).that().are_class_fields().should().have_type_hints().excluding(pattern(r"^(Status|Kind)\."))
```

- A new enumeration is red until its name is added. A name in the pattern that no class has any more is not told, as long as another of them is met.
- `.excluding(pattern(r"\.[A-Z][A-Z0-9_]*$"))` needs no names, and hides each constant of an ordinary class too (`LIMIT = 50`).
- In the file: `# eess-exclude <rule id>: <why>` above one member, or `# eess-exclude-start` and `# eess-exclude-end` around the class. The comment above the `class` line waives nothing, and says so.
- `.do_not_reside_in(…)` helps only where the enumerations have files of their own.
- Where the exclusion takes every finding of the rule, the rule asks for `.expect_all_excluded()` beside it.

## Root cause

What a package outside the project defines is not read, installed or not, so `TextChoices` is not known to be an enumeration, and the members of a class that is not known to be one are asked (`native/crates/eess-py-native/src/variables.rs`).
[The page](../../../docs/python.md) states it as a limit, with this example. How often it is met had not been counted.

## Three ways to mend it

Counted over the same applications, none of which has its packages installed, by a marked build of task 5's unfinished engine, which gives the same 209,251 findings. A class is **not known** here where one of its bases, at any depth, is one that
eess-py does not read: 81,663 findings in 137 applications are on the fields of such a class, and 599 of them are the wrong ones.

| Way                                                         | Findings that go  | Wrong ones that stay | Said instead                         |
| ----------------------------------------------------------- | ----------------- | -------------------- | ------------------------------------ |
| **a.** Read the package's source, where it is installed     | the 599           | 0; all if not there  | nothing                              |
| **b1.** Not known: nothing is said                          | 81,663            | 0                    | nothing                              |
| **b2.** Not known: one cause for each base that is not read | 81,663            | 0                    | 1,453 causes, 166 in one application |
| **b3.** Not known: red, as today                            | none              | 599                  | nothing                              |
| **c.** The engine knows the names of a few enumerations     | the 599, no other | 0                    | nothing                              |

**a. The package's source.** Task 6 of [plan 1235](../../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md) reads installed packages for the bases of their classes, and `have_type_hints()` asks the same climb. It does nothing where the rules run without the packages, nor for a backport, which is usually not installed on the newer Python. What it does where they are installed is [measured below](#where-the-packages-are-installed).

**b. What is said of a class that is not known.**

- b1 passes the other 81,064, fields that have no hint and are no member of an enumeration that was counted, and in 38 applications no finding on a field is left. It is the false green that [ADR-009](../../../adr/009-agent-first-failure-surfaces.md) and
  [ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) forbid.
- b2 is the form of [ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md). A project whose fields all have hints has no cause, as a cause stands for a finding of today. But a cause cannot be waived, so whoever runs without the packages, and has excluded what is red today, is red with no way out but to install
  them. Of the 81,663 findings, 3,310 wait only on classes of the standard library and 72,582 on a package's at the most. These go with a, where all is installed; 5,771 wait on something of the project's too, and would stay causes.
- b3 is right for the other 81,064, less any enumeration that the count above does not know by its name.

**c. A list of names:** `django.db.models.TextChoices`, `IntegerChoices` and `Choices`, `strenum.StrEnum` and `backports.strenum.StrEnum`. Tried: the 599 go and no other finding moves, with nothing installed. An enumeration of a package that is not in the list
stays red, and the list ages. [ADR-006](../../../adr/006-framework-rules-architecture.md) speaks against Django's names: it rejects "baking framework knowledge into core". It does not speak against the two backports, which stand for the
standard library's own class, as the names of `typing_extensions` that the engine has already do (`DECLARES` in `variables.rs`). A form that it allows is that the rule says the names, as an option of `have_type_hints()`: the knowledge
is then the project's, or a framework package's.

The ways do not exclude each other: a with b3 leaves the wrong red only to those who run without the packages, and c takes it from them.

## Where the packages are installed

Measured 2026-12-31, with way a built by [task 6 of the plan](../../plans/completed/1235-eess-py-a-class-is-a-subject-of-its-own.md): the same 185 applications on Python 3.13, in one environment that holds 184 libraries, Django among them, by the release 1.4.0 and by the build of tasks 5 to 7.

|                                      | Release 1.4.0 | With task 6 |
| ------------------------------------ | ------------- | ----------- |
| Findings of `have_type_hints()`      | 209,251       | 208,660     |
| On Django's `TextChoices` and such   | 591           | 0           |
| On `strenum.StrEnum`, not among them | 8             | 8           |

- The 591 go by the climb that `extend` has, in 15 applications. No other finding moves, and none is new.
- The 8 stay because `strenum` is not one of the 184. With it installed the class is known to extend `enum.Enum`, and they go too.
- With nothing installed the 599 stay, as the count above has them.

What is left is therefore the run without the packages, a backport that the newer Python does not install among them. That is what the name in the rule is for.

## Decided

By the lead of the eess-py work, 2026-12-30, open to be overruled. For the release after the next one.

- **The names come from the rule.** `have_type_hints()` takes the classes that are enumerations beside `enum`'s, by their dotted names. [ADR-006](../../../adr/006-framework-rules-architecture.md) is kept: what Django calls its enumerations is the project's to say, not the engine's.
- **The engine knows the two `strenum` backports itself** (`strenum.StrEnum`, `backports.strenum.StrEnum`), as it knows `typing_extensions`.
- **An installed package's source answers by itself**, which task 6 of the plan built.
- **b is out.** 81,064 findings that go quiet, or 1,453 causes that nobody can lower, are worse than the fault.

The word is an option, as `refuse_any` is one, that takes a list, as `script_dirs` does:

```python
.should().have_type_hints(enumerations=["django.db.models.TextChoices", "django.db.models.IntegerChoices"])
```

An option and no plain arguments: `have_type_hints("a.B")` would read as if hints were asked of `a.B` alone. A name that names nothing is a finding, as for each name that a rule writes
([ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)).

**Why it is not `.excluding(…)`, nor a declaration such as `.expect_missing(…)`.** An exclusion takes findings away after the judging: it names each class of the project, so that a new enumeration is red until it is added, or a pattern that hides the constants of ordinary classes too; the option names the package's class once, and the engine finds the members under it.
And both hold in one environment only (tried with Django installed and without): where Django is there, the exclusion is told to be unused (from 2.0 it fails the rule, [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)) and an `.expect_missing("django.db.models.TextChoices")` to have expired, while the option says what the class is, which is true in both, and is checked where the package is.

A name whose package is not installed is accepted, since that is the case the option is for, and the run says that it is taken at its word: a note beside the verdict with a count, and on the rule's entry in
`--format json`, as a rule says that let an import by on `.expect_missing(…)`. The exact words of the note are for the build.

## As built

- **What is asked of a name.** One that is held here must be an enumeration: a class that extends `enum.Enum`. One that does not is a finding, and one that is not known to is a cause that says why. A module, a function, and a name that its module does not have are a finding, as for `extend`. A class of the project's own is refused, enumeration or not: what it extends is read, so its package's class is the one to name. One whose package nothing here holds is accepted where some file of the project imports that package. One that no file imports is a finding: nothing says that there is such a thing. No name of the option can be declared missing, so its findings do not offer it.
- **The note**, once for a rule: "`app/hints` takes a class for an enumeration on the rule's word, for nothing in this environment holds it, and asks its members no hint: `django.db.models.TextChoices` (12), `django.db.models.TextChoicse` (0)". A count of 0 shows a misspelt name. The counts are on the rule's entry in `--format json` too, under `declaredMissing`, beside those of `.expect_missing(…)`.
- **A class is counted for the names that it needs.** One under `enum.Enum` or a class of the rule's, whichever the version gives, is an enumeration by the one name; one whose base is either of two that the rule names counts for both.
- One text in place of a list is refused where it is written, as for `script_dirs`.

## What the rule's word covers

A wrong name, such as `pydantic.BaseModel`, is a finding where its package is installed. Where it is not, nothing here can say that it is wrong, and every unhinted field under it would go quiet. What in the code itself shows it was measured 2026-12-31 over the 185 applications, on Python 3.13 with the 184 libraries, so that it is known which classes are enumerations:

|                                                       | Enumerations   | Under Django's two | pydantic's `BaseModel` | Django's `Model` | Django's `View` |
| ----------------------------------------------------- | -------------- | ------------------ | ---------------------- | ---------------- | --------------- |
| Classes, and applications that have them              | 2,016 in 66    | 94 in 12           | 12,783 in 42           | 1,172 in 16      | 1,460 in 15     |
| Applications with a name annotated and given no value | 2 (15 classes) | 0                  | 39                     | 1                | 1               |
| Applications with a class that Python would refuse    | 0              | 0                  | 21                     | 8                | 7               |
| Unhinted names that a call gives, of all unhinted     | 459 of 11,801  | 0 of 486           | 1,500 of 1,571         | 7,251 of 8,099   | 332 of 3,806    |

- **An annotation with no value is no sign.** CPython 3.12 to 3.15 take `genus: str` in an enumeration for an attribute that is no member, and 15 enumerations of the corpus have one. A finding on it would call a right name wrong.
- **A call is the sign that is built.** By the source text alone, the corpus's enumerations bind 13,809 names, 512 of them to a call: 501 to `auto()`, 6 to `member()` and 5 to anything else. So the rule's word covers no name that a call gives, but for those two, and such a name is found as before.
  A wrong name then leaves 90 % of the unhinted fields under `Model` red, and 95 % of those under `BaseModel`.
- **Not built: an enumeration that has a member can have no class under it.** Python raises `TypeError` there, so a class that binds a plain value and has a class under it proves the name wrong. The third row counts it: no enumeration met it, and it would catch a wrong name in half of the applications.
  The facts that the engine keeps do not say which values are plain, so it takes a new fact, recorded again in every set. That is too much for what the calls leave over; it is the way there if a wrong name is ever met.
- **What is left is on the page:** where the package is not installed, a wrong name hides what is bound to a plain value, which under `View` is most of it.

## Verification

- [x] Red first, by `violations()` and by `eess check`: with `TextChoices` named in the rule, a member of a class under it is not asked, and without the name it is (`packages/py/tests/test_rests.py`, "a rule names the enumerations of a package that is not installed").
- [x] A name in the option that names nothing is a finding (recorded rules of `native/conformance/cases/py-rules/variables`: a name that nobody imports, that its module has not, that Python has not, and a module).
- [x] A name that something here holds and that is no enumeration fails the rule: a class of an installed package, of Python's and of the project's own, and a value (recorded rules on `worded.py` of the same set, and what each finding says to do, tried).
- [x] A name that a call gives is asked for its hint under a class that the rule names, but for `auto()` and `member()` (the same rules).
- [x] A name whose package is not installed is accepted, and the run says that it is taken at its word, with a count (`native/crates/eess-py-native/tests/rests.rs`).
- [x] The version idiom, with the backport not installed, is not asked, and names nothing in the rule (the same recorded set, `idiom.py`).
- [x] The findings over the 185 applications are compared before and after, and each that goes is one of these: with nothing installed, no name given, 8 gone and none new; with `TextChoices` and `IntegerChoices` named, another 591 gone, in 15 applications, and none new. The 163 applications that import no Django are told that the two names name nothing.
- [x] A sabotage row for each branch that decides, each red by a named test: 35 new ones, and 9 of older ones whose code moved or takes one more argument, with the text that it has now. None is dropped. Two that nothing held were tests that were missing, and are written; a third showed a
      branch that nothing needs, a name of Python's own passed before it is looked up, and the branch is taken out.
- [x] The page states what an adopter writes ([the section on `typed-fields`](../../../docs/python.md)).

Deferred: none
