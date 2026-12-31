# Bug 1214: the members of an enumeration that another package defines are asked for a type hint, and a type checker refuses it

## Status

- **State:** Draft. Confirmed by a run of the release 1.1.3 and of the engine of task 3 of [plan 1235](../plans/1235-eess-py-a-class-is-a-subject-of-its-own.md): they answer alike. How to mend it is decided ([below](#decided)). [Task 6 of the plan](../plans/1235-eess-py-a-class-is-a-subject-of-its-own.md) reads an installed package, and where the packages are installed all 599 are gone ([measured](#where-the-packages-are-installed)). What the rule names itself, for a run without them, is not built.
- **Severity:** High. No false pass, but a wrong red whose advice cannot be followed: 599 findings in 16 of 185 open-source applications.
- **Origin:** a question on `StrEnum` with a fallback, asked in the review of that task, 2026-12-30
- **Reported:** 2026-12-30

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
[The page](../../docs/python.md) states it as a limit, with this example. How often it is met had not been counted.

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

**a. The package's source.** Task 6 of [plan 1235](../plans/1235-eess-py-a-class-is-a-subject-of-its-own.md) reads installed packages for the bases of their classes, and `have_type_hints()` asks the same climb. It does nothing where the rules run without the packages, nor for a backport, which is usually not installed on the newer Python. What it does where they are installed is [measured below](#where-the-packages-are-installed).

**b. What is said of a class that is not known.**

- b1 passes the other 81,064, fields that have no hint and are no member of an enumeration that was counted, and in 38 applications no finding on a field is left. It is the false green that [ADR-009](../../adr/009-agent-first-failure-surfaces.md) and
  [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) forbid.
- b2 is the form of [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md). A project whose fields all have hints has no cause, as a cause stands for a finding of today. But a cause cannot be waived, so whoever runs without the packages, and has excluded what is red today, is red with no way out but to install
  them. Of the 81,663 findings, 3,310 wait only on classes of the standard library and 72,582 on a package's at the most. These go with a, where all is installed; 5,771 wait on something of the project's too, and would stay causes.
- b3 is right for the other 81,064, less any enumeration that the count above does not know by its name.

**c. A list of names:** `django.db.models.TextChoices`, `IntegerChoices` and `Choices`, `strenum.StrEnum` and `backports.strenum.StrEnum`. Tried: the 599 go and no other finding moves, with nothing installed. An enumeration of a package that is not in the list
stays red, and the list ages. [ADR-006](../../adr/006-framework-rules-architecture.md) speaks against Django's names: it rejects "baking framework knowledge into core". It does not speak against the two backports, which stand for the
standard library's own class, as the names of `typing_extensions` that the engine has already do (`DECLARES` in `variables.rs`). A form that it allows is that the rule says the names, as an option of `have_type_hints()`: the knowledge
is then the project's, or a framework package's.

The ways do not exclude each other: a with b3 leaves the wrong red only to those who run without the packages, and c takes it from them.

## Where the packages are installed

Measured 2026-12-31, with way a built by [task 6 of the plan](../plans/1235-eess-py-a-class-is-a-subject-of-its-own.md): the same 185 applications on Python 3.13, in one environment that holds 184 libraries, Django among them, by the release 1.4.0 and by the build of tasks 5 to 7.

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

- **The names come from the rule.** `have_type_hints()` takes the classes that are enumerations beside `enum`'s, by their dotted names. [ADR-006](../../adr/006-framework-rules-architecture.md) is kept: what Django calls its enumerations is the project's to say, not the engine's.
- **The engine knows the two `strenum` backports itself** (`strenum.StrEnum`, `backports.strenum.StrEnum`), as it knows `typing_extensions`.
- **An installed package's source answers by itself**, which task 6 of the plan built.
- **b is out.** 81,064 findings that go quiet, or 1,453 causes that nobody can lower, are worse than the fault.

The word is an option, as `refuse_any` is one, that takes a list, as `script_dirs` does:

```python
.should().have_type_hints(enumerations=["django.db.models.TextChoices", "django.db.models.IntegerChoices"])
```

An option and no plain arguments: `have_type_hints("a.B")` would read as if hints were asked of `a.B` alone. A name that names nothing is a finding, as for each name that a rule writes
([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)).

A name whose package is not installed is accepted, since that is the case the option is for, and the run says that it is taken at its word: a note beside the verdict with a count, and on the rule's entry in
`--format json`, as a rule says that let an import by on `.expect_missing(…)`. The exact words of the note are for the build.

## Verification

- [ ] Red first, by `violations()` and by `eess check`: with `TextChoices` named in the rule, a member of a class under it is not asked, and without the name it is.
- [ ] A name in the option that names nothing is a finding.
- [ ] A name whose package is not installed is accepted, and the run says that it is taken at its word, with a count.
- [ ] The version idiom, with the backport not installed, is not asked, and names nothing in the rule.
- [ ] The findings over the 185 applications are compared before and after, and each that goes is one of these.
- [ ] The page no longer states the limit, or states what is left of it with the line that an adopter writes.
