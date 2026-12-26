# Bug 0896: eess-py parses a text again for each name asked of it

## Status

- **State:** Draft. Measured; the design is [spike 0895](../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md)'s.
- **Severity:** Medium: a cost, never a verdict. 23% of the first import rule on Django (about 2.2 of 9.4 s of CPU), 21% on
  pydantic (0.5 of 2.3 s), 11% on fastapi (0.2 of 1.5 s), once for each handle.
- **Origin:** self-found. [Spike 0895](../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md), what is left once
  [bug 0876](./fixed/0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md) is fixed.
- **Reported:** 2026-12-22

## Symptom

One rule, `modules(p).should().not_import(modules_named("sqlite3"))`, on a new handle, at ed6d5915 with
[bug 0876](./fixed/0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md)'s fix:

| project  | texts parsed for one name | of so many files | share of the rule's CPU |
| -------- | ------------------------- | ---------------- | ----------------------- |
| Django   | 4,563                     | 838              | 23%                     |
| pydantic | 531                       | 88               | 21%                     |
| fastapi  | 438                       | 173              | 11%                     |

Each of those files had been parsed for its facts already.

Measured again 2026-12-26 by [spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), at cf772243, with a timer on every parse whoever asked it: 8,036 parses of Django's 2,922 texts, 5,114 beyond the facts' own, about 3.2 s of the 6.0 s that the first rule about imports judges for (8.0 s with the read); on pydantic 672 beyond 463, about 0.5 of 0.9 s. That count is of every asker, so it is the most this bug's cure removes, not what it removes.

## Root cause

`bindings::binds_on_every_way` and `bindings::always_binds` read the statements of a module's body, which its facts do not hold,
so each call parses the whole text. `Modules` keeps each answer by the file, the name and how it was asked, so no question is
asked twice; but every name of a file is a parse of its own. `Modules::named_from` calls `always_binds` past that memo, for each
import that takes a name of a package which is a module of it too. `classes::stored`
([bug 0898](./fixed/0898-a-rule-that-names-a-method-of-a-class-passes-over-every-object.md)) parses the text of a class, and of each
above it, for a name under it that its body does not define.

## Fix

Not built. The design: keep the module's own statements as that analysis reads them (what each binds and takes away, its
branches, its line) with the text's facts, by the same key, going when they go. The parsed tree itself is not kept: it is many
times the text. It follows the open branches that change the analysis.

## Verification

- [ ] A test counts the parses of a text over several names asked of it: one.
- [ ] The same findings on the three projects and in the recorded cases, and the profile's share gone.
