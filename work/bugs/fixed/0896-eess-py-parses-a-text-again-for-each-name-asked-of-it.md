# Bug 0896: eess-py parses a text again for each name asked of it

## Status

- **State:** Fixed — 2026-12-28, on `eess-py-parse-once`, the first piece of
  [plan 1070](../../plans/completed/1070-eess-py-does-its-work-once.md). The design is
  [spike 0895](../../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md)'s.
- **Severity:** Medium: a cost, never a verdict. 23% of the first import rule on Django (about 2.2 of 9.4 s of CPU), 21% on
  pydantic (0.5 of 2.3 s), 11% on fastapi (0.2 of 1.5 s), once for each handle.
- **Origin:** self-found. [Spike 0895](../../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md), what is left once
  [bug 0876](./0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md) is fixed.
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-28

## Symptom

One rule, `modules(p).should().not_import(modules_named("sqlite3"))`, on a new handle, at ed6d5915 with
[bug 0876](./0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md)'s fix:

| project  | texts parsed for one name | of so many files | share of the rule's CPU |
| -------- | ------------------------- | ---------------- | ----------------------- |
| Django   | 4,563                     | 838              | 23%                     |
| pydantic | 531                       | 88               | 21%                     |
| fastapi  | 438                       | 173              | 11%                     |

Each of those files had been parsed for its facts already.

Measured again 2026-12-26 by [spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), at cf772243, with a timer on every parse whoever asked it: 8,036 parses of Django's 2,922 texts, 5,114 beyond the facts' own, about 3.2 s of the 6.0 s that the first rule about imports judges for (8.0 s with the read); on pydantic 672 beyond 463, about 0.5 of 0.9 s. That count is of every asker, so it is the most this bug's cure removes, not what it removes.

## Root cause

`bindings::binds_on_every_way` and `bindings::always_binds` read the statements of a module's body, which its facts do not hold,
so each call parses the whole text. `Modules` keeps each answer by the file, the name and how it was asked, so no question is
asked twice; but every name of a file is a parse of its own. `Modules::named_from` calls `always_binds` past that memo, for each
import that takes a name of a package which is a module of it too. `classes::stored`
([bug 0898](./0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md)) parses the text of a class, and of each
above it, for a name under it that its body does not define.

## Fix

A module's own statements, as the reading of what it binds reads them, are kept with the text's facts (`Facts::body`,
`src/body.rs`): what each binds and takes away, its branches and its lines, and no expression. They are made from the tree
the facts are read from, by the facts' own key (the file's path and Python's version, in the project's read), and go when
the facts go. `bindings::binds_on_every_way` and `bindings::always_binds` read them and parse nothing.

- **Only the module's own code is kept as statements.** A function's or a class's body is another scope, of which the
  reading asks one thing: which of the module's names something under it may take away (a `del` or an `except … as` of a
  name its scope says is `global`). That is kept as a list of names with the definition, so what is kept grows with a
  module's top level and not with its functions.
- **A text whose facts the read does not hold** is read for its statements from the text, once, and kept with the read
  beside how a package uses its own `__path__` (`Reading::body`): a text that cannot be read is read as an empty one, as it
  was. On the three projects below no rule met one; it is there so that no answer turns on whether a text's facts were read.
- **The parsed tree is not kept:** it is many times the text.
- **The parses of a process are counted where each is made** (`eess_py_native::parses`), for the test.

Not built, and measured:

- **The parse of a class's module for a name of its objects** (`classes::stored`, which the root cause names): it reads the
  expressions of the whole module, which the statements kept do not hold. None of the eight rules below asked it once, on
  any of the three projects.
- **A package's `__init__` is parsed once more for how it uses its own `__path__`** (`own_path`), kept with the read: 338
  parses and 0.06 s on Django, 26 on pydantic, 25 on the largest project. Once for a package, whatever is asked of it.

## Verification

Measured 2026-12-28 at 0a22d652 (before) and with the fix (after), by
[spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md)'s scratch timers and example, kept
outside the repository: the same three projects on CPython 3.12.15 (Django and pydantic with their own environments, the
largest project of the corpus with a bare one), each rule its own request on one handle, one measurement at a time on four
cores at a load of 6 to 7 on 12. Each run of the two orders over the three projects took two and a half minutes for each
engine. CPU is the rule's own, between its request and its answer.

- [x] A test counts the parses of a text over several names asked of it: one
      (`native/crates/eess-py-native/tests/parses_once.rs`). Five names asked of a package by three modules under two rules:
      ten parses before the fix, five with it, which are the four files' own and the one of `own_path` above.
- [x] The same findings on the three projects and in the recorded cases, and the profile's share gone. Every answer of both
      orders is the same text before and after, by its hash: 45 answers (the import rule, the cycle rule and the import
      rule of another module; the eight rules of the spike's first order, twice on Django; a cycle rule and a `calls` rule
      twice each). The recorded sets (`py-rules`, `py-facts`) are unchanged and green.

      | the first rule that asks about imports           | parses, before | after | CPU, before    | after          |
      | ------------------------------------------------ | -------------- | ----- | -------------- | -------------- |
      | Django, the import rule first (with the read)    | 8,036          | 3,260 | 6.5 to 7.2 s   | 5.0 s          |
      | Django, the cycle rule after `functions`         | the same       |       | 5.8 to 6.0 s   | 2.0 to 2.4 s   |
      | pydantic, the import rule first (with the read)  | 1,135          | 488   | 1.8 to 2.1 s   | 1.0 s          |
      | pydantic, the cycle rule after `functions`       | the same       |       | 1.3 to 1.4 s   | 0.4 s          |
      | the largest project, the import rule first       | 6,589          | 6,585 | 12.2 to 15.4 s | 11.9 to 13.2 s |

      On Django the time in the parser fell from 3.3 to 3.7 s to 0.85 s, and the names' nodes, which held the parsing, from
      4.0 to 4.4 s to 2.1 s; making the statements kept took 0.012 s for its 2,921 files. The largest project gains nothing:
      judged with a bare environment, it asked 29 parses beyond its facts' own. Its times are the machine's noise as far
      as they tell: its import rule first took 12.2 to 15.4 s before and 11.9 to 13.2 s after, and its cycle rule, which
      has the same work to do, 7.4 to 10.7 s before (six runs) and 8.4 to 15.2 s after (four).

      **Memory:** the statements kept are more to hold. The process's peak after the first rule about imports, before and
      after: Django 617 and 620 MB (26,509 statements, 4.3 MB by their records); pydantic 190 and 191 MB; the largest
      project 2,844 and 2,870 MB (139,203 statements, 24.9 MB), where nothing is gained for it. Over the eight rules: 1,013
      and 1,017 MB, 276 and 278 MB, 5,591 and 5,611 MB.
